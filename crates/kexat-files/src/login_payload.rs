use kexat_types::{BorrowedSecret, RecordKind};
use kexat_wire::EncodeError;

use crate::payload::{self, SECRET, TEXT, field_length};
use crate::{PayloadEncodeError, PayloadError, SeedRecord};

/// The payload of one version of a login: the bytes that the vault seals (ADR 0051, amendments of
/// 2026-12-23 and 2026-12-30).
///
/// It borrows every field from memory that the caller locks and wipes. All of it is sealed, the name
/// and the username too, so it cannot be printed or copied as a whole:
///
/// ```
/// # use kexat_files::LoginPayload;
/// fn take(_: LoginPayload) {}
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_files::LoginPayload;
/// fn take(payload: LoginPayload) {
///     format!("{payload:?}");
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_files::LoginPayload;
/// fn copy<T: Clone>(_: T) {}
/// fn take(payload: LoginPayload) {
///     copy(payload);
/// }
/// ```
pub struct LoginPayload<'a> {
    /// The name that the owner gave the login. The layout allows an empty one. Whether it may be
    /// saved is a rule of saving (ADR 0051).
    pub name: &'a str,
    /// The password.
    pub password: Option<BorrowedSecret<'a>>,
    /// The username. The layout keeps an empty one apart from none. Which of the two is saved is a
    /// rule of saving (ADR 0051).
    pub username: Option<&'a str>,
    /// The seed of the login codes.
    pub seed: Option<SeedRecord<'a>>,
}

impl<'a> LoginPayload<'a> {
    /// Takes the payload apart. `row` is the kind that the row of the record states. Call it only on
    /// bytes whose seal has verified.
    ///
    /// # Errors
    ///
    /// The first check that fails, in the order of the fields. A length is checked before the bytes
    /// that it announces are read.
    pub fn decode(row: RecordKind, input: &BorrowedSecret<'a>) -> Result<Self, PayloadError> {
        let mut reader = payload::start(RecordKind::Login, row, input)?;
        let name = reader.text(TEXT)?;
        let password = reader.optional(|reader| reader.bytes(SECRET))?;
        let username = reader.optional(|reader| reader.text(TEXT))?;
        let seed = reader
            .optional(|reader| reader.bytes(SeedRecord::ENCODED_LENGTH))?
            .map(SeedRecord::decode)
            .transpose()
            .map_err(PayloadError::SeedRecord)?;
        reader.finish()?;
        Ok(Self {
            name,
            password: password.map(BorrowedSecret::new),
            username,
            seed,
        })
    }

    /// The number of bytes that [`LoginPayload::encode`] writes, for the size of its buffer.
    ///
    /// # Errors
    ///
    /// [`PayloadEncodeError::FieldLength`] if a field has a length outside its bounds.
    pub fn encoded_length(&self) -> Result<usize, PayloadEncodeError> {
        let name = field_length(self.name.len(), TEXT)?;
        let password = self
            .password
            .as_ref()
            .map_or(Ok(0), |secret| field_length(secret.expose().len(), SECRET))?;
        let username = self
            .username
            .map_or(Ok(0), |text| field_length(text.len(), TEXT))?;
        let seed = self.seed.as_ref().map_or(Ok(0), |seed| {
            field_length(seed.encoded_length(), SeedRecord::ENCODED_LENGTH)
        })?;
        // The 5 is the version, the kind and one presence byte for each optional field. Every field
        // is within its bounds, so the sum does not overflow.
        Ok([5, name, password, username, seed].iter().sum())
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
        if row != RecordKind::Login {
            return Err(PayloadEncodeError::WrongKind);
        }
        payload::encode(
            RecordKind::Login,
            self.encoded_length()?,
            buffer,
            |writer| {
                writer.text(self.name, TEXT)?;
                writer.optional(self.password.as_ref(), |writer, secret| {
                    writer.bytes(secret.expose(), SECRET)
                })?;
                writer.optional(self.username, |writer, text| writer.text(text, TEXT))?;
                writer.optional(self.seed.as_ref(), |writer, seed| {
                    let length = u32::try_from(seed.encoded_length())
                        .map_err(|_| EncodeError::LengthOutOfBounds)?;
                    writer.array(&length.to_be_bytes())?;
                    seed.encode(writer)
                })
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use kexat_types::TotpAlgorithm;
    use kexat_wire::DecodeError;

    use super::*;
    use crate::SeedRecordError;

    const CAP: usize = 65_536;

    fn login<'a>(name: &'a str, password: &'a [u8], username: &'a str) -> LoginPayload<'a> {
        LoginPayload {
            name,
            password: Some(BorrowedSecret::new(password)),
            username: Some(username),
            seed: None,
        }
    }

    fn seed(bytes: &[u8]) -> Option<SeedRecord<'_>> {
        SeedRecord::new(TotpAlgorithm::Sha512, 8, 60, BorrowedSecret::new(bytes)).ok()
    }

