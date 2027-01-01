//! One frame: a header of 16 bytes, then a flat list of fields (ADR 0060 section 1).

use std::io::{self, Read, Write};
use std::ops::RangeInclusive;

use kexat_wire::{EncodeError, Writer};

/// The one protocol version of 0.0.1.
const PROTO: u16 = 1;
/// The most bytes of a frame in front of its secret, or of a whole frame that has none. The longest is a
/// part of the list with 100 logins: the header, 70 bytes for the code and the eight fields of every
/// reply, for each login an id, a name and a username of 256 bytes each with their heads, and the field
/// that says whether the list goes on.
const LONGEST_START: usize = 16 + 70 + 100 * (22 + 262 + 262) + 7;
/// The number of bytes in front of the value of a field: the tag and the length.
const FIELD_HEAD: u8 = 6;
/// The tag of the code, in a refusal frame and in every reply.
pub(crate) const CODE: u16 = 0x0001;
/// The two codes of a refusal frame (ADR 0060 section 2).
pub(crate) const CLIENT_OUTDATED: u16 = 1;
pub(crate) const INVALID_REQUEST: u16 = 2;
/// The refusal frame. Its length is always 8, so any other one is refused from the header.
pub(crate) const REFUSAL: Kind = Kind(0x8000, 8..=8);

/// The number of a kind of message and the lengths that its payload may have, the largest being its
/// cap (ADR 0060 section 2).
pub(crate) struct Kind(pub(crate) u16, pub(crate) RangeInclusive<u32>);

/// Why a frame was not read. It holds nothing of the content of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The stream ended, failed or passed its deadline. The connection is closed without an answer.
    Stream(io::ErrorKind),
    /// The sender has another protocol version or another build. `op_id` is the one it sent.
    Outdated { op_id: u64 },
    /// The frame breaks `rule`. `op_id` is the one it carries.
    Invalid { op_id: u64, rule: Rule },
}

/// The rules of a frame, in the order of their checks (ADR 0060 section 1, decoder order, steps 3 to
/// 7). Those of the fields are checked for one field after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The kind is one that is expected now.
    Kind,
    /// The length of the payload is one that the kind allows.
    Length,
    /// The operation id is the one that is expected now.
    OperationId,
    /// The next field has the next tag of the kind, and the payload does not end before it.
    Tag,
    /// The length of the field is one that the field can have, and within the payload.
    FieldLength,
    /// The value is one that the field can have, alone and beside the other fields.
    Value,
    /// Nothing follows the last field of the kind.
    TrailingBytes,
}

/// Reads the fields of one frame in the order in which the caller names their tags, so an unknown, second
/// or misplaced tag is never the next one. Before a field that can be absent or repeated, the caller asks
/// for it with [`Fields::has`].
pub(crate) struct Fields<'r, R> {
    reader: &'r mut R,
    /// The bytes of the payload that are not accounted for yet.
    left: u32,
    op_id: u64,
    /// The tag of the next field, if [`Fields::has`] has read it already.
    next_tag: Option<u16>,
}

impl<'r, R: Read> Fields<'r, R> {
    /// Reads the header and checks it in the order of ADR 0060 section 1, steps 2 to 5: the protocol
    /// version, which is free in a refusal frame, then whether the kind is one of `kinds`, its length
    /// and the operation id. Returns the number of the kind too. An error leaves the payload unread.
    pub(crate) fn open(
        reader: &'r mut R,
        kinds: &[Kind],
        op_id: u64,
    ) -> Result<(u16, Self), FrameError> {
        let left = u32::from_be_bytes(array(reader)?);
        let proto = u16::from_be_bytes(array(reader)?);
        let number = u16::from_be_bytes(array(reader)?);
        let found = u64::from_be_bytes(array(reader)?);
        let kind = kinds.iter().find(|kind| kind.0 == number);
        if proto != PROTO && kind.is_none_or(|kind| kind.0 != REFUSAL.0) {
            return Err(FrameError::Outdated { op_id: found });
        }
        let fields = Self {
            reader,
            left,
            op_id: found,
            next_tag: None,
        };
        let Some(Kind(_, lengths)) = kind else {
            return Err(fields.invalid(Rule::Kind));
        };
        if !lengths.contains(&left) {
            return Err(fields.invalid(Rule::Length));
        }
        if found != op_id {
            return Err(fields.invalid(Rule::OperationId));
        }
        Ok((number, fields))
    }

