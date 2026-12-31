use core::ops::RangeInclusive;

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
///
/// It keeps its first error: every later call and [`Reader::finish`] return that error, so a field
/// that was refused cannot go unnoticed.
pub struct Reader<'a> {
    /// The bytes not read yet, or the first error.
    rest: Result<&'a [u8], DecodeError>,
}

impl<'a> Reader<'a> {
    /// Starts at the first byte of `input`.
    pub fn new(input: &'a [u8]) -> Self {
        Self { rest: Ok(input) }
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
        self.take(|rest| rest.split_first_chunk())
    }

    /// Reads a byte string and its length (rule 7). `bounds` holds the smallest and the largest
    /// length that the layout allows, and is checked before any byte of the string is taken.
    ///
    /// # Errors
    ///
    /// [`DecodeError::LengthOutOfBounds`] if the length is outside `bounds`,
    /// [`DecodeError::UnexpectedEnd`] if the input ends inside the length or has fewer bytes left
    /// than the length says.
    pub fn bytes(&mut self, bounds: RangeInclusive<u32>) -> Result<&'a [u8], DecodeError> {
        let length = u32::from_be_bytes(*self.array()?);
        let width = usize::try_from(length).ok();
        let Some(width) = width.filter(|_| bounds.contains(&length)) else {
            return self.refuse(DecodeError::LengthOutOfBounds);
        };
        self.take(|rest| rest.split_at_checked(width))
    }

    /// Reads a text, which is a byte string in UTF-8 (rule 11). `bounds` counts bytes, not
    /// characters.
    ///
    /// # Errors
    ///
    /// Those of [`Reader::bytes`], and [`DecodeError::InvalidText`] if the bytes are not UTF-8.
    pub fn text(&mut self, bounds: RangeInclusive<u32>) -> Result<&'a str, DecodeError> {
        core::str::from_utf8(self.bytes(bounds)?).or_else(|_| self.refuse(DecodeError::InvalidText))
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
            1 => {
                let value = read(self).or_else(|error| self.refuse(error))?;
                // `read` may have dropped an error.
                self.rest.map(|_| Some(value))
            }
            _ => self.refuse(DecodeError::InvalidPresence),
        }
    }

    /// Ends the reading.
    ///
    /// # Errors
    ///
    /// The first error of the reader, or [`DecodeError::TrailingBytes`] if a byte is left.
    pub fn finish(self) -> Result<(), DecodeError> {
        if self.rest?.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::TrailingBytes)
        }
    }

    /// Takes the next field off the bytes that are left. `split` gives `None` if they are too few.
    fn take<T>(
        &mut self,
        split: impl FnOnce(&'a [u8]) -> Option<(T, &'a [u8])>,
    ) -> Result<T, DecodeError> {
        let Some((field, rest)) = split(self.rest?) else {
            return self.refuse(DecodeError::UnexpectedEnd);
        };
        self.rest = Ok(rest);
        Ok(field)
    }

    /// Keeps `error`, unless there is an earlier one, and returns the one kept.
    fn refuse<T>(&mut self, error: DecodeError) -> Result<T, DecodeError> {
        let first = self.rest.err().unwrap_or(error);
        self.rest = Err(first);
        Err(first)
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
    fn a_dropped_error_comes_back_from_every_later_call() {
        type Read = fn(&mut Reader) -> Option<DecodeError>;
        let refused: [(&[u8], Read, DecodeError); 7] = [
            (&[], |r| r.u8().err(), DecodeError::UnexpectedEnd),
            (&[1], |r| r.array::<2>().err(), DecodeError::UnexpectedEnd),
            (
                &[0, 0, 0, 4, 1, 1, 1, 1],
                |r| r.bytes(0..=3).err(),
                DecodeError::LengthOutOfBounds,
            ),
            (
                &[0, 0, 0, 3, 1, 1],
                |r| r.bytes(0..=3).err(),
                DecodeError::UnexpectedEnd,
            ),
            (
                &[0, 0, 0, 1, 0xff],
                |r| r.text(0..=3).err(),
                DecodeError::InvalidText,
            ),
            (
                &[2, 1],
                |r| r.optional(Reader::u8).err(),
                DecodeError::InvalidPresence,
            ),
            (
                &[1, 1],
                |r| r.optional(|_| Err::<(), _>(DecodeError::InvalidText)).err(),
                DecodeError::InvalidText,
            ),
        ];
        for (input, read, error) in refused {
            let mut reader = Reader::new(input);
            assert_eq!(read(&mut reader), Some(error));
            assert_eq!(reader.u8(), Err(error));
            assert_eq!(reader.array::<0>(), Err(error));
            for (_, later, _) in refused {
                assert_eq!(later(&mut reader), Some(error));
            }
            assert_eq!(reader.finish(), Err(error));
        }
    }

    #[test]
    fn the_first_error_wins_inside_an_optional_field() {
        type Read = fn(&mut Reader) -> Result<u8, DecodeError>;
        let fields: [Read; 2] = [
            |r| Ok(r.u8().unwrap_or(7)),
            |r| r.u8().or(Err(DecodeError::InvalidText)),
        ];
        for field in fields {
            let mut reader = Reader::new(&[1]);
            let first = DecodeError::UnexpectedEnd;
            assert_eq!(reader.optional(field), Err(first));
            assert_eq!(reader.array::<0>(), Err(first));
            assert_eq!(reader.finish(), Err(first));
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
