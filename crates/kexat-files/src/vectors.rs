//! Checks the name of a generation against `Vectors/0.1/current-file.txt`, which a second
//! implementation made from the text of ADR 0016.

use crate::{GenerationNameError, generation_name, parse_generation_name};
use kexat_types::GenerationNumber;

const VECTORS: &str = include_str!("../../../Vectors/0.1/current-file.txt");

/// The bytes that a column holds in hexadecimal.
fn unhex(digits: &str) -> Vec<u8> {
    let hexadecimal = |digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    assert!(
        digits.len().is_multiple_of(2) && digits.bytes().all(hexadecimal),
        "not whole bytes in hexadecimal: {digits}"
    );
    let pairs = digits.as_bytes().chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The number that a column holds in decimal. `None` when it is over the largest `u64`.
fn decimal(digits: &str) -> Option<u64> {
    assert!(
        !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit()),
        "not a number in decimal: {digits}"
    );
    digits.parse().ok()
}

#[test]
fn a_damaged_hexadecimal_cell_is_refused() {
    for cell in ["6", "673", "+7", "6A", "6g"] {
        let read = std::panic::catch_unwind(|| unhex(cell));
        assert!(read.is_err(), "{cell}");
    }
}

#[test]
fn a_damaged_number_cell_is_refused() {
    for cell in ["", "?", "+7", "1844674407370955161x"] {
        let read = std::panic::catch_unwind(|| decimal(cell));
        assert!(read.is_err(), "{cell}");
    }
}

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    Accepted,
    Refused,
    /// A number that no generation has. There is no name to read.
    Unnamed,
}

/// Checks one line. Every cell before the name of the case is read.
fn check(line: &str) -> Kind {
    let columns: Vec<&str> = line.split('\t').collect();
    let [result, bytes, number, text, _] = columns[..] else {
        panic!("not five columns: {line}");
    };
    let error = match result {
        "ok" => {
            let generation = GenerationNumber::new(decimal(number).unwrap()).unwrap();
            let name = generation_name(generation);
            assert_eq!(
                parse_generation_name(&unhex(bytes)),
                Ok(generation),
                "{line}"
            );
            assert_eq!(name.as_bytes(), unhex(text), "{line}");
            return Kind::Accepted;
        }
        "generation_range" => {
            assert_eq!((bytes, text), ("-", "?"), "{line}");
            let generation = decimal(number).map(GenerationNumber::new);
            assert!(generation.is_none_or(|it| it.is_err()), "{line}");
            return Kind::Unnamed;
        }
        "too_short" => GenerationNameError::TooShort,
        "too_long" => GenerationNameError::TooLong,
        "first_byte" => GenerationNameError::WrongPrefix,
        "digit" => GenerationNameError::NotADigit,
        "leading_zero" => GenerationNameError::LeadingZero,
        "over_width" => GenerationNameError::TooLarge,
        _ => panic!("a result that this test does not know: {line}"),
    };
    assert_eq!((number, text), ("?", "?"), "{line}");
    assert_eq!(parse_generation_name(&unhex(bytes)), Err(error), "{line}");
    Kind::Refused
}

#[test]
fn the_vectors_of_current_hold() {
    let mut lines = VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some("# result\tbytes\tgeneration\ttext\tcase")
    );
    let kinds: Vec<Kind> = lines.map(check).collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    // A case that is lost changes one of the numbers.
    assert_eq!(count(Kind::Accepted), 4);
    assert_eq!(count(Kind::Refused), 24);
    assert_eq!(count(Kind::Unnamed), 2);
}

/// Damages every cell but the name of the case.
#[test]
fn a_damaged_cell_fails_in_every_line() {
    for line in VECTORS.lines().skip(1) {
        for cell in 0..4 {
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
