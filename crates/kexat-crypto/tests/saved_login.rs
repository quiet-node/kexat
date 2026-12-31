//! A login on its whole way: key file, keys, payload, seal, and back.

#![cfg(test)]

use kexat_crypto::{
    OpenError, SEAL_OVERHEAD, ValueKey, ValuePlace, VaultKey, derive_key, fill_random, open_value,
    plaintext_part, seal_value,
};
use kexat_files::{KEY_FILE_LENGTH, KeyFile, KeyFileError, LoginPayload};
use kexat_types::{BorrowedSecret, ItemId, KEY_LENGTH, MasterKey, RecordKind, VaultId, VersionId};

const NAME: &str = "made up login";
const USERNAME: &str = "made up user";
const PASSWORD: &[u8] = b"made up password";

/// What a vault with one login keeps.
struct Vault {
    key_file: [u8; KEY_FILE_LENGTH],
    item_id: ItemId,
    version_id: VersionId,
    kind: RecordKind,
    sealed: Vec<u8>,
}

/// The step that refused.
#[derive(Debug, PartialEq)]
enum Refusal {
    KeyFile(KeyFileError),
    Seal(OpenError),
    Payload,
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    fill_random(&mut bytes).unwrap();
    bytes
}

fn value_key(file: &KeyFile) -> [u8; KEY_LENGTH] {
    let mut key = [0; KEY_LENGTH];
    derive_key(&file.master_key, file.vault_id, VaultKey::Value, &mut key).unwrap();
    key
}

/// Makes a vault and saves one login in it.
fn save() -> Vault {
    let master_key = random();
    let file = KeyFile {
        vault_id: VaultId::from_bytes(random()).unwrap(),
        master_key: MasterKey::new(&master_key),
    };
    let mut key_file = [0; KEY_FILE_LENGTH];
    file.encode(&mut key_file).unwrap();

    let place = ValuePlace {
        vault_id: file.vault_id,
        item_id: ItemId::from_bytes(random()).unwrap(),
        version_id: VersionId::from_bytes(random()).unwrap(),
    };
    let login = LoginPayload {
        name: NAME,
        password: Some(BorrowedSecret::new(PASSWORD)),
        username: Some(USERNAME),
    };
    let mut sealed = vec![0; login.encoded_length().unwrap().strict_add(SEAL_OVERHEAD)];
    login.encode(plaintext_part(&mut sealed).unwrap()).unwrap();
    seal_value(&ValueKey::new(&value_key(&file)), &place, &mut sealed).unwrap();
    Vault {
        key_file,
        item_id: place.item_id,
        version_id: place.version_id,
        kind: RecordKind::Login,
        sealed,
    }
}

/// Opens the login again from what the vault keeps, as after a restart.
fn read(vault: &Vault) -> Result<(), Refusal> {
    let file = KeyFile::decode(&BorrowedSecret::new(&vault.key_file)).map_err(Refusal::KeyFile)?;
    let place = ValuePlace {
        vault_id: file.vault_id,
        item_id: vault.item_id,
        version_id: vault.version_id,
    };
    let mut stored = vault.sealed.clone();
    let payload = open_value(&ValueKey::new(&value_key(&file)), &place, &mut stored)
        .map_err(Refusal::Seal)?;
    let login = LoginPayload::decode(vault.kind, &payload).map_err(|_| Refusal::Payload)?;
    assert_eq!((login.name, login.username), (NAME, Some(USERNAME)));
    assert!(login.password.unwrap().expose() == PASSWORD);
    Ok(())
}

#[test]
fn a_saved_login_comes_back() {
    let vault = save();
    assert_eq!(read(&vault), Ok(()));
    // The first byte of the sealed form is its format; none of the fields is readable in the rest.
    for field in [NAME.as_bytes(), USERNAME.as_bytes(), PASSWORD] {
        assert!(!vault.sealed.windows(field.len()).any(|part| part == field));
    }
}

#[test]
fn a_changed_byte_anywhere_is_refused() {
    let forged = Err(Refusal::Seal(OpenError::Authentication));

    let mut vault = save();
    for index in 0..KEY_FILE_LENGTH {
        vault.key_file[index] ^= 1;
        let expected = match index {
            0..8 => Err(Refusal::KeyFile(KeyFileError::WrongMagic)),
            8 => Err(Refusal::KeyFile(KeyFileError::UnknownVersion)),
            _ => Err(Refusal::Seal(OpenError::Authentication)),
        };
        assert_eq!(read(&vault), expected, "byte {index} of the key file");
        vault.key_file[index] ^= 1;
    }
    for index in 0..vault.sealed.len() {
        vault.sealed[index] ^= 1;
        let expected = match index {
            0 => Err(Refusal::Seal(OpenError::SealFormat)),
            _ => Err(Refusal::Seal(OpenError::Authentication)),
        };
        assert_eq!(read(&vault), expected, "byte {index} of the sealed login");
        vault.sealed[index] ^= 1;
    }
    for index in 0..16 {
        let (item, version) = (*vault.item_id.as_bytes(), *vault.version_id.as_bytes());
        let mut changed = item;
        changed[index] ^= 1;
        vault.item_id = ItemId::from_bytes(changed).unwrap();
        assert_eq!(read(&vault), forged, "byte {index} of the record id");
        vault.item_id = ItemId::from_bytes(item).unwrap();

        let mut changed = version;
        changed[index] ^= 1;
        vault.version_id = VersionId::from_bytes(changed).unwrap();
        assert_eq!(read(&vault), forged, "byte {index} of the version id");
        vault.version_id = VersionId::from_bytes(version).unwrap();
    }
    vault.kind = RecordKind::ApiKey;
    assert_eq!(read(&vault), Err(Refusal::Payload));
    vault.kind = RecordKind::Login;
    assert_eq!(read(&vault), Ok(()));
}

#[test]
fn a_login_of_another_vault_is_refused() {
    let (mut vault, other) = (save(), save());
    vault.sealed = other.sealed;
    let forged = Err(Refusal::Seal(OpenError::Authentication));
    assert_eq!(read(&vault), forged);
    // Its record and version ids do not help: the key is another one.
    vault.item_id = other.item_id;
    vault.version_id = other.version_id;
    assert_eq!(read(&vault), forged);
}
