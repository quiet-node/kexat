//! Compares the keys and the seal with the files of `Vectors/`. A second implementation made those of
//! `0.1/` from the text of ADR 0013 and ADR 0016, and an independent library made the sealed bytes of
//! `known-answers/seals.json`.

use kexat_types::{ItemId, KEY_LENGTH, MasterKey, VaultId, VersionId};
use sha2::{Digest, Sha256};

use crate::keys::{DATABASE_LABEL, VALUE_LABEL};
use crate::seal::{AssociatedData, StoredForm, seal_with_nonce};
use crate::{
    MAX_PLAINTEXT_LENGTH, OpenError, RandomError, SEAL_OVERHEAD, SealError, ValueKey, ValuePlace,
    derive_database_key, derive_value_key, open_value, plaintext_part, seal_value,
};

const KEYS: &str = include_str!("../../../Vectors/0.1/key-schedule.txt");
const SEAL_INPUTS: &str = include_str!("../../../Vectors/0.1/value-seal.txt");
const SEALS: &str = include_str!("../../../Vectors/known-answers/seals.json");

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

fn array<const N: usize>(text: &str) -> [u8; N] {
    unhex(text).try_into().unwrap()
}

/// The lines of a file without its comments.
fn lines(file: &str) -> impl Iterator<Item = &str> {
    file.lines().filter(|line| !line.starts_with('#'))
}

/// The label of the key that a name in the file stands for. `None` for the anchor key and the keys of
/// the recovery key, which are not in this crate yet.
fn label(name: &str) -> Option<&'static [u8]> {
    match name {
        "k_db" => Some(DATABASE_LABEL),
        "k_val" => Some(VALUE_LABEL),
        "k_anchor" | "backup_identity_seed" | "k_auth" | "k_bk" => None,
        _ => panic!("the file names a key that this test does not know: {name}"),
    }
}

/// The key with this label, derived by the function that belongs to it.
fn derived(master_key: &[u8; KEY_LENGTH], vault_id: VaultId, label: &[u8]) -> [u8; KEY_LENGTH] {
    let (master_key, mut output) = (MasterKey::new(master_key), [0; KEY_LENGTH]);
    if label == DATABASE_LABEL {
        derive_database_key(&master_key, vault_id, &mut output).unwrap();
        output
    } else {
        *derive_value_key(&master_key, vault_id, &mut output)
            .unwrap()
            .bytes
    }
}

/// Every line of the file is either compared or named here as one that is not for this crate.
#[test]
fn every_key_is_that_of_the_vectors() {
    let (mut labels, mut keys, mut others) = (0, 0, 0);
    for line in lines(KEYS) {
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
            if let Some(label) = label(name) {
                assert_eq!(label, unhex(bytes), "{case}");
                labels += 1;
            } else {
                others += 1;
            }
        } else if let Some((_, name)) = case.split_once(" set: ") {
            if let Some(label) = label(name) {
                let vault_id = VaultId::from_bytes(array(salt)).unwrap();
                let made = derived(&array(input_key), vault_id, label);
                assert_eq!(label, unhex(info), "{case}");
                assert_eq!(made, array(output), "{case}");
                keys += 1;
            } else {
                others += 1;
            }
        } else if case == "output length of every key" {
            assert_eq!(length.parse(), Ok(KEY_LENGTH));
        } else if result == "zero_identifier" {
            assert!(VaultId::from_bytes(array(vault_id)).is_err());
        } else {
            assert_eq!(case, "salt of the keys from RK");
            others += 1;
        }
    }
    assert_eq!((labels, keys, others), (2, 4, 13));
}

/// A changed master key, vault id or purpose gives another key.
#[test]
fn every_input_counts() {
    let master_key = [7; KEY_LENGTH];
    let vault_id = |byte| VaultId::from_bytes([byte; 16]).unwrap();
    let key = derived(&master_key, vault_id(1), VALUE_LABEL);
    assert_ne!(key, derived(&[8; KEY_LENGTH], vault_id(1), VALUE_LABEL));
    assert_ne!(key, derived(&master_key, vault_id(2), VALUE_LABEL));
    assert_ne!(key, derived(&master_key, vault_id(1), DATABASE_LABEL));
}

const KEY: [u8; KEY_LENGTH] = [7; KEY_LENGTH];

/// The vault and the place that the three ids name.
fn place(vault: [u8; 16], item: [u8; 16], version: [u8; 16]) -> Option<(VaultId, ValuePlace)> {
    let place = ValuePlace {
        item_id: ItemId::from_bytes(item).ok()?,
        version_id: VersionId::from_bytes(version).ok()?,
    };
    Some((VaultId::from_bytes(vault).ok()?, place))
}

