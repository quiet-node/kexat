use std::ops::RangeInclusive;

/// The rule that refused input breaks. It holds nothing of the input, which can be a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The input ends before the field does.
    UnexpectedEnd,
    /// The length is outside the bounds of the field.
    LengthOutOfBounds,
    /// The text is not valid UTF-8.
    InvalidText,
    /// The presence byte is neither 0 nor 1.
    InvalidPresence,
    /// Bytes are left after the last field.
    TrailingBytes,
}

/// Reads fields one after another from bytes that can hold anything.
///
/// It copies nothing: what it returns points into the input, so a secret stays in the caller's
/// locked memory. The last call is [`Reader::finish`], which refuses leftover bytes.
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// Starts at the first byte of `input`.
    pub fn new(input: &'a [u8]) -> Self {
        Self { rest: input }
    }

    /// Reads one byte.
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnexpectedEnd`] if no byte is left.
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        let [byte] = self.array()?;
        Ok(*byte)
    }

    /// Reads a field of `N` bytes, such as an identifier or a key (rule 8).
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnexpectedEnd`] if fewer than `N` bytes are left.
    pub fn array<const N: usize>(&mut self) -> Result<&'a [u8; N], DecodeError> {
        let (field, rest) = self
            .rest
            .split_first_chunk()
            .ok_or(DecodeError::UnexpectedEnd)?;
        self.rest = rest;
        Ok(field)
    }

    /// Reads a byte string and its length (rule 7). `bounds` holds the smallest and the largest
    /// length that the layout allows, and is checked before any byte of the string is taken.
    ///
    /// # Errors
    ///
    /// [`DecodeError::LengthOutOfBounds`] if the length is outside `bounds`,
    /// [`DecodeError::UnexpectedEnd`] if fewer bytes are left than the length says.
    pub fn bytes(&mut self, bounds: RangeInclusive<u32>) -> Result<&'a [u8], DecodeError> {
        let length = u32::from_be_bytes(*self.array()?);
        if !bounds.contains(&length) {
            return Err(DecodeError::LengthOutOfBounds);
        }
        let length = usize::try_from(length).map_err(|_| DecodeError::LengthOutOfBounds)?;
        let (field, rest) = self
            .rest
            .split_at_checked(length)
            .ok_or(DecodeError::UnexpectedEnd)?;
        self.rest = rest;
        Ok(field)
    }

    /// Reads a text, which is a byte string in UTF-8 (rule 11). `bounds` counts bytes, not
    /// characters.
    ///
    /// # Errors
    ///
    /// Those of [`Reader::bytes`], and [`DecodeError::InvalidText`] if the bytes are not UTF-8.
    pub fn text(&mut self, bounds: RangeInclusive<u32>) -> Result<&'a str, DecodeError> {
        std::str::from_utf8(self.bytes(bounds)?).map_err(|_| DecodeError::InvalidText)
    }

    /// Reads the presence byte of an optional field and, if it is 1, the field itself by `read`
    /// (rule 9).
    ///
    /// # Errors
    ///
    /// [`DecodeError::UnexpectedEnd`] if the presence byte is missing,
    /// [`DecodeError::InvalidPresence`] if it is neither 0 nor 1, and every error of `read`.
    pub fn optional<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Option<T>, DecodeError> {
        match self.u8()? {
            0 => Ok(None),
            1 => read(self).map(Some),
            _ => Err(DecodeError::InvalidPresence),
        }
    }

    /// Ends the reading.
    ///
    /// # Errors
    ///
    /// [`DecodeError::TrailingBytes`] if a byte is left.
    pub fn finish(self) -> Result<(), DecodeError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::TrailingBytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_width_fields_are_read_in_order() {
        let mut reader = Reader::new(&[1, 2, 3, 4]);
        assert_eq!(reader.u8(), Ok(1));
        assert_eq!(reader.array(), Ok(&[2, 3]));
        assert_eq!(reader.array::<2>(), Err(DecodeError::UnexpectedEnd));
        assert_eq!(Reader::new(&[]).u8(), Err(DecodeError::UnexpectedEnd));
    }

    #[test]
    fn a_byte_string_keeps_its_bounds() {
        let read = |input| Reader::new(input).bytes(1..=3);
        assert_eq!(read(&[0, 0, 0, 1, 7]), Ok(&[7][..]));
        assert_eq!(read(&[0, 0, 0, 3, 7, 8, 9]), Ok(&[7, 8, 9][..]));
        assert_eq!(read(&[0, 0, 0, 0]), Err(DecodeError::LengthOutOfBounds));
        assert_eq!(
            read(&[0, 0, 0, 4, 7, 8, 9, 10]),
            Err(DecodeError::LengthOutOfBounds)
        );
    }

    #[test]
    fn a_length_that_does_not_match_the_bytes_is_refused() {
        let read = |input, largest| {
            let mut reader = Reader::new(input);
            let bytes = reader.bytes(0..=largest)?;
            reader.finish()?;
            Ok(bytes)
        };
        assert_eq!(read(&[0, 0, 0, 3, 7, 8, 9], 8), Ok(&[7, 8, 9][..]));
        assert_eq!(
            read(&[0, 0, 0, 2, 7, 8, 9], 8),
            Err(DecodeError::TrailingBytes)
        );
        assert_eq!(
            read(&[0, 0, 0, 4, 7, 8, 9], 8),
            Err(DecodeError::UnexpectedEnd)
        );
        assert_eq!(
            read(&[0xff, 0xff, 0xff, 0xff, 7, 8, 9], u32::MAX),
            Err(DecodeError::UnexpectedEnd)
        );
        for input in [[1, 0, 0, 1, 7], [0, 1, 0, 1, 7], [0, 0, 1, 1, 7]] {
            let bytes = Reader::new(&input).bytes(0..=u32::MAX);
            assert_eq!(bytes, Err(DecodeError::UnexpectedEnd));
        }
    }

    #[test]
    fn a_text_is_valid_utf8_and_unchanged() {
        let read = |input| Reader::new(input).text(0..=3);
        assert_eq!(read(&[0, 0, 0, 0]), Ok(""));
        assert_eq!(read(&[0, 0, 0, 2, 0xc3, 0xa9]), Ok("\u{e9}"));
        assert_eq!(read(&[0, 0, 0, 3, 0x65, 0xcc, 0x81]), Ok("e\u{301}"));
        assert_eq!(read(&[0, 0, 0, 1, 0xff]), Err(DecodeError::InvalidText));
        assert_eq!(
            read(&[0, 0, 0, 1, 0xc3, 0xa9]),
            Err(DecodeError::InvalidText)
        );
        assert_eq!(read(&[0, 0, 0, 3, 0x20, 0x41, 0x20]), Ok(" A "));
        assert_eq!(read(&[0, 0, 0, 4]), Err(DecodeError::LengthOutOfBounds));
        assert_eq!(
            Reader::new(&[0, 0, 0, 0]).text(1..=3),
            Err(DecodeError::LengthOutOfBounds)
        );
    }

    #[test]
    fn an_optional_field_has_exactly_two_presence_bytes() {
        let read = |input| Reader::new(input).optional(|reader| reader.text(0..=3));
        assert_eq!(read(&[0]), Ok(None));
        assert_eq!(read(&[1, 0, 0, 0, 0]), Ok(Some("")));
        assert_eq!(read(&[1, 0, 0, 0, 1, 0x61]), Ok(Some("a")));
        for presence in 2..=u8::MAX {
            let input = [presence, 0, 0, 0, 0];
            let field = Reader::new(&input).optional(|reader| reader.text(0..=3));
            assert_eq!(field, Err(DecodeError::InvalidPresence));
        }
        assert_eq!(read(&[]), Err(DecodeError::UnexpectedEnd));
        assert_eq!(read(&[1]), Err(DecodeError::UnexpectedEnd));
    }
}