    fn encoded(payload: &LoginPayload) -> Result<Vec<u8>, PayloadEncodeError> {
        let mut buffer = vec![0xee; payload.encoded_length()?];
        payload.encode(RecordKind::Login, &mut buffer)?;
        Ok(buffer)
    }

    fn decoded(bytes: &[u8]) -> Result<LoginPayload<'_>, PayloadError> {
        LoginPayload::decode(RecordKind::Login, &BorrowedSecret::new(bytes))
    }

    fn check_round_trip(payload: &LoginPayload) -> usize {
        let bytes = encoded(payload).unwrap();
        let read = decoded(&bytes).ok().unwrap();
        let password =
            |payload: &LoginPayload| payload.password.as_ref().map(|it| it.expose().to_vec());
        assert_eq!((read.name, read.username), (payload.name, payload.username));
        assert!(password(&read) == password(payload));
        let seed = |payload: &LoginPayload| {
            let seed = payload.seed.as_ref()?;
            let bytes = seed.seed().expose().to_vec();
            Some((seed.algorithm(), seed.digits(), seed.period(), bytes))
        };
        assert!(seed(&read) == seed(payload));
        bytes.len()
    }

    #[test]
    fn every_field_works_at_its_cap_and_not_a_byte_over_it() {
        let longest = "é".repeat(CAP / 2);
        let over = "x".repeat(CAP + 1);
        let full = login(&longest, longest.as_bytes(), &longest);
        assert_eq!(check_round_trip(&full), 5 + 3 * (4 + CAP));
        let longest_seed = [0xff; 64];
        let full = LoginPayload {
            seed: seed(&longest_seed),
            ..full
        };
        // The largest payload that ADR 0051 gives.
        assert_eq!(check_round_trip(&full), 196_708);
        for payload in [
            login(&over, b"made up", ""),
            login("", over.as_bytes(), ""),
            login("", b"made up", &over),
            // Fewer characters than the cap, but more bytes.
            login("", b"made up", &"é".repeat(CAP / 2 + 1)),
            login("", b"", ""),
        ] {
            let refused = Err(PayloadEncodeError::FieldLength);
            assert_eq!(payload.encoded_length(), refused);
            let mut buffer = vec![0xee; 4 * CAP];
            assert_eq!(
                payload.encode(RecordKind::Login, &mut buffer),
                refused.map(|_: usize| ())
            );
            assert!(buffer.iter().all(|byte| *byte == 0xee));
        }

        // The decoder reads the length alone: no byte of the field follows.
        let announce = |start: &[u8], length: u32| {
            let bytes = [start, &length.to_be_bytes()].concat();
            decoded(&bytes).err()
        };
        for start in [
            &b"\x01\x03"[..],
            b"\x01\x03\0\0\0\0\x01",
            b"\x01\x03\0\0\0\0\0\x01",
        ] {
            let cut_short = Some(PayloadError::Field(DecodeError::UnexpectedEnd));
            assert_eq!(announce(start, 65_536), cut_short);
            for length in [65_537, u32::MAX] {
                let too_long = Some(PayloadError::Field(DecodeError::LengthOutOfBounds));
                assert_eq!(announce(start, length), too_long);
            }
        }
        for (length, error) in [
            (24, DecodeError::LengthOutOfBounds),
            (25, DecodeError::UnexpectedEnd),
            (79, DecodeError::UnexpectedEnd),
            (80, DecodeError::LengthOutOfBounds),
        ] {
            let refused = Some(PayloadError::Field(error));
            assert_eq!(announce(b"\x01\x03\0\0\0\0\0\0\x01", length), refused);
        }
    }

    #[test]
    fn each_optional_field_is_kept_alone_and_with_the_others() {
        for present in 0..8 {
            let payload = LoginPayload {
                name: "made up",
                password: (present & 1 != 0).then(|| BorrowedSecret::new(b"made up")),
                username: (present & 2 != 0).then_some("made up"),
                seed: seed(b"made-up se").filter(|_| present & 4 != 0),
            };
            let fields = [(1, 4 + 7), (2, 4 + 7), (4, 4 + 25)];
            let present = fields.iter().filter(|(bit, _)| present & bit != 0);
            let length: usize = present.map(|(_, length)| length).sum();
            assert_eq!(check_round_trip(&payload), 5 + 4 + 7 + length);
        }
    }

    #[test]
    fn a_wrong_seed_record_is_refused_before_a_byte_that_is_left_over() {
        let payload = LoginPayload {
            seed: seed(b"made-up se"),
            ..login("made up", b"made up", "made up")
        };
        let mut bytes = encoded(&payload).unwrap();
        bytes.push(0);
        let left_over = PayloadError::Field(DecodeError::TrailingBytes);
        assert_eq!(decoded(&bytes).err(), Some(left_over));
        // The record starts with its version, algorithm and digits. The period ends at index 10 and
        // the length of the seed at index 14.
        let record = bytes.len() - 1 - 25;
        let short_seed = SeedRecordError::Field(DecodeError::LengthOutOfBounds);
        for (index, wrong, error) in [
            (0, 2, SeedRecordError::UnknownVersion),
            (1, 4, SeedRecordError::UnknownAlgorithm),
            (2, 9, SeedRecordError::UnknownDigits),
            (10, 31, SeedRecordError::UnknownPeriod),
            (14, 9, short_seed),
        ] {
            let mut bytes = bytes.clone();
            bytes[record + index] = wrong;
            assert_eq!(decoded(&bytes).err(), Some(PayloadError::SeedRecord(error)));
        }
    }

    #[test]
    fn names_with_other_letters_and_control_characters_are_kept() {
        check_round_trip(&login("Müller\n日本\0", &[0, 0xff], "\t名前"));
    }

    #[test]
    fn an_empty_text_is_not_an_absent_one() {
        let none = LoginPayload {
            name: "",
            password: None,
            username: None,
            seed: None,
        };
        assert_eq!(check_round_trip(&none), 9);
        assert_eq!(check_round_trip(&login("", b"x", "")), 18);
    }

    #[test]
    fn every_other_version_and_kind_is_refused() {
        let bytes = encoded(&login("made up", b"made up", "made up")).unwrap();
        for (index, own, error) in [
            (0, 1, PayloadError::UnknownVersion),
            (1, 3, PayloadError::WrongKind),
        ] {
            for other in (0..=u8::MAX).filter(|other| *other != own) {
                let mut changed = bytes.clone();
                changed[index] = other;
                assert_eq!(decoded(&changed).err(), Some(error));
            }
        }
        // The payload of a login, and that of an API key, in the row of an API key.
        for kind in [3, 1] {
            let mut bytes = bytes.clone();
            bytes[1] = kind;
            let read = LoginPayload::decode(RecordKind::ApiKey, &BorrowedSecret::new(&bytes));
            assert_eq!(read.err(), Some(PayloadError::WrongKind));
        }
    }

    #[test]
    fn the_first_wrong_field_gives_the_error() {
        let cut_short = PayloadError::Field(DecodeError::UnexpectedEnd);
        for row in [RecordKind::Login, RecordKind::ApiKey] {
            for (bytes, error) in [
                (&b""[..], cut_short),
                (b"\x02", PayloadError::UnknownVersion),
                (b"\x02\x09", PayloadError::UnknownVersion),
                (b"\x01", cut_short),
                (b"\x01\x09", PayloadError::WrongKind),
            ] {
                let read = LoginPayload::decode(row, &BorrowedSecret::new(bytes));
                assert_eq!(read.err(), Some(error));
            }
        }
        // A text that is not UTF-8, with a wrong field after it: first the name, then the username.
        for bytes in [
            &b"\x01\x03\0\0\0\x01\xff\x01\0\0\0\x05"[..],
            b"\x01\x03\0\0\0\0\0\x01\0\0\0\x01\xff\x02",
        ] {
            let error = PayloadError::Field(DecodeError::InvalidText);
            assert_eq!(decoded(bytes).err(), Some(error));
        }
    }

    #[test]
    fn a_row_of_another_kind_is_refused_and_not_touched() {
        let payload = login("made up", b"made up", "made up");
        let mut buffer = vec![0xee; payload.encoded_length().unwrap()];
        assert_eq!(
            payload.encode(RecordKind::ApiKey, &mut buffer),
            Err(PayloadEncodeError::WrongKind)
        );
        assert!(buffer.iter().all(|byte| *byte == 0xee));
    }

    #[test]
    fn a_buffer_of_another_length_is_refused_and_not_touched() {
        let payload = login("made up", b"made up", "made up");
        let length = payload.encoded_length().unwrap();
        for wrong in [0, length - 1, length + 1] {
            let mut buffer = vec![0xee; wrong];
            assert_eq!(
                payload.encode(RecordKind::Login, &mut buffer),
                Err(PayloadEncodeError::BufferLength)
            );
            assert!(buffer.iter().all(|byte| *byte == 0xee));
        }
    }
}