/// A key and a place for the tests that need no certain ones.
fn own() -> (ValueKey<'static>, ValuePlace) {
    let (vault_id, place) = place([1; 16], [2; 16], [3; 16]).unwrap();
    let bytes = &KEY;
    (ValueKey { vault_id, bytes }, place)
}

/// The vault and the place that finished associated data names.
fn place_in(associated_data: &[u8]) -> (VaultId, ValuePlace) {
    let mut parts = associated_data.chunks(16).skip(1);
    let mut id = || parts.next().unwrap().try_into().unwrap();
    let (vault_id, place) = place(id(), id(), id()).unwrap();
    assert_eq!(AssociatedData::new(vault_id, &place, 2).0, associated_data);
    (vault_id, place)
}

/// A field of the sealed bytes that belong to a case of `value-seal.txt`. `None` without the field.
fn sealed(case: &str, field: &str) -> Option<Vec<u8>> {
    let (_, seals) = SEALS.split_once("\"value-seal.json\"").unwrap();
    let (_, entry) = seals.split_once(&format!("\"{case}\"")).unwrap();
    let (entry, _) = entry.split_once('}').unwrap();
    let (_, value) = entry.split_once(&format!("\"{field}\": \""))?;
    Some(unhex(value.split_once('"').unwrap().0))
}

fn buffer_with(plaintext: &[u8]) -> Vec<u8> {
    let mut buffer = vec![0; SEAL_OVERHEAD];
    buffer.extend(plaintext);
    plaintext_part(&mut buffer)
        .unwrap()
        .copy_from_slice(plaintext);
    buffer
}

/// Seals with the inputs of a case, compares the stored form with the sealed bytes and opens it.
fn check_seal(case: &str, key: &str, nonce: &str, associated_data: &str, plaintext: &[u8]) {
    let (bytes, (vault_id, place)) = (&array(key), place_in(&unhex(associated_data)));
    let key = ValueKey { vault_id, bytes };
    let mut stored = buffer_with(plaintext);
    let fill = |target: &mut [u8]| {
        target.copy_from_slice(&unhex(nonce));
        Ok(())
    };
    seal_with_nonce(&key, &place, &mut stored, fill).unwrap();
    match sealed(case, "stored") {
        Some(bytes) => assert_eq!(stored, bytes, "{case}"),
        None => assert_eq!(
            Sha256::digest(&stored)[..],
            sealed(case, "sha256").unwrap(),
            "{case}"
        ),
    }
    let opened = open_value(&key, &place, &mut stored).unwrap();
    assert!(opened.expose() == plaintext, "{case}");
}

/// Every line of the file is compared.
#[test]
fn every_seal_is_that_of_the_vectors() {
    let (mut data, mut seals, mut parts, mut refused) = (0, 0, 0, 0);
    for line in lines(SEAL_INPUTS) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            result,
            bytes,
            vault_id,
            item_id,
            version_id,
            _,
            key,
            nonce,
            associated_data,
            plaintext,
            size,
            ciphertext,
            tag,
            case,
        ] = cells[..]
        else {
            panic!("the line has other columns: {line}");
        };
        let expected = match result {
            "seal_length" => Some(OpenError::SealLength),
            "seal_format" => Some(OpenError::SealFormat),
            "ok" | "zero_identifier" => None,
            _ => panic!("the file names a refusal that this test does not know: {result}"),
        };
        if let Some(error) = expected {
            let (key, place) = own();
            let opened = open_value(&key, &place, &mut unhex(bytes)).err();
            assert_eq!(opened, Some(error), "{case}");
            refused += 1;
        } else if vault_id != "?" {
            let place = place(array(vault_id), array(item_id), array(version_id));
            assert_eq!(place.is_some(), result == "ok", "{case}");
            if let Some((vault_id, place)) = place {
                let made = AssociatedData::new(vault_id, &place, 2).0;
                assert_eq!(made, unhex(bytes), "{case}");
            }
            data += 1;
        } else if key != "?" {
            let plaintext = unhex(plaintext);
            assert_eq!(size.parse(), Ok(plaintext.len() + SEAL_OVERHEAD), "{case}");
            check_seal(case, key, nonce, associated_data, &plaintext);
            seals += 1;
        } else {
            let mut stored = unhex(bytes);
            let form = StoredForm::split(&mut stored).unwrap();
            assert_eq!(*form.format, 2, "{case}");
            assert_eq!(form.nonce[..], unhex(nonce), "{case}");
            assert_eq!(form.value[..], unhex(ciphertext), "{case}");
            assert_eq!(form.tag[..], unhex(tag), "{case}");
            parts += 1;
        }
    }
    assert_eq!((data, seals, parts, refused), (7, 3, 2, 7));
}

