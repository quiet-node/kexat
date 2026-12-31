use kexat_types::{BorrowedSecret, MasterKey, VaultId};
use kexat_wire::{EncodeError, Reader, Writer};

/// The length of every key file. Whoever reads the file asks for one byte more, so that a longer
/// file is noticed without reading it all.
pub const KEY_FILE_LENGTH: usize = 57;

const MAGIC: &[u8; 8] = b"KEXATKEY";
const VERSION: u8 = 1;

/// The check that a key file failed. It holds no byte of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFileError {
    /// The file is too short for the magic and the version.
    TooShort,
    /// The file does not begin with the magic.
    WrongMagic,
    /// The format version is not 1.
    UnknownVersion,
    /// The file does not have [`KEY_FILE_LENGTH`] bytes.
    WrongLength,
    /// The vault id is all zero bytes.
    ZeroVaultId,
}

/// The content of the key file `vault.key` in release 0.1 (ADR 0008, amendment of 2026-12-22).
pub struct KeyFile<'a> {
    /// The vault that the key belongs to.
    pub vault_id: VaultId,
    /// The master key of the vault.
    pub master_key: MasterKey<'a>,
}

impl<'a> KeyFile<'a> {
    /// Takes the bytes of a key file apart.
    ///
    /// # Errors
    ///
    /// The first check that fails, in the order of [`KeyFileError`], which is the order of the ADR.
    pub fn decode(input: &BorrowedSecret<'a>) -> Result<Self, KeyFileError> {
        let mut reader = Reader::new(input.expose());
        let magic = reader.array().map_err(|_| KeyFileError::TooShort)?;
        let version = reader.u8().map_err(|_| KeyFileError::TooShort)?;
        if magic != MAGIC {
            return Err(KeyFileError::WrongMagic);
        }
        if version != VERSION {
            return Err(KeyFileError::UnknownVersion);
        }
        let vault_id = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        let master_key = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        reader.finish().map_err(|_| KeyFileError::WrongLength)?;
        Ok(Self {
            vault_id: VaultId::from_bytes(*vault_id).map_err(|_| KeyFileError::ZeroVaultId)?,
            master_key: MasterKey::new(master_key),
        })
    }

    /// Writes the key file into `buffer`. The bytes hold the master key, so the caller locks and
    /// wipes the buffer.
    ///
    /// # Errors
    ///
    /// None in practice: the fields fill the buffer exactly.
    pub fn encode(&self, buffer: &mut [u8; KEY_FILE_LENGTH]) -> Result<(), EncodeError> {
        let mut writer = Writer::new(buffer);
        writer.array(MAGIC)?;
        writer.u8(VERSION)?;
        writer.array(self.vault_id.as_bytes())?;
        writer.array(self.master_key.expose())?;
        writer.finish()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key file with a made-up key.
    fn key_file() -> Vec<u8> {
        [
            &b"KEXATKEY\x01"[..],
            b"made-up vault id",
            b"made-up master key for the tests",
        ]
        .concat()
    }

    fn refusal(input: &[u8]) -> Option<KeyFileError> {
        KeyFile::decode(&BorrowedSecret::new(input)).err()
    }

    #[test]
    fn the_values_come_back() {
        let bytes = key_file();
        let file = KeyFile::decode(&BorrowedSecret::new(&bytes)).ok().unwrap();
        assert_eq!(file.vault_id.as_bytes(), b"made-up vault id");
        assert!(file.master_key.expose() == b"made-up master key for the tests");
        let mut written = [0; KEY_FILE_LENGTH];
        file.encode(&mut written).unwrap();
        assert!(written[..] == bytes);
    }

    #[test]
    fn the_first_check_that_fails_gives_the_error() {
        // Every field is wrong at first, in a file that is too short or too long. Each step corrects
        // one more, and the last one breaks the version again.
        assert_eq!(refusal(b"kexatkey"), Some(KeyFileError::TooShort));
        for length in [KEY_FILE_LENGTH - 1, KEY_FILE_LENGTH + 1] {
            let mut bytes = b"kexatkey\x02".to_vec();
            bytes.resize(length, 0);
            assert_eq!(refusal(&bytes), Some(KeyFileError::WrongMagic));
            bytes[..8].copy_from_slice(MAGIC);
            assert_eq!(refusal(&bytes), Some(KeyFileError::UnknownVersion));
            bytes[8] = VERSION;
            assert_eq!(refusal(&bytes), Some(KeyFileError::WrongLength));
            bytes.resize(KEY_FILE_LENGTH, 0);
            assert_eq!(refusal(&bytes), Some(KeyFileError::ZeroVaultId));
            bytes[8] = 2;
            assert_eq!(refusal(&bytes), Some(KeyFileError::UnknownVersion));
        }
    }

    #[test]
    fn every_other_length_is_refused() {
        let mut bytes = key_file();
        assert_eq!(refusal(&bytes), None);
        for length in 0..KEY_FILE_LENGTH {
            let error = match length {
                0..9 => KeyFileError::TooShort,
                _ => KeyFileError::WrongLength,
            };
            assert_eq!(refusal(&bytes[..length]), Some(error), "{length} bytes");
        }
        // The last lengths have the right one as their lowest byte.
        for length in [
            KEY_FILE_LENGTH + 1,
            256 + KEY_FILE_LENGTH,
            65_536 + KEY_FILE_LENGTH,
        ] {
            bytes.resize(length, 0);
            assert_eq!(
                refusal(&bytes),
                Some(KeyFileError::WrongLength),
                "{length} bytes"
            );
        }
    }

    #[test]
    fn every_other_magic_and_version_is_refused() {
        for bit in 0..64 {
            let mut bytes = key_file();
            bytes[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(refusal(&bytes), Some(KeyFileError::WrongMagic));
        }
        for version in (0..=u8::MAX).filter(|version| *version != VERSION) {
            let mut bytes = key_file();
            bytes[8] = version;
            assert_eq!(refusal(&bytes), Some(KeyFileError::UnknownVersion));
        }
    }
}
