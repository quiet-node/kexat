//! Checks the seed record of a login against `Vectors/0.1/totp-seed-record.txt`, which a second
//! implementation made from the text of ADR 0045.

use kexat_types::{BorrowedSecret, TotpAlgorithm};
use kexat_wire::{DecodeError, Writer};

use super::{decimal, unhex};
use crate::{SeedRecord, SeedRecordError};

const VECTORS: &str = include_str!("../../../../Vectors/0.1/totp-seed-record.txt");

/// Checks one line and tells whether its record is accepted.
fn check(line: &str) -> bool {
    let columns: Vec<&str> = line.split('\t').collect();
    let [
        result,
        bytes,
        version,
        algorithm,
        digits,
        period,
        seed,
        case,
    ] = columns[..]
    else {
        panic!("a line with {} columns, not eight", columns.len());
    };
    let bytes = unhex(bytes);
    let read = SeedRecord::decode(&bytes);
    let error = match result {
        "ok" => {
            assert_eq!(version, "1", "{case}");
            let algorithm = match algorithm {
                "1" => TotpAlgorithm::Sha1,
                "2" => TotpAlgorithm::Sha256,
                "3" => TotpAlgorithm::Sha512,
                _ => panic!("an algorithm that this test does not know: {algorithm}"),
            };
            let read = read.ok().unwrap();
            assert_eq!(read.algorithm(), algorithm, "{case}");
            assert_eq!(Some(read.digits().into()), decimal(digits), "{case}");
            assert_eq!(Some(read.period()), decimal(period), "{case}");
            assert!(read.seed().expose() == unhex(seed), "{case}");
            let seed = BorrowedSecret::new(read.seed().expose());
            let made = SeedRecord::new(algorithm, read.digits(), read.period(), seed);
            let made = made.ok().unwrap();
            let mut buffer = vec![0; made.encoded_length()];
            let mut writer = Writer::new(&mut buffer);
            made.encode(&mut writer).unwrap();
            assert!(writer.finish() == Ok(&bytes[..]), "{case}");
            return true;
        }
        // The file has one result for three fields, and the case names the field.
        "bad_enumeration" => match case {
            _ if case.starts_with("record version") => SeedRecordError::UnknownVersion,
            _ if case.starts_with("algorithm") => SeedRecordError::UnknownAlgorithm,
            _ => {
                assert!(case.ends_with(" digits"), "{case}");
                SeedRecordError::UnknownDigits
            }
        },
        "period" => SeedRecordError::UnknownPeriod,
        "under_length_minimum" | "over_length_cap" => {
            SeedRecordError::Field(DecodeError::LengthOutOfBounds)
        }
        "truncated" => SeedRecordError::Field(DecodeError::UnexpectedEnd),
        "trailing_bytes" => SeedRecordError::Field(DecodeError::TrailingBytes),
        _ => panic!("a result that this test does not know: {result}"),
    };
    assert_eq!(read.err(), Some(error), "{case}");
    false
}

#[test]
fn the_vectors_of_the_seed_record_hold() {
    let mut lines = VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some("# result\tbytes\trecord_version\talgorithm\tdigits\tperiod\tseed\tcase")
    );
    let accepted: Vec<bool> = lines
        .filter(|line| !line.starts_with('#'))
        .map(check)
        .collect();
    let count = |kind| accepted.iter().filter(|it| **it == kind).count();
    // A case that is lost changes one of the numbers.
    assert_eq!([count(true), count(false)], [8, 17]);
}

#[test]
fn a_damaged_cell_fails_in_every_accepted_line() {
    let accepted = |line: &&str| !line.starts_with('#') && check(line);
    for line in VECTORS.lines().filter(accepted) {
        for cell in 0..7 {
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
