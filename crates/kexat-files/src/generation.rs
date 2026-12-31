use kexat_types::GenerationNumber;

/// The length of the longest name: `g` and the 20 digits of the largest number. A reader of `CURRENT`
/// asks for one byte more, so that it notices a longer file without reading it all.
pub const LONGEST_GENERATION_NAME: usize = 21;

/// The check that the name of a generation failed. It holds no byte of the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationNameError {
    /// The name has fewer than 2 bytes.
    TooShort,
    /// The name has more than [`LONGEST_GENERATION_NAME`] bytes.
    TooLong,
    /// The first byte is not `g`.
    WrongPrefix,
    /// A later byte is not one of the digits 0 to 9.
    NotADigit,
    /// The first digit is 0.
    LeadingZero,
    /// The number is over the largest `u64`.
    TooLarge,
}

/// The name of a generation: `g` and its number in decimal. The directory of the generation has this
/// name, and `CURRENT` holds it and nothing else (ADR 0016, amendment of 2026-12-30).
pub fn generation_name(generation: GenerationNumber) -> String {
    format!("g{}", generation.get())
}

/// Takes the number out of the name of a generation. Each number has exactly one name.
///
/// # Errors
///
/// The first check that fails, in the order of [`GenerationNameError`], which is the order of the
/// ADR.
pub fn parse_generation_name(name: &[u8]) -> Result<GenerationNumber, GenerationNameError> {
    if name.len() < 2 {
        return Err(GenerationNameError::TooShort);
    }
    if name.len() > LONGEST_GENERATION_NAME {
        return Err(GenerationNameError::TooLong);
    }
    let digits = name
        .strip_prefix(b"g")
        .ok_or(GenerationNameError::WrongPrefix)?;
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err(GenerationNameError::NotADigit);
    }
    if digits.starts_with(b"0") {
        return Err(GenerationNameError::LeadingZero);
    }
    let number = std::str::from_utf8(digits)
        .map_err(|_| GenerationNameError::NotADigit)?
        .parse()
        .map_err(|_| GenerationNameError::TooLarge)?;
    GenerationNumber::new(number).map_err(|_| GenerationNameError::LeadingZero)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_and_its_number_give_each_other() {
        for (name, number) in [
            ("g1", 1),
            ("g7", 7),
            ("g10", 10),
            ("g18446744073709551615", u64::MAX),
        ] {
            let generation = GenerationNumber::new(number).unwrap();
            assert_eq!(parse_generation_name(name.as_bytes()), Ok(generation));
            assert_eq!(generation_name(generation), name);
        }
    }

    #[test]
    fn every_other_form_is_refused_by_the_first_check_that_fails() {
        use GenerationNameError::*;
        let refused: [(&[u8], GenerationNameError); 27] = [
            (b"", TooShort),
            (b"g", TooShort),
            (b"7", TooShort),
            (b"g100000000000000000000\n", TooLong),
            (b"x000000000000000000000", TooLong),
            (b"77", WrongPrefix),
            (b"G7", WrongPrefix),
            (b"../g7", WrongPrefix),
            (b"\xef\xbb\xbfg7", WrongPrefix),
            (b"g+7", NotADigit),
            (b"g-7", NotADigit),
            (b"g 7", NotADigit),
            (b"g7\n", NotADigit),
            (b"g7\r\n", NotADigit),
            (b"g7\0", NotADigit),
            (b"g7 ", NotADigit),
            (b"g7/", NotADigit),
            (b"g7:", NotADigit),
            (b"g07\n", NotADigit),
            (b"g7a", NotADigit),
            (b"g07x", NotADigit),
            ("g\u{0667}".as_bytes(), NotADigit),
            (b"g0", LeadingZero),
            (b"g07", LeadingZero),
            (b"g00000000000000000000", LeadingZero),
            (b"g18446744073709551616", TooLarge),
            (b"g99999999999999999999", TooLarge),
        ];
        for (name, error) in refused {
            assert_eq!(parse_generation_name(name), Err(error), "{name:?}");
        }
    }
}
