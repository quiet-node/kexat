//! Compares the keys and the seal with the files of `Vectors/`. A second implementation made those of
//! `0.1/` from the text of ADR 0013 and ADR 0016, and an independent library made the sealed bytes of
//! `known-answers/seals.json`. No failure prints a key or a plaintext.

use kexat_types::{ItemId, KEY_LENGTH, MasterKey, VaultId, VersionId};
use sha2::{Digest, Sha256};

use crate::keys::Label;
use crate::seal::{StoredForm, join_associated_data, seal_with_nonce};
use crate::{
    MAX_PLAINTEXT_LENGTH, OpenError, RandomError, SEAL_OVERHEAD, SealError, ValueKey, ValuePlace,
    derive_database_key, derive_value_key, open_value, plaintext_part, seal_value,
};

mod key_file;

/// The inputs and results of the key schedule.
const KEYS: &str = include_str!("../../../Vectors/0.1/key-schedule.txt");
/// The inputs of the seals, and the stored forms that are refused.
const SEAL_INPUTS: &str = include_str!("../../../Vectors/0.1/value-seal.txt");
/// The sealed bytes that belong to those inputs.
const SEALS: &str = include_str!("../../../Vectors/known-answers/seals.json");

/// The bytes that lower-case hexadecimal digits stand for.
fn unhex(text: &str) -> Vec<u8> {
    let hexadecimal = |digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    assert!(
        text.len().is_multiple_of(2) && text.bytes().all(hexadecimal),
        "not whole bytes in hexadecimal"
    );
    let digits = text.as_bytes().chunks(2);
    digits
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The bytes of a field of fixed length.
fn array<const N: usize>(text: &str) -> [u8; N] {
    <[u8; N]>::try_from(unhex(text)).unwrap_or_else(|_| panic!("a field has another length"))
}

/// The lines of a file without its comments.
fn lines(file: &str) -> impl Iterator<Item = &str> {
    file.lines().filter(|line| !line.starts_with('#'))
}

/// The label of the key that a name in the file stands for. `None` for the anchor key and the keys of
/// the recovery key, which are not in this crate yet.
fn label(name: &str) -> Option<Label> {
    match name {
        "k_db" => Some(Label::Database),
        "k_val" => Some(Label::Value),
        "k_anchor" | "backup_identity_seed" | "k_auth" | "k_bk" => None,
        _ => panic!("the file names a key that this test does not know: {name}"),
    }
}

/// The key with this label, derived by the function that belongs to it.
fn derived(master_key: &[u8; KEY_LENGTH], vault_id: VaultId, label: Label) -> [u8; KEY_LENGTH] {
    let (master_key, mut output) = (MasterKey::new(master_key), [0; KEY_LENGTH]);
    match label {
        Label::Database => {
            derive_database_key(&master_key, vault_id, &mut output).unwrap();
            output
        }
        Label::Value => {
            let key = derive_value_key(&master_key, vault_id, &mut output).unwrap();
            assert_eq!(key.vault_id, vault_id);
            *key.bytes
        }
        Label::KeyFileWrap | Label::KeyFile => panic!("no key from the master key has this label"),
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
            panic!("a line has other columns");
        };
        if let Some(name) = case.strip_prefix("info of ") {
            if let Some(label) = label(name) {
                assert_eq!(label.bytes(), unhex(bytes), "{case}");
                labels += 1;
            } else {
                others += 1;
            }
        } else if let Some((_, name)) = case.split_once(" set: ") {
            if let Some(label) = label(name) {
                let vault_id = VaultId::from_bytes(array(salt)).unwrap();
                let made = derived(&array(input_key), vault_id, label);
                assert_eq!(label.bytes(), unhex(info), "{case}");
                assert!(made == array(output), "{case}");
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
    let key = derived(&master_key, vault_id(1), Label::Value);
    let others = [
        derived(&[8; KEY_LENGTH], vault_id(1), Label::Value),
        derived(&master_key, vault_id(2), Label::Value),
        derived(&master_key, vault_id(1), Label::Database),
    ];
    assert!(!others.contains(&key));
}

/// The key of the values, made up.
const KEY: [u8; KEY_LENGTH] = [7; KEY_LENGTH];

/// The ids of a vault, an item and a version, made up.
const IDS: [[u8; 16]; 3] = [[1; 16], [2; 16], [3; 16]];

/// The vault and the place that the three ids name. `None` when one of them is zero.
fn place([vault, item, version]: [[u8; 16]; 3]) -> Option<(VaultId, ValuePlace)> {
    let place = ValuePlace {
        item_id: ItemId::from_bytes(item).ok()?,
        version_id: VersionId::from_bytes(version).ok()?,
    };
    Some((VaultId::from_bytes(vault).ok()?, place))
}

/// A key and a place for the tests that need no certain ones.
fn own() -> (ValueKey<'static>, ValuePlace) {
    let (vault_id, place) = place(IDS).unwrap();
    let bytes = &KEY;
    (ValueKey { vault_id, bytes }, place)
}

/// Why a stored form does not open. The refusal has to leave the buffer as it was.
fn refusal(bytes: &[u8; KEY_LENGTH], ids: [[u8; 16]; 3], stored: &[u8]) -> OpenError {
    let (vault_id, place) = place(ids).unwrap();
    let mut buffer = stored.to_vec();
    let error = open_value(&ValueKey { vault_id, bytes }, &place, &mut buffer).err();
    assert!(buffer == stored, "a refused buffer has changed");
    error.unwrap()
}

/// The vault and the place that finished associated data names.
fn place_in(expected: &[u8]) -> (VaultId, ValuePlace) {
    let mut parts = expected.chunks(16).skip(1);
    let mut id = || parts.next().unwrap().try_into().unwrap();
    let (vault_id, place) = place([id(), id(), id()]).unwrap();
    assert_eq!(join_associated_data(vault_id, &place), expected);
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

/// A buffer that is ready for its seal.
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
    let same = match sealed(case, "stored") {
        Some(bytes) => stored == bytes,
        None => Sha256::digest(&stored)[..] == sealed(case, "sha256").unwrap(),
    };
    assert!(same, "{case}");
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
            panic!("a line has other columns");
        };
        let expected = match result {
            "seal_length" => Some(OpenError::SealLength),
            "seal_format" => Some(OpenError::SealFormat),
            "ok" | "zero_identifier" => None,
            _ => panic!("the file names a refusal that this test does not know: {result}"),
        };
        if let Some(error) = expected {
            assert_eq!(refusal(&KEY, IDS, &unhex(bytes)), error, "{case}");
            refused += 1;
        } else if vault_id != "?" {
            let place = place([array(vault_id), array(item_id), array(version_id)]);
            assert_eq!(place.is_some(), result == "ok", "{case}");
            if let Some((vault_id, place)) = place {
                let made = join_associated_data(vault_id, &place);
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

/// The longest value, which the plain file leaves out because it is too long for it.
#[test]
fn the_longest_value_is_sealed_and_opened() {
    let line = lines(SEAL_INPUTS).find(|line| line.ends_with("inputs of a seal of 3 bytes"));
    let cells: Vec<&str> = line.unwrap().split('\t').collect();
    let longest = vec![0; MAX_PLAINTEXT_LENGTH];
    let case = "inputs of a seal of 1,048,576 bytes";
    check_seal(case, cells[6], cells[7], cells[8], &longest);
}

/// One byte over the longest or under the shortest form is refused before anything else happens.
#[test]
fn a_buffer_of_another_length_is_refused() {
    let (key, place) = own();
    for (length, refused) in [
        (0, SealError::BufferLength),
        (SEAL_OVERHEAD - 1, SealError::BufferLength),
        (
            MAX_PLAINTEXT_LENGTH + SEAL_OVERHEAD + 1,
            SealError::PlaintextCap,
        ),
    ] {
        let mut buffer = vec![1; length];
        assert_eq!(plaintext_part(&mut buffer).err(), Some(refused));
        assert_eq!(seal_value(&key, &place, &mut buffer), Err(refused));
        assert!(buffer.iter().all(|byte| *byte == 1), "{length} bytes");
        // The first byte names no format either, but the length is checked before it.
        assert_eq!(refusal(&KEY, IDS, &buffer), OpenError::SealLength);
    }
}

/// Every seal draws the whole nonce anew, so two seals of one value differ.
#[test]
fn every_seal_has_its_own_nonce() {
    let (key, place) = own();
    let mut nonces = Vec::new();
    for _ in 0..32 {
        let mut stored = buffer_with(b"made up");
        seal_value(&key, &place, &mut stored).unwrap();
        nonces.push(stored[1..25].to_vec());
    }
    // Every byte of the nonce is random: none is the same in all 32.
    for index in 0..24 {
        let changes = nonces.iter().any(|nonce| nonce[index] != nonces[0][index]);
        assert!(changes, "byte {index} of the nonce");
    }
}

/// A failed random source ends the seal before the plaintext changes. The format byte is cleared
/// earlier, and here it is zero from the start.
#[test]
fn nothing_is_sealed_without_random_bytes() {
    let (key, place) = own();
    let mut buffer = buffer_with(b"made up");
    let no_random_bytes = |_: &mut [u8]| Err(RandomError::System);
    let result = seal_with_nonce(&key, &place, &mut buffer, no_random_bytes);
    assert_eq!(result, Err(SealError::Random));
    assert!(buffer == buffer_with(b"made up"), "the buffer has changed");
}

/// A buffer that held a stored form loses its format byte as soon as a plaintext can stand in it, so
/// a caller that stores it by mistake stores nothing that passes for sealed.
#[test]
fn a_plaintext_never_stands_behind_a_format_byte() {
    let (key, place) = own();
    let mut stored = buffer_with(b"made up");
    seal_value(&key, &place, &mut stored).unwrap();
    assert_eq!(stored[0], 2);

    let mut opened = stored.clone();
    open_value(&key, &place, &mut opened).unwrap();
    assert_eq!(opened[0], 0, "opened");

    let mut lent = stored.clone();
    plaintext_part(&mut lent).unwrap();
    assert_eq!(lent[0], 0, "lent for a new plaintext");

    // A byte of no format, as in a buffer that the caller filled without `plaintext_part`.
    let mut foreign = buffer_with(b"made up");
    foreign[0] = 1;
    let no_random_bytes = |_: &mut [u8]| Err(RandomError::System);
    let result = seal_with_nonce(&key, &place, &mut foreign, no_random_bytes);
    assert_eq!(result, Err(SealError::Random));
    assert_eq!(foreign[0], 0, "not sealed");
}

/// A second seal would put a new nonce and tag over those that the value needs, and nobody could open
/// it again. So it is refused, with the key and place of the first seal and with others, and the
/// stored form stays as it was.
#[test]
fn a_sealed_buffer_is_not_sealed_again() {
    let (key, own_place) = own();
    let (_, other_place) = place([[1; 16], [4; 16], [5; 16]]).unwrap();
    let mut stored = buffer_with(b"made up");
    seal_value(&key, &own_place, &mut stored).unwrap();
    let before = stored.clone();
    for place in [&own_place, &other_place] {
        let result = seal_value(&key, place, &mut stored);
        assert_eq!(result, Err(SealError::AlreadySealed));
        assert!(stored == before, "the stored form has changed");
    }
    let opened = open_value(&key, &own_place, &mut stored).unwrap();
    assert!(opened.expose() == b"made up");

    // The opened buffer holds a plaintext again, so it can be sealed for another place.
    seal_value(&key, &other_place, &mut stored).unwrap();
    let opened = open_value(&key, &other_place, &mut stored).unwrap();
    assert!(opened.expose() == b"made up");
}

/// A stored form opens only unchanged, with its own key and in its own place.
#[test]
fn every_change_is_refused() {
    let (key, place) = own();
    let mut stored = buffer_with(b"made up");
    seal_value(&key, &place, &mut stored).unwrap();

    for index in 0..stored.len() {
        let mut changed = stored.clone();
        changed[index] ^= 1;
        let expected = match index {
            0 => OpenError::SealFormat,
            _ => OpenError::Authentication,
        };
        assert_eq!(refusal(&KEY, IDS, &changed), expected, "byte {index}");
    }
    let longer = [&stored[..], &[0]].concat();
    for bytes in [&stored[..stored.len() - 1], &longer] {
        assert_eq!(refusal(&KEY, IDS, bytes), OpenError::Authentication);
    }
    let other_key = refusal(&[8; KEY_LENGTH], IDS, &stored);
    assert_eq!(other_key, OpenError::Authentication);
    for index in 0..3 {
        let mut ids = IDS;
        ids[index] = [4; 16];
        let error = refusal(&KEY, ids, &stored);
        assert_eq!(error, OpenError::Authentication, "id {index}");
    }

    let opened = open_value(&key, &place, &mut stored).unwrap();
    assert!(opened.expose() == b"made up");
}
