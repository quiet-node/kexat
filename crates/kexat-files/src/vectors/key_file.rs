//! Checks the key file against `Vectors/0.0.1/key-file.txt`, which a second implementation made from
//! the text of ADR 0008.

use super::unhex;
use crate::{KEY_FILE_HEADER_LENGTH, KeyFile, KeyFileError, encode_header};

const VECTORS: &str = include_str!("../../../../Vectors/0.0.1/key-file.txt");

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    /// Argon2id alone. There are no bytes to read, and `kexat-crypto` checks the values.
    Argon2id,
    Accepted,
    Refused,
    /// A file whose layout is right and whose tag is wrong. `kexat-crypto` checks the refusal.
    NotOpened,
}

/// Checks one line.
fn check(line: &str) -> Kind {
    let columns: Vec<&str> = line.split('\t').collect();
    let [
        result,
        bytes,
        _,
        salt,
        _,
        _,
        _,
        _,
        _,
        _,
        vault_id,
        nonce,
        _,
        _,
        _,
        associated_data,
        case,
    ] = columns[..]
    else {
        panic!("not 17 columns");
    };
    if (result, bytes) == ("ok", "-") {
        return Kind::Argon2id;
    }
    let bytes = unhex(bytes);
    let error = match result {
        "ok" | "key_not_opened" => {
            let file = KeyFile::decode(&bytes).unwrap();
            let (header, sealed) = bytes.split_at(KEY_FILE_HEADER_LENGTH);
            let written = encode_header(file.vault_id, file.salt, file.nonce).unwrap();
            assert_eq!(file.header[..], *header, "{case}");
            assert_eq!(file.sealed_master_key[..], *sealed, "{case}");
            assert_eq!(written[..], *header, "{case}");
            if result == "key_not_opened" {
                return Kind::NotOpened;
            }
            assert_eq!(file.vault_id.as_bytes()[..], unhex(vault_id), "{case}");
            assert_eq!(file.salt[..], unhex(salt), "{case}");
            assert_eq!(file.nonce[..], unhex(nonce), "{case}");
            // A label of 12 bytes stands in front of the header.
            assert_eq!(unhex(associated_data)[12..], file.header[..], "{case}");
            return Kind::Accepted;
        }
        "too_short" => KeyFileError::TooShort,
        "magic" => KeyFileError::WrongMagic,
        "version" => KeyFileError::UnknownVersion,
        "length" => KeyFileError::WrongLength,
        "zero_identifier" => KeyFileError::ZeroVaultId,
        _ => panic!("a result that this test does not know: {case}"),
    };
    assert_eq!(columns[2..16], ["?"; 14], "{case}");
    assert_eq!(KeyFile::decode(&bytes).err(), Some(error), "{case}");
    Kind::Refused
}

#[test]
fn the_vectors_of_the_key_file_hold() {
    let mut lines = VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some(
            "# result\tbytes\tpassword\tsalt\targon2_version\tmemory_kib\tpasses\tlanes\t\
             argon2_secret\targon2_associated_data\tvault_id\tnonce\tmk\tp\tk_file\t\
             associated_data\tcase"
        )
    );
    let kinds: Vec<Kind> = lines
        .filter(|line| !line.starts_with('#'))
        .map(check)
        .collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    // A case that is lost changes one of the numbers.
    assert_eq!(count(Kind::Argon2id), 2);
    assert_eq!(count(Kind::Accepted), 2);
    assert_eq!(count(Kind::Refused), 19);
    assert_eq!(count(Kind::NotOpened), 15);
}

#[test]
fn a_damaged_cell_fails_in_every_line() {
    for line in VECTORS.lines().filter(|line| !line.starts_with('#')) {
        // The cells that `check` reads in such a line, apart from the name of the case.
        let cells: &[usize] = match check(line) {
            Kind::Argon2id | Kind::NotOpened => &[0, 1],
            Kind::Accepted => &[0, 1, 3, 10, 11, 15],
            Kind::Refused => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        };
        for cell in cells {
            let mut columns: Vec<String> = line.split('\t').map(str::to_owned).collect();
            columns[*cell].push('x');
            let damaged = columns.join("\t");
            assert!(
                std::panic::catch_unwind(|| check(&damaged)).is_err(),
                "cell {cell}"
            );
        }
    }
}
