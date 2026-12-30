//! The byte forms of the fields that Kexat hashes, authenticates, seals and stores (ADR 0016,
//! amendment of 2026-12-13, rules 5 to 11): one [`Writer`] and one [`Reader`], both bounded. The
//! layouts built from these fields belong to the crates that own them.
//!
//! Outside its tests the crate has no allocator, so a copy of a secret in a `Vec` or a `String` does
//! not compile.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), no_std)]

mod reader;
#[cfg(test)]
mod vectors;
mod writer;

pub use reader::{DecodeError, Reader};
pub use writer::{EncodeError, Writer};

#[cfg(test)]
mod tests {
    use super::*;

    /// A sample with a field of each kind that the reader knows.
    #[derive(Debug, PartialEq)]
    struct Sample<'a> {
        kind: u8,
        id: &'a [u8; 4],
        name: &'a str,
        absent: Option<&'a str>,
        value: Option<&'a [u8]>,
    }

    const SAMPLE: Sample = Sample {
        kind: 3,
        id: &[0xa1, 0xa2, 0xa3, 0xa4],
        name: "\u{e9}t",
        absent: None,
        value: Some(&[0x00, 0xff]),
    };

    /// The bytes of `SAMPLE`, written out by hand.
    #[rustfmt::skip]
    const SAMPLE_BYTES: [u8; 20] = [
        0x03,
        0xa1, 0xa2, 0xa3, 0xa4,
        0x00, 0x00, 0x00, 0x03, 0xc3, 0xa9, 0x74,
        0x00,
        0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0xff,
    ];

    fn write_sample<'b>(sample: &Sample, buffer: &'b mut [u8]) -> Result<&'b [u8], EncodeError> {
        let mut writer = Writer::new(buffer);
        writer.u8(sample.kind)?;
        writer.array(sample.id)?;
        writer.text(sample.name, 1..=8)?;
        writer.optional(sample.absent, |writer, text| writer.text(text, 1..=8))?;
        writer.optional(sample.value, |writer, bytes| writer.bytes(bytes, 1..=8))?;
        writer.finish()
    }

    fn read_sample(bytes: &[u8]) -> Result<Sample<'_>, DecodeError> {
        let mut reader = Reader::new(bytes);
        let sample = Sample {
            kind: reader.u8()?,
            id: reader.array()?,
            name: reader.text(1..=8)?,
            absent: reader.optional(|reader| reader.text(1..=8))?,
            value: reader.optional(|reader| reader.bytes(1..=8))?,
        };
        reader.finish()?;
        Ok(sample)
    }

    #[test]
    fn a_sample_has_the_bytes_written_by_hand_and_reads_back() {
        let mut buffer = [0xee; 32];
        assert_eq!(write_sample(&SAMPLE, &mut buffer), Ok(&SAMPLE_BYTES[..]));
        assert_eq!(read_sample(&SAMPLE_BYTES), Ok(SAMPLE));
    }

    #[test]
    fn a_buffer_works_at_the_exact_size_and_at_no_shorter_one() {
        let mut buffer = SAMPLE_BYTES;
        assert!(write_sample(&SAMPLE, &mut buffer).is_ok());
        for size in 0..SAMPLE_BYTES.len() {
            assert_eq!(
                write_sample(&SAMPLE, &mut buffer[..size]),
                Err(EncodeError::BufferTooSmall)
            );
        }
    }

    #[test]
    fn input_cut_at_any_place_or_with_a_byte_added_is_refused() {
        for length in 0..SAMPLE_BYTES.len() {
            assert_eq!(
                read_sample(&SAMPLE_BYTES[..length]),
                Err(DecodeError::UnexpectedEnd)
            );
        }
        let mut longer = SAMPLE_BYTES.to_vec();
        longer.push(0);
        assert_eq!(read_sample(&longer), Err(DecodeError::TrailingBytes));
    }
}
