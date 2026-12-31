use std::{env, fs, path::PathBuf, process};

use super::*;

// Made-up values.
const MARKER: &str = "made-up password that no file may hold in the clear";

/// A folder of one test, which goes when the test ends.
struct Place(PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let path = env::temp_dir().join(format!("kexat-core-{}-{test}", process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn secret(text: &str) -> SecretBuf {
    let mut secret = SecretBuf::new(text.len()).unwrap();
    secret.expose_mut().copy_from_slice(text.as_bytes());
    secret
}

fn row(id: ItemId, name: &str, username: &str) -> Row {
    Row {
        id,
        name: name.to_owned(),
        username: username.to_owned(),
    }
}

#[test]
fn a_saved_login_is_there_after_a_new_open() {
    let place = Place::new("saved");
    let mut vault = Vault::create(&place.0).unwrap();
    assert_eq!(vault.list(None, 9), Ok((Vec::new(), false)));
    let id = vault
        .add_login("made-up name", "made-up user", &secret(MARKER))
        .unwrap();
    for _ in 0..2 {
        let rows = vec![row(id, "made-up name", "made-up user")];
        assert_eq!(vault.list(None, 9), Ok((rows, false)));
        assert!(vault.password(id).unwrap().expose() == MARKER.as_bytes());
        vault.close().unwrap();
        vault = Vault::open(&place.0).unwrap();
    }
}

#[test]
fn a_list_comes_in_pages_and_shows_no_username_as_empty() {
    let place = Place::new("pages");
    let mut vault = Vault::create(&place.0).unwrap();
    let mut rows: Vec<Row> = ["one", "two", "three"]
        .into_iter()
        .map(|name| {
            let id = vault.add_login(name, "", &secret(MARKER)).unwrap();
            row(id, name, "")
        })
        .collect();
    rows.sort_by_key(|row| *row.id.as_bytes());
    let last = rows.split_off(2);
    let after = rows[1].id;
    assert_eq!(vault.list(None, 2), Ok((rows, true)));
    assert_eq!(vault.list(Some(after), 2), Ok((last, false)));
}

#[test]
fn each_field_has_its_bounds() {
    let place = Place::new("bounds");
    let mut vault = Vault::create(&place.0).unwrap();
    let text = |length| "x".repeat(length);
    for (name, username, password, good) in [
        (0, 0, 1, false),
        (1, 0, 1, true),
        (256, 256, 1024, true),
        (257, 0, 1, false),
        (1, 257, 1, false),
        (1, 0, 1025, false),
    ] {
        let added = vault.add_login(&text(name), &text(username), &secret(&text(password)));
        let expected = if good { None } else { Some(VaultError::Length) };
        assert_eq!(added.err(), expected, "{name} {username} {password}");
    }
    assert_eq!(vault.list(None, 9).unwrap().0.len(), 2);
}

#[test]
fn what_is_not_there_is_not_found() {
    let place = Place::new("missing");
    assert_eq!(Vault::open(&place.0).err(), Some(VaultError::NotFound));
    let vault = Vault::create(&place.0).unwrap();
    let id = ItemId::from_bytes([1; 16]).unwrap();
    assert_eq!(vault.password(id).err(), Some(VaultError::NotFound));
    assert_eq!(Vault::create(&place.0).err(), Some(VaultError::Exists));
}

#[test]
fn a_value_opens_only_in_its_own_place() {
    let place = Place::new("moved");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = vault
        .add_login("made-up name", "", &secret(MARKER))
        .unwrap();
    let from = vault.store.current(id).unwrap().unwrap();
    let to = ItemId::from_bytes([1; 16]).unwrap();
    vault
        .store
        .add(&NewRecord {
            item_id: to,
            version_id: VersionId::from_bytes([2; 16]).unwrap(),
            kind: from.kind,
            name: &from.name,
            created_by: from.created_by,
            place_host: None,
            created_at: from.created_at,
            origin: from.origin,
            key_epoch: from.key_epoch,
            sealed: &from.sealed,
        })
        .unwrap();
    assert_eq!(vault.password(to).err(), Some(VaultError::Damaged));
    assert_eq!(vault.list(None, 9), Err(VaultError::Damaged));
    assert!(vault.password(id).is_ok());
}

#[test]
fn two_vaults_have_different_keys_and_no_file_holds_a_password() {
    let places = [Place::new("first"), Place::new("second")];
    let [first, second] = places.each_ref().map(|place| {
        let mut vault = Vault::create(&place.0).unwrap();
        vault
            .add_login("made-up name", "", &secret(MARKER))
            .unwrap();
        vault
    });
    assert!(first.vault_id != second.vault_id);
    assert!(first.master_key.expose() != second.master_key.expose());
    for place in &places {
        let mut files = 0;
        for entry in fs::read_dir(place.0.join("data/g1")).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            assert!(
                !bytes
                    .windows(MARKER.len())
                    .any(|part| part == MARKER.as_bytes())
            );
            files += 1;
        }
        assert!(files >= 2);
    }
}

/// `kexatd` hands the vault to the thread that owns it.
#[test]
fn a_vault_can_go_to_another_thread() {
    fn send<T: Send>() {}
    send::<Vault>();
}