    /// The error for a frame that breaks `rule`.
    pub(crate) fn invalid(&self, rule: Rule) -> FrameError {
        let op_id = self.op_id;
        FrameError::Invalid { op_id, rule }
    }

    /// Takes `bytes` off the rest of the payload, or fails with `rule` if fewer are left.
    fn take(&mut self, bytes: u32, rule: Rule) -> Result<(), FrameError> {
        self.left = self.left.checked_sub(bytes).ok_or(self.invalid(rule))?;
        Ok(())
    }

    /// Whether the next field has the tag `tag`. Reads that tag and nothing else, and not even that when the
    /// rest of the payload is too short for a field. An empty rest means that no field follows. Any other
    /// short rest is refused by the read of the next field or by [`Fields::finish`]. This call fails only
    /// with the error of the stream.
    pub(crate) fn has(&mut self, tag: u16) -> Result<bool, FrameError> {
        if self.left < FIELD_HEAD.into() {
            return Ok(false);
        }
        let next = self.tag()?;
        self.next_tag = Some(next);
        Ok(next == tag)
    }

    /// The tag of the next field, from the stream or from an earlier [`Fields::has`].
    fn tag(&mut self) -> Result<u16, FrameError> {
        match self.next_tag.take() {
            Some(tag) => Ok(tag),
            None => Ok(u16::from_be_bytes(array(self.reader)?)),
        }
    }

    /// Reads the tag and the length of the next field and returns the length. Another tag than `tag`, a
    /// length outside `lengths` and one that goes past the payload are refused here, before the caller
    /// makes room for the value or reads a byte of it (ADR 0060 section 1, step 6).
    fn head(&mut self, tag: u16, lengths: RangeInclusive<usize>) -> Result<usize, FrameError> {
        self.take(FIELD_HEAD.into(), Rule::Tag)?;
        let found = self.tag()?;
        let length = u32::from_be_bytes(array(self.reader)?);
        if found != tag {
            return Err(self.invalid(Rule::Tag));
        }
        self.take(length, Rule::FieldLength)?;
        let length = usize::try_from(length).ok();
        length
            .filter(|length| lengths.contains(length))
            .ok_or(self.invalid(Rule::FieldLength))
    }

    /// Reads the next field, which has `N` bytes, and gives its value to `decode`, which returns `None`
    /// for a value that the field cannot have. It fails as [`Fields::head`] does, and with
    /// [`Rule::Value`].
    pub(crate) fn field<const N: usize, T>(
        &mut self,
        tag: u16,
        decode: impl FnOnce([u8; N]) -> Option<T>,
    ) -> Result<T, FrameError> {
        self.head(tag, N..=N)?;
        decode(array(self.reader)?).ok_or(self.invalid(Rule::Value))
    }

    /// Reads the next field, whose length is one of `lengths`, without a look at its content. It fails as
    /// [`Fields::head`] does. Not for a secret: nothing wipes this memory.
    pub(crate) fn bytes(
        &mut self,
        tag: u16,
        lengths: RangeInclusive<usize>,
    ) -> Result<Vec<u8>, FrameError> {
        let mut value = vec![0; self.head(tag, lengths)?];
        fill(self.reader, &mut value)?;
        Ok(value)
    }

    /// Reads the next field, a secret of 1 to `N` bytes, straight into the start of `buffer` and returns
    /// its length. It fails as [`Fields::head`] does. After an error of the stream a part of the secret
    /// can be in `buffer`.
    pub(crate) fn secret<const N: usize>(
        &mut self,
        tag: u16,
        buffer: &mut [u8; N],
    ) -> Result<usize, FrameError> {
        let length = self.head(tag, 1..=N)?;
        let value = buffer.get_mut(..length);
        fill(self.reader, value.ok_or(self.invalid(Rule::FieldLength))?)?;
        Ok(length)
    }

    /// Ends the reading after the last field, or fails if the payload goes on.
    pub(crate) fn finish(self) -> Result<(), FrameError> {
        match self.left {
            0 => Ok(()),
            _ => Err(self.invalid(Rule::TrailingBytes)),
        }
    }
}

