//! Compares the keys from the master password and the encryption of the master key with
//! `Vectors/0.0.1/key-file.txt`. OpenSSL made the outputs of Argon2id there, and a second
//! implementation made the rest from the text of ADR 0008 (amendment of 2027-01-01). Every password
//! is made up. No failure prints a key or a password.

use kexat_types::{KEY_LENGTH, MasterPassword, VaultId};

use super::{array, lines, unhex};
use crate::master_key::join_associated_data;
use crate::{
    KeyFileHeader, OpenError, PasswordKey, WrappingKey, derive_password_key, derive_wrapping_key,
    open_master_key, seal_master_key,
};

const VECTORS: &str = include_str!("../../../../Vectors/0.0.1/key-file.txt");

/// The parts of a key file that this crate works with.
struct Parts {
    header: [u8; 65],
    vault_id: [u8; 16],
    salt: [u8; 16],
    nonce: [u8; 24],
    sealed: [u8; 48],
}

/// Takes a whole file apart by the offsets of the record. The decoder of the product is in
/// `kexat-files`, which has its own test with the same vectors.
fn parts(file: &[u8]) -> Parts {
    assert_eq!(file.len(), 113);
    Parts {
        header: file[..65].try_into().unwrap(),
        vault_id: file[9..25].try_into().unwrap(),
        salt: file[25..41].try_into().unwrap(),
        nonce: file[41..65].try_into().unwrap(),
        sealed: file[65..].try_into().unwrap(),
    }
}

/// The output of Argon2id (P).
fn password_key(password: &str, salt: &[u8; 16]) -> [u8; KEY_LENGTH] {
    let (password, mut memory) = (unhex(password), [0; KEY_LENGTH]);
    let password = MasterPassword::new(&password).unwrap();
    *derive_password_key(&password, salt, &mut memory)
        .unwrap()
        .bytes
}

/// The key that is derived from that output (K_file).
fn wrapping_key(password_key: &[u8; KEY_LENGTH], vault_id: [u8; 16]) -> [u8; KEY_LENGTH] {
    let (key, mut memory) = (
        PasswordKey {
            bytes: password_key,
        },
        [0; KEY_LENGTH],
    );
    let vault_id = VaultId::from_bytes(vault_id).unwrap();
    *derive_wrapping_key(&key, vault_id, &mut memory)
        .unwrap()
        .bytes
}

/// Opens the master key of a file. `None` when it is refused, which has to leave the buffer as it
/// was: so no plaintext is in it.
fn open(key: &[u8; KEY_LENGTH], file: &Parts) -> Option<[u8; KEY_LENGTH]> {
    let (key, mut buffer) = (WrappingKey { bytes: key }, file.sealed);
    let error = match open_master_key(&key, &file.nonce, &KeyFileHeader(&file.header), &mut buffer)
    {
        Ok(master_key) => return Some(*master_key.expose()),
        Err(error) => error,
    };
    assert_eq!(error, OpenError::Authentication);
    assert!(buffer == file.sealed, "a refused buffer has changed");
    None
}

/// The encrypted master key with its tag, for the header and the nonce of a file.
fn seal(key: &[u8; KEY_LENGTH], file: &Parts, master_key: &[u8; KEY_LENGTH]) -> [u8; 48] {
    let (key, mut buffer) = (WrappingKey { bytes: key }, [0; 48]);
    buffer[..KEY_LENGTH].copy_from_slice(master_key);
    seal_master_key(&key, &file.nonce, &KeyFileHeader(&file.header), &mut buffer).unwrap();
    buffer
}

/// Every line with a password is run from the password on. The other lines are counted only: the
/// RFC 9106 example has inputs that Kexat does not use and belongs to the known-answer test, and the
/// files that are refused before Argon2id belong to `kexat-files`.
#[test]
fn every_key_file_is_that_of_the_vectors() {
    let (mut alone, mut files, mut refused, mut others) = (0, 0, 0, 0);
    for line in lines(VECTORS) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            result,
            bytes,
            password,
            salt,
            _,
            _,
            _,
            _,
            _,
            _,
            vault_id,
            nonce,
            master_key,
            p,
            k_file,
            associated_data,
            case,
        ] = cells[..]
        else {
            panic!("a line has other columns");
        };
        if case == "Argon2id: RFC 9106 section 5.3" || password == "?" {
            others += 1;
            continue;
        }
        if bytes == "-" {
            assert_eq!(cells[4..10], ["19", "65536", "3", "4", "", ""], "{case}");
            assert!(password_key(password, &array(salt)) == array(p), "{case}");
            alone += 1;
            continue;
        }
        let file = parts(&unhex(bytes));
        let made = password_key(password, &file.salt);
        assert!(made == array(p), "{case}: P");
        let key = wrapping_key(&made, file.vault_id);
        match result {
            "ok" => {
                assert_eq!(file.salt, array(salt), "{case}");
                assert_eq!(file.vault_id, array(vault_id), "{case}");
                assert_eq!(file.nonce, array(nonce), "{case}");
                assert!(key == array(k_file), "{case}: K_file");
                let data = join_associated_data(&KeyFileHeader(&file.header));
                assert_eq!(data, unhex(associated_data), "{case}");
                let master_key = array(master_key);
                assert!(seal(&key, &file, &master_key) == file.sealed, "{case}");
                assert!(open(&key, &file) == Some(master_key), "{case}");
                files += 1;
            }
            "key_not_opened" => {
                assert!(open(&key, &file).is_none(), "{case}");
                refused += 1;
            }
            _ => panic!("the file names a result that this test does not know: {result}"),
        }
    }
    // A case that is lost changes one of the numbers.
    assert_eq!((alone, files, refused, others), (1, 2, 15, 20));
}

/// One changed bit in any byte of the key, the nonce, the header or the encrypted master key is
/// refused, and nothing decrypted is left behind. The values are made up.
#[test]
fn every_change_of_a_key_file_is_refused() {
    let (key, master_key) = ([7; KEY_LENGTH], [8; KEY_LENGTH]);
    let file = || {
        let mut file = Parts {
            header: [1; 65],
            vault_id: [2; 16],
            salt: [3; 16],
            nonce: [4; 24],
            sealed: [0; 48],
        };
        file.sealed = seal(&key, &file, &master_key);
        file
    };
    assert!(open(&key, &file()) == Some(master_key));
    for bit in 0..8 {
        for index in 0..KEY_LENGTH {
            let mut other = key;
            other[index] ^= 1 << bit;
            assert!(open(&other, &file()).is_none(), "byte {index} of the key");
        }
        for index in 0..24 {
            let mut other = file();
            other.nonce[index] ^= 1 << bit;
            assert!(open(&key, &other).is_none(), "byte {index} of the nonce");
        }
        for index in 0..65 {
            let mut other = file();
            other.header[index] ^= 1 << bit;
            assert!(open(&key, &other).is_none(), "byte {index} of the header");
        }
        for index in 0..48 {
            let mut other = file();
            other.sealed[index] ^= 1 << bit;
            assert!(open(&key, &other).is_none(), "byte {index} of the rest");
        }
    }
}
