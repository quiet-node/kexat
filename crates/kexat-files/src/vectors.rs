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
        let generation = number.parse().ok().map(GenerationNumber::new);
        let error = match result {
            "ok" => {
                accepted += 1;
                let generation = generation.unwrap().unwrap();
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
                assert!(
                    !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()),
                    "{case}"
                );
                assert!(
                    generation.is_none_or(|generation| generation.is_err()),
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
