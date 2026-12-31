use kexat_types::{BorrowedSecret, RecordKind};

use crate::payload::{self, SECRET, TEXT, field_length};
use crate::{PayloadEncodeError, PayloadError};

/// The payload of one version of an API key: the bytes that the vault seals (ADR 0051, amendments of
/// 2026-12-23 and 2026-12-30).
///
/// It borrows every field from memory that the caller locks and wipes. It cannot be printed or
/// copied as a whole, like [`LoginPayload`](crate::LoginPayload).
pub struct ApiKeyPayload<'a> {
    /// The name that the owner gave the key. The layout allows an empty one. Whether it may be saved
    /// is a rule of saving (ADR 0051).
    pub name: &'a str,
    /// The key itself. The shortest one that may be saved is a rule of saving too.
    pub value: BorrowedSecret<'a>,
}

impl<'a> ApiKeyPayload<'a> {
    /// Takes the payload apart. `row` is the kind that the row of the record states. Call it only on
    /// bytes whose seal has verified.
    ///
    /// # Errors
    ///
    /// The first check that fails, in the order of the fields. A length is checked before the bytes
    /// that it announces are read.
    pub fn decode(row: RecordKind, input: &BorrowedSecret<'a>) -> Result<Self, PayloadError> {
        let mut reader = payload::start(RecordKind::ApiKey, row, input)?;
        let name = reader.text(TEXT)?;
        let value = BorrowedSecret::new(reader.bytes(SECRET)?);
        reader.finish()?;
        Ok(Self { name, value })
    }

    /// The number of bytes that [`ApiKeyPayload::encode`] writes, for the size of its buffer.
    ///
    /// # Errors
    ///
    /// [`PayloadEncodeError::FieldLength`] if a field has a length outside its bounds.
    pub fn encoded_length(&self) -> Result<usize, PayloadEncodeError> {
        let name = field_length(self.name.len(), TEXT)?;
        let value = field_length(self.value.expose().len(), SECRET)?;
        // The 2 is the version and the kind. Both fields are within their bounds, so the sum does not
        // overflow.
        Ok([2, name, value].iter().sum())
    }

    /// Writes the payload into `buffer`, which it fills exactly. The bytes hold secrets, so the caller
    /// locks and wipes the buffer.
    ///
    /// `row` is the kind that the row of the record states. In a row of another kind nobody could read
    /// the payload again.
    ///
    /// # Errors
    ///
    /// [`PayloadEncodeError`] if the row is of another kind, or a field or the buffer has a wrong
    /// length. Nothing is written then.
    pub fn encode(&self, row: RecordKind, buffer: &mut [u8]) -> Result<(), PayloadEncodeError> {
        if row != RecordKind::ApiKey {
            return Err(PayloadEncodeError::WrongKind);
        }
        payload::encode(
            RecordKind::ApiKey,
            self.encoded_length()?,
            buffer,
            |writer| {
                writer.text(self.name, TEXT)?;
                writer.bytes(self.value.expose(), SECRET)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use kexat_wire::DecodeError;

    use super::*;

    const CAP: usize = 65_536;

    fn key<'a>(name: &'a str, value: &'a [u8]) -> ApiKeyPayload<'a> {
        ApiKeyPayload {
            name,
            value: BorrowedSecret::new(value),
        }
    }

    fn encoded(payload: &ApiKeyPayload) -> Vec<u8> {
        let mut buffer = vec![0xee; payload.encoded_length().unwrap()];
        payload.encode(RecordKind::ApiKey, &mut buffer).unwrap();
        buffer
    }

    fn decoded(row: RecordKind, bytes: &[u8]) -> Result<ApiKeyPayload<'_>, PayloadError> {
        ApiKeyPayload::decode(row, &BorrowedSecret::new(bytes))
    }

    #[test]
    fn every_field_works_at_its_bounds_and_not_a_byte_outside_them() {
        let longest = "é".repeat(CAP / 2);
        for (name, value) in [(longest.as_str(), longest.as_bytes()), ("", &[0xff])] {
            let bytes = encoded(&key(name, value));
            assert_eq!(bytes.len(), 2 + 4 + name.len() + 4 + value.len());
            let read = decoded(RecordKind::ApiKey, &bytes).ok().unwrap();
            assert!(read.name == name && read.value.expose() == value);
        }
        let over = "x".repeat(CAP + 1);
        for payload in [
            key(&over, b"made up"),
            key("made up", over.as_bytes()),
            key("made up", b""),
        ] {
            let mut buffer = vec![0xee; 3 * CAP];
            let refused = PayloadEncodeError::FieldLength;
            assert_eq!(payload.encoded_length(), Err(refused));
            assert_eq!(
                payload.encode(RecordKind::ApiKey, &mut buffer),
                Err(refused)
            );
            assert!(buffer.iter().all(|byte| *byte == 0xee));
        }

        // The decoder reads the length alone: no byte of the field follows.
        for (start, length, error) in [
            (&b"\x01\x01"[..], 65_536, DecodeError::UnexpectedEnd),
            (b"\x01\x01", 65_537, DecodeError::LengthOutOfBounds),
            (b"\x01\x01\0\0\0\0", 0, DecodeError::LengthOutOfBounds),
            (b"\x01\x01\0\0\0\0", 65_536, DecodeError::UnexpectedEnd),
            (b"\x01\x01\0\0\0\0", 65_537, DecodeError::LengthOutOfBounds),
        ] {
            let bytes = [start, &u32::to_be_bytes(length)].concat();
            let read = decoded(RecordKind::ApiKey, &bytes);
            assert_eq!(read.err(), Some(PayloadError::Field(error)));
        }
    }

    #[test]
    fn every_other_version_and_kind_is_refused() {
        let bytes = encoded(&key("made up", b"made up"));
        for (index, error) in [
            (0, PayloadError::UnknownVersion),
            (1, PayloadError::WrongKind),
        ] {
            for other in (0..=u8::MAX).filter(|other| *other != 1) {
                let mut changed = bytes.clone();
                changed[index] = other;
                let read = decoded(RecordKind::ApiKey, &changed);
                assert_eq!(read.err(), Some(error));
            }
        }
        // The payload of an API key, and that of a login, in the row of a login.
        for kind in [1, 3] {
            let mut bytes = bytes.clone();
            bytes[1] = kind;
            let read = decoded(RecordKind::Login, &bytes);
            assert_eq!(read.err(), Some(PayloadError::WrongKind));
        }
    }

    #[test]
    fn a_buffer_of_another_length_is_refused_and_not_touched() {
        let payload = key("made up", b"made up");
        let length = payload.encoded_length().unwrap();
        for wrong in [0, length - 1, length + 1] {
            let mut buffer = vec![0xee; wrong];
            let refused = Err(PayloadEncodeError::BufferLength);
            assert_eq!(payload.encode(RecordKind::ApiKey, &mut buffer), refused);
            assert!(buffer.iter().all(|byte| *byte == 0xee));
        }
    }
}
