use std::ops::RangeInclusive;

use kexat_types::BorrowedSecret;
use kexat_wire::{DecodeError, EncodeError, Reader, Writer};

const VERSION: u8 = 1;
/// The bytes before the seed: the version, the algorithm, the digits, the period and the length.
const HEADER_LENGTH: usize = 15;
const SEED_LENGTH: RangeInclusive<u32> = 10..=64;

/// The rule that a refused seed record breaks. It holds no byte of the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedRecordError {
    /// The record version is not 1.
    UnknownVersion,
    /// The number belongs to no algorithm.
    UnknownAlgorithm,
    /// The digit count is not 6, 7 or 8.
    UnknownDigits,
    /// The period is not 30 or 60 seconds.
    UnknownPeriod,
    /// A field is cut short or has a length outside its bounds, or bytes are left after the seed.
    Field(DecodeError),
}

impl From<DecodeError> for SeedRecordError {
    fn from(error: DecodeError) -> Self {
        Self::Field(error)
    }
}

/// The hash function of an authenticator's HMAC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TotpAlgorithm {
    /// HMAC-SHA-1.
    Sha1,
    /// HMAC-SHA-256.
    Sha256,
    /// HMAC-SHA-512.
    Sha512,
}

impl TotpAlgorithm {
    /// Takes the stored number of the algorithm.
    fn from_number(number: u8) -> Result<Self, SeedRecordError> {
        match number {
            1 => Ok(Self::Sha1),
            2 => Ok(Self::Sha256),
            3 => Ok(Self::Sha512),
            _ => Err(SeedRecordError::UnknownAlgorithm),
        }
    }

    /// The stored number.
    fn number(self) -> u8 {
        match self {
            Self::Sha1 => 1,
            Self::Sha256 => 2,
            Self::Sha512 => 3,
        }
    }
}

/// The authenticator seed of a login and how its codes are made (ADR 0045, amendment of 2026-12-22 on
/// the layout of the TOTP seed record). A value that exists is one that the layout allows.
///
/// It borrows the seed, which the caller keeps in locked memory and wipes. It cannot be printed or
/// copied, as [`BorrowedSecret`].
pub struct SeedRecord<'a> {
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u64,
    seed: BorrowedSecret<'a>,
}

impl<'a> SeedRecord<'a> {
    /// The bounds of the length of a record.
    pub(crate) const ENCODED_LENGTH: RangeInclusive<u32> = 25..=79;

    /// Takes the raw bytes of the seed, the digit count and the period in seconds.
    ///
    /// # Errors
    ///
    /// [`SeedRecordError::UnknownDigits`], [`SeedRecordError::UnknownPeriod`], or
    /// [`SeedRecordError::Field`] with [`DecodeError::LengthOutOfBounds`] if the seed does not have
    /// 10 to 64 bytes.
    pub fn new(
        algorithm: TotpAlgorithm,
        digits: u8,
        period: u64,
        seed: BorrowedSecret<'a>,
    ) -> Result<Self, SeedRecordError> {
        check_digits_and_period(digits, period)?;
        if !u32::try_from(seed.expose().len()).is_ok_and(|length| SEED_LENGTH.contains(&length)) {
            return Err(DecodeError::LengthOutOfBounds.into());
        }
        Ok(Self {
            algorithm,
            digits,
            period,
            seed,
        })
    }

    /// The hash function of the HMAC.
    pub fn algorithm(&self) -> TotpAlgorithm {
        self.algorithm
    }

    /// The number of digits of a code: 6, 7 or 8.
    pub fn digits(&self) -> u8 {
        self.digits
    }

    /// How long a code lasts, in seconds: 30 or 60.
    pub fn period(&self) -> u64 {
        self.period
    }

    /// The raw bytes of the seed, which are the HMAC key.
    pub fn seed(&self) -> &BorrowedSecret<'a> {
        &self.seed
    }

    /// Takes the bytes of a record apart. The first check that fails gives the error, in the order of
    /// the ADR.
    pub(crate) fn decode(input: &'a [u8]) -> Result<Self, SeedRecordError> {
        if input.len() < HEADER_LENGTH {
            return Err(DecodeError::UnexpectedEnd.into());
        }
        let mut reader = Reader::new(input);
        if reader.u8()? != VERSION {
            return Err(SeedRecordError::UnknownVersion);
        }
        let algorithm = TotpAlgorithm::from_number(reader.u8()?)?;
        let digits = reader.u8()?;
        let period = u64::from_be_bytes(*reader.array()?);
        check_digits_and_period(digits, period)?;
        let seed = BorrowedSecret::new(reader.bytes(SEED_LENGTH)?);
        reader.finish()?;
        Ok(Self {
            algorithm,
            digits,
            period,
            seed,
        })
    }

    /// The number of bytes that [`SeedRecord::encode`] writes: 25 to 79.
    pub(crate) fn encoded_length(&self) -> usize {
        HEADER_LENGTH.saturating_add(self.seed.expose().len())
    }

    /// Writes the record as the next bytes of `writer`, so that no copy of the seed is made elsewhere.
    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), EncodeError> {
        writer.u8(VERSION)?;
        writer.u8(self.algorithm.number())?;
        writer.u8(self.digits)?;
        writer.u64(self.period)?;
        writer.bytes(self.seed.expose(), SEED_LENGTH)
    }
}

