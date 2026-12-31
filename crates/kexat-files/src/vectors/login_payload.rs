//! Checks the payloads of a login and an API key against `Vectors/0.1/version-payload.txt`, which a second
//! implementation made from the text of ADR 0051.

use kexat_types::{BorrowedSecret, RecordKind};
use kexat_wire::DecodeError;

use super::unhex;
use crate::{
    ApiKeyPayload, LoginPayload, PayloadEncodeError, PayloadError, SeedRecord, SeedRecordError,
};

const VECTORS: &str = include_str!("../../../../Vectors/0.1/version-payload.txt");

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    Accepted,
    Refused,
    /// A payload that the encoder refuses for its row. There are no bytes to read.
    WrongRow,
    /// A kind that no payload can state. There are no bytes to read.
    Unwritable,
    /// A payload in the row of a canary, which `RecordKind` does not have.
    OtherRow,
}

/// The bytes of an optional field, which the file writes as `-` when it is absent.
fn optional(cell: &str) -> Option<Vec<u8>> {
    (cell != "-").then(|| unhex(cell))
}

/// Checks one line.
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
    let row = match row {
        "1" => RecordKind::ApiKey,
        "3" => RecordKind::Login,
        "9" => return Kind::OtherRow,
        _ => panic!("a row that this test does not know: {row}"),
    };
    if bytes == "-" {
        if result == "item_type" {
            // The type of a payload gives its kind.
            assert!(!["1", "3"].contains(&kind), "{case}");
            return Kind::Unwritable;
        }
        assert_eq!(result, "other_row_type", "{case}");
        let name = unhex(name);
        let name = str::from_utf8(&name).unwrap();
        let mut buffer = [0xee; 256];
        let written = match kind {
            "1" => {
                let value = unhex(value);
                let value = BorrowedSecret::new(&value);
                ApiKeyPayload { name, value }.encode(row, &mut buffer)
            }
            "3" => {
                let password = optional(password);
                let username = optional(username);
                let seed = optional(seed);
                LoginPayload {
                    name,
                    password: password.as_deref().map(BorrowedSecret::new),
                    username: username.as_deref().map(|it| str::from_utf8(it).unwrap()),
                    seed: seed
                        .as_deref()
                        .map(|it| SeedRecord::decode(it).ok().unwrap()),
                }
                .encode(row, &mut buffer)
            }
            _ => panic!("a kind that this test does not know: {kind}"),
        };
        assert_eq!(written, Err(PayloadEncodeError::WrongKind), "{case}");
        assert!(buffer == [0xee; 256], "{case}");
        return Kind::WrongRow;
    }
    let bytes = unhex(bytes);
    let input = BorrowedSecret::new(&bytes);
    let login = LoginPayload::decode(row, &input);
    let api_key = ApiKeyPayload::decode(row, &input);
    if result == "ok" {
        assert_eq!((version, kind), ("1", &*row.number().to_string()), "{case}");
        let mut written = Vec::new();
        match row {
            RecordKind::ApiKey => {
                assert_eq!((password, username, seed), ("?", "?", "?"), "{case}");
                assert_eq!(login.err(), Some(PayloadError::WrongKind), "{case}");
                let read = api_key.ok().unwrap();
                assert!(read.name.as_bytes() == unhex(name), "{case}");
                assert!(read.value.expose() == unhex(value), "{case}");
                written.resize(read.encoded_length().unwrap(), 0);
                read.encode(row, &mut written).unwrap();
            }
            RecordKind::Login => {
                assert_eq!(value, "?", "{case}");
                assert_eq!(api_key.err(), Some(PayloadError::WrongKind), "{case}");
                let read = login.ok().unwrap();
                assert!(read.name.as_bytes() == unhex(name), "{case}");
                let read_password = read.password.as_ref().map(|it| it.expose());
                assert!(read_password == optional(password).as_deref(), "{case}");
                let read_username = read.username.map(str::as_bytes);
                assert!(read_username == optional(username).as_deref(), "{case}");
                assert_eq!(read.seed.is_some(), seed != "-", "{case}");
                if let Some(seed) = optional(seed) {
                    assert!(bytes.ends_with(&seed), "{case}");
                }
                written.resize(read.encoded_length().unwrap(), 0);
                read.encode(row, &mut written).unwrap();
            }
        }
        assert!(written == bytes, "{case}");
        return Kind::Accepted;
    }
    let error = match result {
        "seed_record_form" => PayloadError::SeedRecord(SeedRecordError::UnknownVersion),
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
    // The decoder of the other kind looks at no field after the kind.
    let other_error = match bytes[..] {
        [] | [1] => PayloadError::Field(DecodeError::UnexpectedEnd),
        [1, _, ..] => PayloadError::WrongKind,
        _ => PayloadError::UnknownVersion,
    };
    let (own, other) = match row {
        RecordKind::ApiKey => (api_key.err(), login.err()),
        RecordKind::Login => (login.err(), api_key.err()),
    };
    assert_eq!((own, other), (Some(error), Some(other_error)), "{case}");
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
            count(Kind::WrongRow),
            count(Kind::Unwritable),
            count(Kind::OtherRow),
        ],
        [15, 90, 2, 16, 5]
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
