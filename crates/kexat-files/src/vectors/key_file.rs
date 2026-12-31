//! Checks the key file against `Vectors/0.1/key-file.txt`, which a second implementation made from
//! the text of ADR 0008.

use kexat_types::{BorrowedSecret, KEY_LENGTH, VaultId};

use super::unhex;
use crate::{KEY_FILE_LENGTH, KeyFile, KeyFileError};

const VECTORS: &str = include_str!("../../../../Vectors/0.1/key-file.txt");

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    Accepted,
    Refused,
    /// Values that no key file can hold. There are no bytes to read.
    Unwritable,
}

/// Checks one line. Every cell before the name of the case is read.
fn check(line: &str) -> Kind {
    let columns: Vec<&str> = line.split('\t').collect();
    let [result, bytes, vault_id, master_key, case] = columns[..] else {
        panic!("not five columns");
    };
    if bytes == "-" {
        // The types of the two values refuse them, so the encoder never sees them.
        let (vault_id, master_key) = (unhex(vault_id), unhex(master_key));
        match <[u8; 16]>::try_from(&vault_id[..]) {
            Ok(id) if result == "zero_identifier" => {
                assert_eq!(master_key.len(), KEY_LENGTH, "{case}");
                assert!(VaultId::from_bytes(id).is_err(), "{case}");
            }
            _ => {
                let (id, key) = (vault_id.len(), master_key.len());
                assert_eq!(result, "part_size", "{case}");
                assert_ne!((id, key), (16, KEY_LENGTH), "{case}");
                let sizes = format!("a vault id of {id} bytes and an MK of {key} (encoder only)");
                assert_eq!(case, sizes);
            }
        }
        return Kind::Unwritable;
    }
    let bytes = unhex(bytes);
    let input = BorrowedSecret::new(&bytes);
    let error = match result {
        "ok" => {
            let file = KeyFile::decode(&input).ok().unwrap();
            assert_eq!(file.vault_id.as_bytes()[..], unhex(vault_id), "{case}");
            assert!(file.master_key.expose()[..] == unhex(master_key), "{case}");
            let mut written = [0; KEY_FILE_LENGTH];
            file.encode(&mut written).unwrap();
            assert!(written[..] == bytes, "{case}");
            return Kind::Accepted;
        }
        "too_short" => KeyFileError::TooShort,
        "magic" => KeyFileError::WrongMagic,
        "version" => KeyFileError::UnknownVersion,
        "length" => KeyFileError::WrongLength,
        "zero_identifier" => KeyFileError::ZeroVaultId,
        _ => panic!("a result that this test does not know: {case}"),
    };
    assert_eq!((vault_id, master_key), ("?", "?"), "{case}");
    assert_eq!(KeyFile::decode(&input).err(), Some(error), "{case}");
    Kind::Refused
}

#[test]
fn the_vectors_of_the_key_file_hold() {
    let mut lines = VECTORS.lines();
    assert_eq!(lines.next(), Some("# result\tbytes\tvault_id\tmk\tcase"));
    let kinds: Vec<Kind> = lines.map(check).collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    // A case that is lost changes one of the numbers.
    assert_eq!(count(Kind::Accepted), 1);
    assert_eq!(count(Kind::Refused), 14);
    assert_eq!(count(Kind::Unwritable), 7);
}

#[test]
fn a_damaged_cell_fails_in_every_line() {
    for line in VECTORS.lines().skip(1) {
        for cell in 0..4 {
            let mut columns: Vec<String> = line.split('\t').map(str::to_owned).collect();
            columns[cell].push('x');
            let damaged = columns.join("\t");
            assert!(
                std::panic::catch_unwind(|| check(&damaged)).is_err(),
                "cell {cell}"
            );
        }
    }
}
