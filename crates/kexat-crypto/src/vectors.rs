//! Compares the keys with `Vectors/0.1/key-schedule.txt`, which a second implementation made from
//! the text of ADR 0016.

use kexat_types::VaultId;

use crate::{KEY_LENGTH, MasterKey, VaultKey, derive_key};

const VECTORS: &str = include_str!("../../../Vectors/0.1/key-schedule.txt");

fn unhex(text: &str) -> Vec<u8> {
    let hexadecimal = |digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    assert!(
        text.len().is_multiple_of(2) && text.bytes().all(hexadecimal),
        "not whole bytes in hexadecimal: {text}"
    );
    let digits = text.as_bytes().chunks(2);
    digits
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn unhex32(text: &str) -> [u8; KEY_LENGTH] {
    unhex(text).try_into().unwrap()
}

/// The key that a name in the file stands for. `None` for the keys of the recovery key, which are
/// not in this crate yet.
fn vault_key(name: &str) -> Option<VaultKey> {
    match name {
        "k_db" => Some(VaultKey::Database),
        "k_val" => Some(VaultKey::Value),
        "k_anchor" => Some(VaultKey::Anchor),
        "backup_identity_seed" | "k_auth" | "k_bk" => None,
        _ => panic!("the file names a key that this test does not know: {name}"),
    }
}

fn derived(master_key: &[u8; KEY_LENGTH], vault_id: VaultId, key: VaultKey) -> [u8; KEY_LENGTH] {
    let mut output = [0; KEY_LENGTH];
    derive_key(&MasterKey::new(master_key), vault_id, key, &mut output).unwrap();
    output
}

/// Every line of the file is either compared or named here as one that is not for this crate.
#[test]
fn every_key_is_that_of_the_vectors() {
    let (mut labels, mut keys, mut others) = (0, 0, 0);
    for line in VECTORS.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            result,
            bytes,
            input_key,
            salt,
            info,
            _,
            vault_id,
            output,
            length,
            case,
        ] = cells[..]
        else {
            panic!("the line has other columns: {line}");
        };
        if let Some(name) = case.strip_prefix("info of ") {
            if let Some(key) = vault_key(name) {
                assert_eq!(key.label(), unhex(bytes), "{case}");
                labels += 1;
            } else {
                others += 1;
            }
        } else if let Some((_, name)) = case.split_once(" set: ") {
            if let Some(key) = vault_key(name) {
                let vault_id = VaultId::from_bytes(unhex(salt).try_into().unwrap()).unwrap();
                let made = derived(&unhex32(input_key), vault_id, key);
                assert_eq!(key.label(), unhex(info), "{case}");
                assert_eq!(made, unhex32(output), "{case}");
                keys += 1;
            } else {
                others += 1;
            }
        } else if case == "output length of every key" {
            assert_eq!(length.parse(), Ok(KEY_LENGTH));
        } else if result == "zero_identifier" {
            assert!(VaultId::from_bytes(unhex(vault_id).try_into().unwrap()).is_err());
        } else {
            assert_eq!(case, "salt of the keys from RK");
            others += 1;
        }
    }
    assert_eq!((labels, keys, others), (3, 6, 10));
}

/// A changed master key, vault id or purpose gives another key.
#[test]
fn every_input_counts() {
    let master_key = [7; KEY_LENGTH];
    let vault_id = |byte| VaultId::from_bytes([byte; 16]).unwrap();
    let key = derived(&master_key, vault_id(1), VaultKey::Value);
    assert_ne!(key, derived(&[8; KEY_LENGTH], vault_id(1), VaultKey::Value));
    assert_ne!(key, derived(&master_key, vault_id(2), VaultKey::Value));
    assert_ne!(key, derived(&master_key, vault_id(1), VaultKey::Database));
    assert_ne!(key, derived(&master_key, vault_id(1), VaultKey::Anchor));
}