/// The check of the digit count and the period, which the decoder and the constructor share.
fn check_digits_and_period(digits: u8, period: u64) -> Result<(), SeedRecordError> {
    if !matches!(digits, 6..=8) {
        return Err(SeedRecordError::UnknownDigits);
    }
    if !matches!(period, 30 | 60) {
        return Err(SeedRecordError::UnknownPeriod);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up for the tests: no real seed.
    const SEED: &[u8; 20] = b"made-up seed, 20 byt";

    /// The bytes of a record, put together by hand.
    fn record(algorithm: u8, digits: u8, period: u64, seed: &[u8]) -> Vec<u8> {
        let length = u32::try_from(seed.len()).unwrap();
        [
            &[1, algorithm, digits][..],
            &period.to_be_bytes(),
            &length.to_be_bytes(),
            seed,
        ]
        .concat()
    }

    /// The error of a record that is refused.
    fn refusal(input: &[u8]) -> Option<SeedRecordError> {
        SeedRecord::decode(input).err()
    }

    #[test]
    fn a_record_of_each_allowed_value_reads_and_writes_the_same_bytes() {
        let algorithms = [
            (1, TotpAlgorithm::Sha1),
            (2, TotpAlgorithm::Sha256),
            (3, TotpAlgorithm::Sha512),
        ];
        for (number, algorithm) in algorithms {
            for digits in 6..=8 {
                for period in [30, 60] {
                    for seed in [&SEED[..10], SEED, &[0xff; 64]] {
                        let bytes = record(number, digits, period, seed);
                        let decoded = SeedRecord::decode(&bytes).ok().unwrap();
                        assert_eq!(decoded.algorithm(), algorithm);
                        assert_eq!(decoded.digits(), digits);
                        assert_eq!(decoded.period(), period);
                        assert!(decoded.seed().expose() == seed);

                        let made =
                            SeedRecord::new(algorithm, digits, period, BorrowedSecret::new(seed))
                                .ok()
                                .unwrap();
                        assert_eq!(made.encoded_length(), bytes.len());
                        let mut buffer = [0xee; 80];
                        let mut writer = Writer::new(&mut buffer);
                        assert_eq!(made.encode(&mut writer), Ok(()));
                        assert!(writer.finish() == Ok(&bytes[..]));
                    }
                }
            }
        }
    }

    #[test]
    fn a_value_outside_the_table_is_refused_by_the_decoder_and_the_constructor() {
        for number in 0..=u8::MAX {
            let mut bytes = record(1, 6, 30, SEED);
            bytes[0] = number;
            let expected = (number != 1).then_some(SeedRecordError::UnknownVersion);
            assert_eq!(refusal(&bytes), expected);

            let expected =
                (!(1..=3).contains(&number)).then_some(SeedRecordError::UnknownAlgorithm);
            assert_eq!(refusal(&record(number, 6, 30, SEED)), expected);

            let expected = (!(6..=8).contains(&number)).then_some(SeedRecordError::UnknownDigits);
            assert_eq!(refusal(&record(1, number, 30, SEED)), expected);
            let made = SeedRecord::new(TotpAlgorithm::Sha1, number, 30, BorrowedSecret::new(SEED));
            assert_eq!(made.err(), expected);
        }
        for period in [0, 1, 29, 31, 59, 61, 30 << 56, u64::MAX] {
            let expected = Some(SeedRecordError::UnknownPeriod);
            assert_eq!(refusal(&record(1, 6, period, SEED)), expected);
            let made = SeedRecord::new(TotpAlgorithm::Sha1, 6, period, BorrowedSecret::new(SEED));
            assert_eq!(made.err(), expected);
        }
        // Every bit of the period counts, also those above the value.
        for bit in 8..64 {
            let period = 1 << bit | 30;
            let expected = Some(SeedRecordError::UnknownPeriod);
            assert_eq!(refusal(&record(1, 6, period, SEED)), expected);
        }
        for length in [0, 9, 65] {
            let seed = vec![0xff; length];
            let expected = Some(SeedRecordError::Field(DecodeError::LengthOutOfBounds));
            assert_eq!(refusal(&record(1, 6, 30, &seed)), expected);
            let made = SeedRecord::new(TotpAlgorithm::Sha1, 6, 30, BorrowedSecret::new(&seed));
            assert_eq!(made.err(), expected);
        }
    }

    #[test]
    fn a_record_cut_at_any_place_or_with_a_byte_added_is_refused() {
        let mut bytes = record(1, 6, 30, SEED);
        for length in 0..bytes.len() {
            assert_eq!(
                refusal(&bytes[..length]),
                Some(SeedRecordError::Field(DecodeError::UnexpectedEnd))
            );
        }
        bytes.push(0);
        assert_eq!(
            refusal(&bytes),
            Some(SeedRecordError::Field(DecodeError::TrailingBytes))
        );
    }

    #[test]
    fn the_first_check_that_fails_gives_the_error() {
        // Every field is wrong at first. Each step corrects one more.
        let mut bytes = [0; HEADER_LENGTH + 11];
        assert_eq!(
            refusal(&bytes[..HEADER_LENGTH - 1]),
            Some(SeedRecordError::Field(DecodeError::UnexpectedEnd))
        );
        assert_eq!(refusal(&bytes), Some(SeedRecordError::UnknownVersion));
        bytes[0] = 1;
        assert_eq!(refusal(&bytes), Some(SeedRecordError::UnknownAlgorithm));
        bytes[1] = 1;
        assert_eq!(refusal(&bytes), Some(SeedRecordError::UnknownDigits));
        bytes[2] = 6;
        assert_eq!(refusal(&bytes), Some(SeedRecordError::UnknownPeriod));
        bytes[10] = 30;
        // The length is over the cap and also past the end.
        bytes[14] = 65;
        assert_eq!(
            refusal(&bytes),
            Some(SeedRecordError::Field(DecodeError::LengthOutOfBounds))
        );
        bytes[14] = 10;
        assert_eq!(
            refusal(&bytes),
            Some(SeedRecordError::Field(DecodeError::TrailingBytes))
        );
        assert_eq!(refusal(&bytes[..HEADER_LENGTH + 10]), None);
    }
}