/// Reads exactly as many bytes as `buffer` has, or fails with the kind of the error of the stream,
/// without its text.
fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> Result<(), FrameError> {
    let read = reader.read_exact(buffer);
    read.map_err(|error| FrameError::Stream(error.kind()))
}

/// Reads exactly `N` bytes, or fails as [`fill`] does.
fn array<const N: usize>(reader: &mut impl Read) -> Result<[u8; N], FrameError> {
    let mut bytes = [0; N];
    fill(reader, &mut bytes)?;
    Ok(bytes)
}

/// Writes one frame with one call of `writer`. The caller gives the fields in the order of their tags.
/// Fields that no message of this crate has, because they are too long, are an
/// [`io::ErrorKind::InvalidInput`] with nothing written.
pub(crate) fn write_frame<'a>(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    fields: impl Iterator<Item = (u16, &'a [u8])> + Clone,
) -> io::Result<()> {
    write_start(writer, kind, op_id, fields, None)
}

/// Writes one frame like [`write_frame`], with the field `tag` behind `fields`. Its value is a secret: it
/// goes to `writer` in a second call, straight from the memory of the caller, and is copied nowhere here.
pub(crate) fn write_frame_with_secret<'a>(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    fields: impl Iterator<Item = (u16, &'a [u8])> + Clone,
    tag: u16,
    secret: &[u8],
) -> io::Result<()> {
    write_start(writer, kind, op_id, fields, Some((tag, secret.len())))?;
    writer.write_all(secret)
}

/// Writes a frame up to the value of its secret, or all of it if it has none. `secret` is the tag and the
/// length of that field. The errors are those of [`write_frame`].
fn write_start<'a>(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    fields: impl Iterator<Item = (u16, &'a [u8])> + Clone,
    secret: Option<(u16, usize)>,
) -> io::Result<()> {
    let mut buffer = vec![0; LONGEST_START];
    let start = encode(&mut buffer, kind, op_id, fields, secret);
    writer.write_all(start.map_err(|_| io::ErrorKind::InvalidInput)?)
}

/// Puts what [`write_start`] writes into `buffer`, or fails as [`Writer`] does if it does not fit.
fn encode<'a, 'b>(
    buffer: &'b mut [u8],
    kind: u16,
    op_id: u64,
    fields: impl Iterator<Item = (u16, &'a [u8])> + Clone,
    secret: Option<(u16, usize)>,
) -> Result<&'b [u8], EncodeError> {
    let number = |length| u32::try_from(length).map_err(|_| EncodeError::LengthOutOfBounds);
    let lengths = fields.clone().map(|(_, value)| value.len());
    let lengths = lengths.chain(secret.map(|(_, length)| length));
    let length = lengths.fold(0, |sum: usize, length| {
        sum.saturating_add(length).saturating_add(FIELD_HEAD.into())
    });
    let mut frame = Writer::new(buffer);
    frame.array(&number(length)?.to_be_bytes())?;
    frame.array(&PROTO.to_be_bytes())?;
    frame.array(&kind.to_be_bytes())?;
    frame.u64(op_id)?;
    for (tag, value) in fields {
        frame.array(&tag.to_be_bytes())?;
        frame.bytes(value, 0..=u32::MAX)?;
    }
    if let Some((tag, length)) = secret {
        frame.array(&tag.to_be_bytes())?;
        frame.array(&number(length)?.to_be_bytes())?;
    }
    frame.finish()
}

/// Writes the refusal frame for a frame that was not read (ADR 0060 section 1). For a stream that
/// ended there is none, and nothing is written. The caller closes the connection in every case.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_refusal(writer: &mut impl Write, error: &FrameError) -> io::Result<()> {
    let (op_id, code) = match *error {
        FrameError::Stream(_) => return Ok(()),
        FrameError::Outdated { op_id } => (op_id, CLIENT_OUTDATED),
        FrameError::Invalid { op_id, .. } => (op_id, INVALID_REQUEST),
    };
    let code: &[u8] = &code.to_be_bytes();
    write_frame(writer, REFUSAL.0, op_id, [(CODE, code)].into_iter())
}
