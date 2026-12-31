//! What the payloads of all kinds of records share (ADR 0051, amendments of 2026-12-23 and
//! 2026-12-30).

use std::ops::RangeInclusive;

use kexat_types::{BorrowedSecret, RecordKind};
use kexat_wire::{DecodeError, EncodeError, Reader, Writer};

use crate::SeedRecordError;

const VERSION: u8 = 1;
/// The width of the length in front of a byte string or a text.
const LENGTH_PREFIX: usize = 4;
/// The bounds of a name and a username. That neither is empty is a rule of saving, not of the layout.
pub(crate) const TEXT: RangeInclusive<u32> = 0..=65_536;
/// The bounds of a password and an API key. "No password" has one form, the absent field.
pub(crate) const SECRET: RangeInclusive<u32> = 1..=65_536;

/// The rule that a refused payload breaks. It holds no byte of the payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadError {
    /// The payload version is not 1.
    UnknownVersion,
    /// The row or the payload is not of the kind that is read.
    WrongKind,
    /// A field is cut short, has a length outside its bounds, is not valid text or has a wrong
    /// presence byte, or bytes are left after the last field.
    Field(DecodeError),
    /// The seed of the login codes is not a valid seed record.
    SeedRecord(SeedRecordError),
}

impl From<DecodeError> for PayloadError {
    fn from(error: DecodeError) -> Self {
        Self::Field(error)
    }
}

/// The rule that a refused write of a payload breaks. It holds no byte of the payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadEncodeError {
    /// The row is not of the kind of the payload.
    WrongKind,
    /// A field has a length outside its bounds.
    FieldLength,
    /// The buffer does not have exactly as many bytes as the payload.
    BufferLength,
}

/// Reads the version and the kind. The payload and its row both have to state `kind`.
pub(crate) fn start<'a>(
    kind: RecordKind,
    row: RecordKind,
    input: &BorrowedSecret<'a>,
) -> Result<Reader<'a>, PayloadError> {
    let mut reader = Reader::new(input.expose());
    if reader.u8()? != VERSION {
        return Err(PayloadError::UnknownVersion);
    }
    if reader.u8()? != kind.number() || row != kind {
        return Err(PayloadError::WrongKind);
    }
    Ok(reader)
}

/// Writes the version, the kind and the fields into `buffer`, which has to have exactly `length`
/// bytes: a longer buffer would be sealed with its rest.
pub(crate) fn encode(
    kind: RecordKind,
    length: usize,
    buffer: &mut [u8],
    fields: impl FnOnce(&mut Writer) -> Result<(), EncodeError>,
) -> Result<(), PayloadEncodeError> {
    if buffer.len() != length {
        return Err(PayloadEncodeError::BufferLength);
    }
    let mut writer = Writer::new(buffer);
    writer
        .u8(VERSION)
        .and_then(|()| writer.u8(kind.number()))
        .and_then(|()| fields(&mut writer))
        // The caller checked every length to know `length`, so the writer refuses nothing.
        .map_err(|_| PayloadEncodeError::BufferLength)
}

/// The number of bytes that a byte string or a text takes with its length in front.
pub(crate) fn field_length(
    length: usize,
    bounds: RangeInclusive<u32>,
) -> Result<usize, PayloadEncodeError> {
    if u32::try_from(length).is_ok_and(|length| bounds.contains(&length)) {
        Ok(LENGTH_PREFIX.saturating_add(length))
    } else {
        Err(PayloadEncodeError::FieldLength)
    }
}
