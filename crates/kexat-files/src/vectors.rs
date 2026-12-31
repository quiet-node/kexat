//! Checks the name of a generation against `Vectors/0.1/current-file.txt`, which a second
//! implementation made from the text of ADR 0016.

use crate::{GenerationNameError, generation_name, parse_generation_name};
use kexat_types::GenerationNumber;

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

#[test]
fn the_vectors_of_current_hold() {
    let file = include_str!("../../../Vectors/0.1/current-file.txt");
    let (mut accepted, mut refused, mut unnamed) = (0, 0, 0);
    let mut lines = file.lines();
    assert_eq!(
        lines.next(),
        Some("# result\tbytes\tgeneration\ttext\tcase")
    );
    for case in lines {
        let columns: Vec<&str> = case.split('\t').collect();
        let [result, bytes, number, text, _] = columns[..] else {
            panic!("not five columns: {case}");
        };
        let error = match result {
            "ok" => {
                accepted += 1;
                let generation = GenerationNumber::new(decimal(number).unwrap()).unwrap();
                assert_eq!(
                    parse_generation_name(&unhex(bytes)),
                    Ok(generation),
                    "{case}"
                );
                assert_eq!(
                    generation_name(generation).as_bytes(),
                    unhex(text),
                    "{case}"
                );
                continue;
            }
            // A number that no generation has. There is no name to read.
            "generation_range" => {
                unnamed += 1;
                assert_eq!(bytes, "-", "{case}");
                let number = decimal(number);
                assert!(
                    number.is_none_or(|number| GenerationNumber::new(number).is_err()),
                    "{case}"
                );
                continue;
            }
            "too_short" => GenerationNameError::TooShort,
            "too_long" => GenerationNameError::TooLong,
            "first_byte" => GenerationNameError::WrongPrefix,
            "digit" => GenerationNameError::NotADigit,
            "leading_zero" => GenerationNameError::LeadingZero,
            "over_width" => GenerationNameError::TooLarge,
            _ => panic!("a result that this test does not know: {case}"),
        };
        refused += 1;
        assert_eq!(parse_generation_name(&unhex(bytes)), Err(error), "{case}");
    }
    // A case that is lost changes one of the numbers.
    assert_eq!((accepted, refused, unnamed), (4, 24, 2));
}
