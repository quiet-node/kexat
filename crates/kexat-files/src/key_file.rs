use kexat_types::VaultId;
use kexat_wire::{EncodeError, Reader, Writer};

/// The length of every key file. Whoever reads the file asks for one byte more, so that a longer
/// file is noticed without reading it all.
pub const KEY_FILE_LENGTH: usize = KEY_FILE_HEADER_LENGTH + SEALED_MASTER_KEY_LENGTH;
/// The length of the header: everything in front of the encrypted master key.
pub const KEY_FILE_HEADER_LENGTH: usize = 65;
/// The length of the encrypted master key with its tag.
pub const SEALED_MASTER_KEY_LENGTH: usize = 48;

const MAGIC: &[u8; 8] = b"KEXATKEY";
const VERSION: u8 = 2;

/// The check that a key file failed. It holds no byte of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFileError {
    /// The file is too short for the magic and the version.
    TooShort,
    /// The file does not begin with the magic.
    WrongMagic,
    /// The format version is not 2.
    UnknownVersion,
    /// The file does not have [`KEY_FILE_LENGTH`] bytes.
    WrongLength,
    /// The vault id is all zero bytes.
    ZeroVaultId,
}

/// The content of the key file `vault.key` in format version 2 (ADR 0008, amendment of 2027-01-01).
/// The master key in it is encrypted, so nothing here is secret. No tag is checked yet.
pub struct KeyFile<'a> {
    /// The first bytes of the file as they are. The encryption of the master key binds them.
    pub header: &'a [u8; KEY_FILE_HEADER_LENGTH],
    /// The vault that the key belongs to.
    pub vault_id: VaultId,
    /// The salt for the master password.
    pub salt: &'a [u8; 16],
    /// The nonce of the encryption.
    pub nonce: &'a [u8; 24],
    /// The encrypted master key and its tag.
    pub sealed_master_key: &'a [u8; SEALED_MASTER_KEY_LENGTH],
}

impl<'a> KeyFile<'a> {
    /// Takes the bytes of a key file apart.
    ///
    /// # Errors
    ///
    /// The first check that fails, in the order of [`KeyFileError`], which is the order of the ADR.
    pub fn decode(input: &'a [u8]) -> Result<Self, KeyFileError> {
        let mut reader = Reader::new(input);
        let magic = reader.array().map_err(|_| KeyFileError::TooShort)?;
        let version = reader.u8().map_err(|_| KeyFileError::TooShort)?;
        if magic != MAGIC {
            return Err(KeyFileError::WrongMagic);
        }
        if version != VERSION {
            return Err(KeyFileError::UnknownVersion);
        }
        let header = input.first_chunk().ok_or(KeyFileError::WrongLength)?;
        let vault_id = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        let salt = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        let nonce = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        let sealed_master_key = reader.array().map_err(|_| KeyFileError::WrongLength)?;
        reader.finish().map_err(|_| KeyFileError::WrongLength)?;
        Ok(Self {
            header,
            vault_id: VaultId::from_bytes(*vault_id).map_err(|_| KeyFileError::ZeroVaultId)?,
            salt,
            nonce,
            sealed_master_key,
        })
    }
}

/// Makes the header of a key file. The file is the header and then the encrypted master key.
///
/// # Errors
///
/// None in practice: the fields fill the header exactly.
pub fn encode_header(
    vault_id: VaultId,
    salt: &[u8; 16],
    nonce: &[u8; 24],
) -> Result<[u8; KEY_FILE_HEADER_LENGTH], EncodeError> {
    let mut header = [0; KEY_FILE_HEADER_LENGTH];
    let mut writer = Writer::new(&mut header);
    writer.array(MAGIC)?;
    writer.u8(VERSION)?;
    writer.array(vault_id.as_bytes())?;
    writer.array(salt)?;
    writer.array(nonce)?;
    writer.finish()?;
    Ok(header)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key file with made-up values. Nothing is encrypted in it.
    fn key_file() -> Vec<u8> {
        [
            &b"KEXATKEY\x02"[..],
            b"made-up vault id",
            b"made-up salt, 16",
            b"made-up nonce of 24 byte",
            b"made-up master key, sealed, with a tag at an end",
        ]
        .concat()
    }

    fn refusal(input: &[u8]) -> Option<KeyFileError> {
        KeyFile::decode(input).err()
    }

    #[test]
    fn the_values_come_back() {
        let bytes = key_file();
        let file = KeyFile::decode(&bytes).unwrap();
        assert_eq!(file.header[..], bytes[..KEY_FILE_HEADER_LENGTH]);
        assert_eq!(file.vault_id.as_bytes(), b"made-up vault id");
        assert_eq!(file.salt, b"made-up salt, 16");
        assert_eq!(file.nonce, b"made-up nonce of 24 byte");
        assert_eq!(
            file.sealed_master_key,
            b"made-up master key, sealed, with a tag at an end"
        );
        let header = encode_header(file.vault_id, file.salt, file.nonce).unwrap();
        assert_eq!([&header[..], file.sealed_master_key].concat(), bytes);
    }

    #[test]
    fn the_first_check_that_fails_gives_the_error() {
        // Every field is wrong at first, in a file that is too short or too long. Each step corrects
        // one more, and the last one breaks the version again.
        assert_eq!(refusal(b"kexatkey"), Some(KeyFileError::TooShort));
        for length in [KEY_FILE_LENGTH - 1, KEY_FILE_LENGTH + 1] {
            let mut bytes = b"kexatkey\x01".to_vec();
            bytes.resize(length, 0);
            assert_eq!(refusal(&bytes), Some(KeyFileError::WrongMagic));
            bytes[..8].copy_from_slice(MAGIC);
            assert_eq!(refusal(&bytes), Some(KeyFileError::UnknownVersion));
            bytes[8] = VERSION;
            assert_eq!(refusal(&bytes), Some(KeyFileError::WrongLength));
            bytes.resize(KEY_FILE_LENGTH, 0);
            assert_eq!(refusal(&bytes), Some(KeyFileError::ZeroVaultId));
            bytes[8] = 1;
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

    #[test]
    fn a_whole_file_of_version_1_is_refused() {
        let bytes = b"KEXATKEY\x01made-up vault idmade-up master key for the tests";
        assert_eq!(bytes.len(), 57);
        assert_eq!(refusal(bytes), Some(KeyFileError::UnknownVersion));
    }
}
