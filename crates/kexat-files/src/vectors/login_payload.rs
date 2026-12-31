//! Checks the payload of a login against `Vectors/0.1/version-payload.txt`, which a second
//! implementation made from the text of ADR 0051.

use kexat_types::{BorrowedSecret, RecordKind};
use kexat_wire::DecodeError;

use super::unhex;
use crate::{LoginPayload, PayloadError};

const VECTORS: &str = include_str!("../../../../Vectors/0.1/version-payload.txt");

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    Accepted,
    Refused,
    /// Values that a login cannot hold. There are no bytes to read.
    Unwritable,
    /// A payload with an authenticator seed, which this crate does not read yet.
    WithSeed,
    /// A payload in a row that is no login.
    OtherRow,
}

/// The bytes of an optional field, which the file writes as `-` when it is absent.
fn optional(cell: &str) -> Option<Vec<u8>> {
    (cell != "-").then(|| unhex(cell))
}

/// Checks one line. A failure names the case and prints no payload.
fn check(line: &str) -> Kind {
    let columns: Vec<&str> = line.split('\t').collect();
    let [
        result,
        bytes,
        version,
        kind,
        name,
        value,
        password,
        username,
        seed,
        row,
        case,
    ] = columns[..]
    else {
        panic!("a line with {} columns, not eleven", columns.len());
    };
    if row != "3" {
        // `RecordKind` has no canary, the type 9. In the row of an API key nothing is read as a login,
        // and no field after the kind is looked at.
        assert!(["1", "9"].contains(&row), "{case}");
        if row == "1" && bytes != "-" {
            let bytes = unhex(bytes);
            let error = match bytes[..] {
                [] | [1] => PayloadError::Field(DecodeError::UnexpectedEnd),
                [1, _, ..] => PayloadError::WrongKind,
                _ => PayloadError::UnknownVersion,
            };
            let read = LoginPayload::decode(RecordKind::ApiKey, &BorrowedSecret::new(&bytes));
            assert_eq!(read.err(), Some(error), "{case}");
        }
        return Kind::OtherRow;
    }
    if bytes == "-" {
        // A `LoginPayload` has no kind and no seed.
        assert!(["item_type", "other_row_type"].contains(&result), "{case}");
        assert_ne!(kind, "3", "{case}");
        return Kind::Unwritable;
    }
    let bytes = unhex(bytes);
    let read = LoginPayload::decode(RecordKind::Login, &BorrowedSecret::new(&bytes));
    let error = match result {
        "ok" => {
            assert_eq!((version, kind, value), ("1", "3", "?"), "{case}");
            let (password, username) = (optional(password), optional(username));
            if let Some(seed) = optional(seed) {
                assert!(bytes.ends_with(&seed), "{case}");
                assert_eq!(read.err(), Some(PayloadError::HasSeed), "{case}");
                return Kind::WithSeed;
            }
            let read = read.ok().unwrap();
            assert!(read.name.as_bytes() == unhex(name), "{case}");
            let read_password = read.password.as_ref().map(|it| it.expose());
            assert!(read_password == password.as_deref(), "{case}");
            assert!(
                read.username.map(str::as_bytes) == username.as_deref(),
                "{case}"
            );
            let mut written = vec![0; read.encoded_length().unwrap()];
            read.encode(RecordKind::Login, &mut written).unwrap();
            assert!(written == bytes, "{case}");
            return Kind::Accepted;
        }
        "seed_record_form" => {
            assert_eq!(read.err(), Some(PayloadError::HasSeed), "{case}");
            return Kind::WithSeed;
        }
        "payload_version" => PayloadError::UnknownVersion,
        "item_type" | "other_row_type" => PayloadError::WrongKind,
        "truncated" => PayloadError::Field(DecodeError::UnexpectedEnd),
        "under_length_minimum" | "over_length_cap" => {
            PayloadError::Field(DecodeError::LengthOutOfBounds)
        }
        "not_utf8" => PayloadError::Field(DecodeError::InvalidText),
        "bad_presence_byte" => PayloadError::Field(DecodeError::InvalidPresence),
        "trailing_bytes" => PayloadError::Field(DecodeError::TrailingBytes),
        _ => panic!("a result that this test does not know: {result}"),
    };
    assert_eq!(read.err(), Some(error), "{case}");
    Kind::Refused
}

#[test]
fn the_vectors_of_the_payload_hold() {
    let mut lines = VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some(
            "# result\tbytes\tpayload_version\titem_type\tname\tvalue\tpassword\tusername\t\
             seed_record\trow_type\tcase"
        )
    );
    let kinds: Vec<Kind> = lines
        .filter(|line| !line.starts_with('#'))
        .map(check)
        .collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    // A case that is lost changes one of the numbers.
    assert_eq!(
        [
            count(Kind::Accepted),
            count(Kind::Refused),
            count(Kind::Unwritable),
            count(Kind::WithSeed),
            count(Kind::OtherRow),
        ],
        [4, 54, 9, 10, 51]
    );
}

#[test]
fn a_damaged_cell_fails_in_every_accepted_line() {
    let accepted = |line: &&str| !line.starts_with('#') && matches!(check(line), Kind::Accepted);
    for line in VECTORS.lines().filter(accepted) {
        for cell in 0..10 {
            let mut columns: Vec<String> = line.split('\t').map(str::to_owned).collect();
            columns[cell].push('x');
            let damaged = columns.join("\t");
            assert!(
                std::panic::catch_unwind(|| check(&damaged)).is_err(),
                "{damaged}"
            );
        }
    }
}