/// The lengths that the plain file leaves out, because they are too long for it.
#[test]
fn the_longest_value_is_sealed_and_a_longer_one_is_refused() {
    let line = lines(SEAL_INPUTS).find(|line| line.ends_with("inputs of a seal of 3 bytes"));
    let cells: Vec<&str> = line.unwrap().split('\t').collect();
    let longest = vec![0; MAX_PLAINTEXT_LENGTH];
    let case = "inputs of a seal of 1,048,576 bytes";
    check_seal(case, cells[6], cells[7], cells[8], &longest);

    let (key, place) = own();
    let mut buffer = vec![2; MAX_PLAINTEXT_LENGTH + SEAL_OVERHEAD];
    let not_sealed = open_value(&key, &place, &mut buffer).err();
    assert_eq!(not_sealed, Some(OpenError::Authentication));
    buffer.push(2);
    assert_eq!(
        plaintext_part(&mut buffer).err(),
        Some(SealError::PlaintextCap)
    );
    let too_long = seal_value(&key, &place, &mut buffer);
    assert_eq!(too_long, Err(SealError::PlaintextCap));
    // The length is checked before the format.
    for format in [2, 1] {
        buffer[0] = format;
        let too_long = open_value(&key, &place, &mut buffer).err();
        assert_eq!(too_long, Some(OpenError::SealLength));
    }
}

#[test]
fn a_buffer_without_room_for_a_seal_is_refused() {
    let (key, place) = own();
    let mut buffer = [0; SEAL_OVERHEAD - 1];
    let refused = Err(SealError::BufferLength);
    assert_eq!(plaintext_part(&mut buffer).map(|_| ()), refused);
    assert_eq!(seal_value(&key, &place, &mut buffer), refused);
}

/// Each seal draws a nonce of its own, and nothing is sealed without one.
#[test]
fn every_seal_has_its_own_nonce() {
    let (key, place) = own();
    let mut nonces = Vec::new();
    for _ in 0..32 {
        let mut stored = buffer_with(b"made up");
        seal_value(&key, &place, &mut stored).unwrap();
        nonces.push(stored[1..25].to_vec());
        assert!(open_value(&key, &place, &mut stored).unwrap().expose() == b"made up");
    }
    // Every byte of the nonce is random: none is the same in all 32.
    for index in 0..24 {
        let changes = nonces.iter().any(|nonce| nonce[index] != nonces[0][index]);
        assert!(changes, "byte {index} of the nonce");
    }

    let mut buffer = buffer_with(b"made up");
    let no_random_bytes = |_: &mut [u8]| Err(RandomError::System);
    let result = seal_with_nonce(&key, &place, &mut buffer, no_random_bytes);
    assert_eq!(result, Err(SealError::Random));
    assert_eq!(buffer, buffer_with(b"made up"));
}

/// A stored form opens only unchanged, with its own key and in its own place, and a refused one
/// leaves no plaintext behind.
#[test]
fn every_changed_byte_is_refused() {
    let ids = [[1; 16], [2; 16], [3; 16]];
    let own = place(ids[0], ids[1], ids[2]).unwrap();
    let mut stored = buffer_with(b"made up");
    seal_value(&self::own().0, &own.1, &mut stored).unwrap();
    let refused = |bytes: &[u8; KEY_LENGTH], place: &(VaultId, ValuePlace), stored: &[u8]| {
        let mut buffer = stored.to_vec();
        let key = ValueKey {
            vault_id: place.0,
            bytes,
        };
        let error = open_value(&key, &place.1, &mut buffer).err();
        assert_eq!(buffer, stored);
        error.unwrap()
    };

    for index in 0..stored.len() {
        let mut changed = stored.clone();
        changed[index] ^= 1;
        let expected = match index {
            0 => OpenError::SealFormat,
            _ => OpenError::Authentication,
        };
        assert_eq!(refused(&KEY, &own, &changed), expected, "byte {index}");
    }
    for index in 0..KEY_LENGTH {
        let mut key = KEY;
        key[index] ^= 1;
        assert_eq!(refused(&key, &own, &stored), OpenError::Authentication);
    }
    for index in 0..48 {
        let mut other = ids;
        other[index / 16][index % 16] ^= 128;
        let other = place(other[0], other[1], other[2]).unwrap();
        assert_eq!(refused(&KEY, &other, &stored), OpenError::Authentication);
    }
    let swapped = place(ids[0], ids[2], ids[1]).unwrap();
    assert_eq!(refused(&KEY, &swapped, &stored), OpenError::Authentication);
    let longer = [&stored[..], &[0]].concat();
    for bytes in [&stored[..stored.len() - 1], &longer] {
        assert_eq!(refused(&KEY, &own, bytes), OpenError::Authentication);
    }
}
