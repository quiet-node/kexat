use std::ops::RangeInclusive;

/// The rule that a refused write breaks. It holds nothing of the field, which can be a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// The buffer has no room for the field.
    BufferTooSmall,
    /// The length is outside the bounds of the field.
    LengthOutOfBounds,
    /// The list has more elements than its layout allows.
    TooManyElements,
}

/// Writes fields one after another into a buffer of the caller.
///
/// It never allocates, so a secret goes straight into the caller's locked memory and leaves no copy
/// in a buffer that grew. After an error the content of the buffer has no meaning, and
/// [`Writer::finish`] does not report the error again.
pub struct Writer<'a> {
    buffer: &'a mut [u8],
    length: usize,
}

impl<'a> Writer<'a> {
    /// Starts at the first byte of `buffer`.
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self { buffer, length: 0 }
    }

    /// Writes one byte.
    ///
    /// # Errors
    ///
    /// [`EncodeError::BufferTooSmall`] if the buffer is full.
    pub fn u8(&mut self, value: u8) -> Result<(), EncodeError> {
        self.put(&[value])
    }

    /// Writes a number as 8 bytes, the most significant first (rules 5 and 6).
    ///
    /// # Errors
    ///
    /// [`EncodeError::BufferTooSmall`] if fewer than 8 bytes are left.
    pub fn u64(&mut self, value: u64) -> Result<(), EncodeError> {
        self.put(&value.to_be_bytes())
    }

    /// Writes a field of `N` bytes, such as an identifier or a hash, with no prefix (rule 8).
    ///
    /// The width is part of the type, so a field of variable length cannot go in without its length.
    ///
    /// # Errors
    ///
    /// [`EncodeError::BufferTooSmall`] if fewer than `N` bytes are left.
    pub fn array<const N: usize>(&mut self, field: &[u8; N]) -> Result<(), EncodeError> {
        self.put(field)
    }

    /// Writes a byte string after its length (rule 7). `bounds` holds the smallest and the largest
    /// length that the layout allows.
    ///
    /// # Errors
    ///
    /// [`EncodeError::LengthOutOfBounds`] if the length is outside `bounds`,
    /// [`EncodeError::BufferTooSmall`] if the field does not fit.
    pub fn bytes(&mut self, value: &[u8], bounds: RangeInclusive<u32>) -> Result<(), EncodeError> {
        let length = u32::try_from(value.len()).map_err(|_| EncodeError::LengthOutOfBounds)?;
        if !bounds.contains(&length) {
            return Err(EncodeError::LengthOutOfBounds);
        }
        self.put(&length.to_be_bytes())?;
        self.put(value)
    }

    /// Writes the UTF-8 bytes of a text, unchanged, as a byte string (rule 11). `bounds` counts
    /// bytes, not characters.
    ///
    /// # Errors
    ///
    /// Those of [`Writer::bytes`].
    pub fn text(&mut self, value: &str, bounds: RangeInclusive<u32>) -> Result<(), EncodeError> {
        self.bytes(value.as_bytes(), bounds)
    }

    /// Writes the presence byte of an optional field and, if there is a value, the field itself by
    /// `write` (rule 9).
    ///
    /// # Errors
    ///
    /// [`EncodeError::BufferTooSmall`] if the presence byte does not fit, and every error of `write`.
    pub fn optional<T>(
        &mut self,
        value: Option<T>,
        write: impl FnOnce(&mut Self, T) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        match value {
            None => self.u8(0),
            Some(value) => {
                self.u8(1)?;
                write(self, value)
            }
        }
    }

    /// Writes the number of elements of a list, which the caller writes next (rule 10).
    ///
    /// # Errors
    ///
    /// [`EncodeError::TooManyElements`] if `elements` is over `largest`,
    /// [`EncodeError::BufferTooSmall`] if the number does not fit.
    pub fn count(&mut self, elements: usize, largest: u32) -> Result<(), EncodeError> {
        let count = u32::try_from(elements).map_err(|_| EncodeError::TooManyElements)?;
        if count > largest {
            return Err(EncodeError::TooManyElements);
        }
        self.put(&count.to_be_bytes())
    }

    /// Ends the writing and returns the bytes written.
    ///
    /// # Errors
    ///
    /// [`EncodeError::BufferTooSmall`] if more bytes were written than the buffer holds, which
    /// no write allows.
    pub fn finish(self) -> Result<&'a [u8], EncodeError> {
        self.buffer
            .get(..self.length)
            .ok_or(EncodeError::BufferTooSmall)
    }

    /// Copies `bytes` to the next free place of the buffer.
    fn put(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
        let end = self
            .length
            .checked_add(bytes.len())
            .ok_or(EncodeError::BufferTooSmall)?;
        self.buffer
            .get_mut(self.length..end)
            .ok_or(EncodeError::BufferTooSmall)?
            .copy_from_slice(bytes);
        self.length = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `write` on a fresh writer and returns the bytes it wrote.
    fn written(
        write: impl FnOnce(&mut Writer) -> Result<(), EncodeError>,
    ) -> Result<Vec<u8>, EncodeError> {
        let mut buffer = [0xee; 64];
        let mut writer = Writer::new(&mut buffer);
        write(&mut writer)?;
        writer.finish().map(<[u8]>::to_vec)
    }

    #[test]
    fn an_integer_is_big_endian_and_has_its_full_width() {
        for value in [0, 1, u8::MAX] {
            assert_eq!(written(|w| w.u8(value)), Ok(vec![value]));
        }
        assert_eq!(written(|w| w.u64(0)), Ok(vec![0; 8]));
        assert_eq!(written(|w| w.u64(1)), Ok(vec![0, 0, 0, 0, 0, 0, 0, 1]));
        assert_eq!(written(|w| w.u64(u64::MAX)), Ok(vec![0xff; 8]));
        assert_eq!(
            written(|w| w.u64(0x0102_0304_0506_0708)),
            Ok(vec![1, 2, 3, 4, 5, 6, 7, 8])
        );
    }

    #[test]
    fn a_field_of_fixed_width_has_no_prefix() {
        assert_eq!(written(|w| w.array(&[7; 16])), Ok(vec![7; 16]));
        assert_eq!(written(|w| w.array(&[7; 32])), Ok(vec![7; 32]));
    }

    #[test]
    fn a_byte_string_has_its_length_first_and_keeps_its_bounds() {
        assert_eq!(written(|w| w.bytes(&[], 0..=3)), Ok(vec![0, 0, 0, 0]));
        assert_eq!(written(|w| w.bytes(&[7], 1..=3)), Ok(vec![0, 0, 0, 1, 7]));
        assert_eq!(
            written(|w| w.bytes(&[7, 8, 9], 1..=3)),
            Ok(vec![0, 0, 0, 3, 7, 8, 9])
        );
        assert_eq!(
            written(|w| w.bytes(&[], 1..=3)),
            Err(EncodeError::LengthOutOfBounds)
        );
        assert_eq!(
            written(|w| w.bytes(&[7; 4], 1..=3)),
            Err(EncodeError::LengthOutOfBounds)
        );
    }

    #[test]
    fn a_length_and_a_count_keep_their_high_bytes() {
        let prefix = |length: usize| {
            let mut buffer = vec![0xee; length + 4];
            let mut writer = Writer::new(&mut buffer);
            writer.bytes(&vec![7; length], 0..=u32::MAX)?;
            writer.finish().map(|bytes| bytes[..4].to_vec())
        };
        assert_eq!(prefix(0x0102), Ok(vec![0, 0, 1, 2]));
        assert_eq!(prefix(0x0001_0000), Ok(vec![0, 1, 0, 0]));
        assert_eq!(
            written(|w| w.count(0x0102_0304, u32::MAX)),
            Ok(vec![1, 2, 3, 4])
        );
    }

    #[test]
    fn a_text_is_counted_in_bytes_and_never_normalized() {
        assert_eq!(
            written(|w| w.text("\u{e9}", 2..=2)),
            Ok(vec![0, 0, 0, 2, 0xc3, 0xa9])
        );
        assert_eq!(
            written(|w| w.text("e\u{301}", 3..=3)),
            Ok(vec![0, 0, 0, 3, 0x65, 0xcc, 0x81])
        );
        assert_eq!(
            written(|w| w.text(" A\0 ", 4..=4)),
            Ok(vec![0, 0, 0, 4, 0x20, 0x41, 0x00, 0x20])
        );
        assert_eq!(
            written(|w| w.text("\u{e9}", 1..=1)),
            Err(EncodeError::LengthOutOfBounds)
        );
        assert_eq!(
            written(|w| w.text("", 1..=3)),
            Err(EncodeError::LengthOutOfBounds)
        );
    }

    #[test]
    fn absent_empty_and_present_never_share_bytes() {
        let optional = |value| written(|w| w.optional(value, |w, text| w.text(text, 0..=3)));
        assert_eq!(optional(None), Ok(vec![0]));
        assert_eq!(optional(Some("")), Ok(vec![1, 0, 0, 0, 0]));
        assert_eq!(optional(Some("a")), Ok(vec![1, 0, 0, 0, 1, 0x61]));
    }

    #[test]
    fn a_count_has_four_bytes_and_a_largest_value() {
        assert_eq!(written(|w| w.count(0, 64)), Ok(vec![0, 0, 0, 0]));
        assert_eq!(written(|w| w.count(64, 64)), Ok(vec![0, 0, 0, 64]));
        assert_eq!(
            written(|w| w.count(65, 64)),
            Err(EncodeError::TooManyElements)
        );
        assert_eq!(
            written(|w| w.count(usize::MAX, u32::MAX)),
            Err(EncodeError::TooManyElements)
        );
    }

    #[test]
    fn neighbouring_fields_never_run_into_each_other() {
        let texts = |a, b| {
            written(|w| {
                w.text(a, 0..=3)?;
                w.text(b, 0..=3)
            })
        };
        assert_ne!(texts("ab", "c"), texts("a", "bc"));

        let numbers = |a, b| {
            written(|w| {
                w.u64(a)?;
                w.u64(b)
            })
        };
        assert_ne!(numbers(1, 23), numbers(12, 3));
    }
}
