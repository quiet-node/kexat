use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    thread,
    time::Duration,
};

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
        kind: RecordKind::Login,
        name: name.to_owned(),
        username: username.to_owned(),
        website: String::new(),
        version: VersionNumber::FIRST,
    }
}

/// Saves a login with this password and without a website.
fn add(
    vault: &mut Vault,
    name: &str,
    username: &str,
    password: &str,
) -> Result<ItemId, VaultError> {
    vault.add(&New::Login {
        name,
        username,
        website: "",
        password: Value::Given(&secret(password)),
    })
}

fn number(number: u64) -> VersionNumber {
    VersionNumber::new(number).unwrap()
}

/// The value of a version as text, or of the current one.
fn value(vault: &Vault, id: ItemId, version: Option<u64>) -> Result<String, VaultError> {
    let value = vault.value(id, version.map(number))?;
    Ok(str::from_utf8(value.expose()).unwrap().to_owned())
}

#[test]
fn a_saved_login_is_there_after_a_new_open() {
    let place = Place::new("saved");
    let mut vault = Vault::create(&place.0).unwrap();
    assert_eq!(vault.list(None, 9, false), Ok((Vec::new(), false)));
    let id = add(&mut vault, "made-up name", "made-up user", MARKER).unwrap();
    for _ in 0..2 {
        let rows = vec![row(id, "made-up name", "made-up user")];
        assert_eq!(vault.list(None, 9, false), Ok((rows, false)));
        assert_eq!(value(&vault, id, None).unwrap(), MARKER);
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
            let id = add(&mut vault, name, "", MARKER).unwrap();
            row(id, name, "")
        })
        .collect();
    rows.sort_by_key(|row| *row.id.as_bytes());
    let last = rows.split_off(2);
    let after = rows[1].id;
    assert_eq!(vault.list(None, 2, false), Ok((rows, true)));
    assert_eq!(vault.list(Some(after), 2, false), Ok((last, false)));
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
        let added = add(&mut vault, &text(name), &text(username), &text(password));
        let expected = if good {
            None
        } else {
            Some(VaultError::Invalid)
        };
        assert_eq!(added.err(), expected, "{name} {username} {password}");
    }
    assert_eq!(vault.list(None, 9, false).unwrap().0.len(), 2);
}

#[test]
fn what_is_not_there_is_not_found() {
    let place = Place::new("missing");
    assert_eq!(Vault::open(&place.0).err(), Some(VaultError::NotFound));
    let mut vault = Vault::create(&place.0).unwrap();
    let id = ItemId::from_bytes([1; 16]).unwrap();
    let first = VersionNumber::FIRST;
    let gone = Some(VaultError::NotFound);
    assert_eq!(value(&vault, id, None).err(), gone);
    assert_eq!(vault.versions(id, None, 9).err(), gone);
    assert_eq!(vault.set_value(id, first, &Value::Generated).err(), gone);
    assert_eq!(vault.edit(id, first, Some("name"), None).err(), gone);
    assert_eq!(vault.delete(id, first).err(), gone);
    assert_eq!(vault.restore(id, first, first).err(), gone);
    assert_eq!(Vault::create(&place.0).err(), Some(VaultError::Exists));
}

#[test]
fn a_value_opens_only_in_its_own_place() {
    let place = Place::new("moved");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = add(&mut vault, "made-up name", "", MARKER).unwrap();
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
    assert_eq!(value(&vault, to, None).err(), Some(VaultError::Damaged));
    assert_eq!(vault.list(None, 9, false), Err(VaultError::Damaged));
    assert!(value(&vault, id, None).is_ok());
}

#[test]
fn two_vaults_have_different_keys_and_no_file_holds_a_password() {
    let places = [Place::new("first"), Place::new("second")];
    let [first, second] = places.each_ref().map(|place| {
        let mut vault = Vault::create(&place.0).unwrap();
        add(&mut vault, "made-up name", "", MARKER).unwrap();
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

#[test]
fn each_change_adds_a_version_and_keeps_the_earlier_ones() {
    let place = Place::new("change");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = add(&mut vault, "old name", "old user", "old value").unwrap();
    let given = secret("new value");
    let second = vault.set_value(id, number(1), &Value::Given(&given));
    assert_eq!(second, Ok(number(2)));
    let third = vault.edit(id, number(2), Some("new name"), None);
    assert_eq!(third, Ok(number(3)));
    assert_eq!(vault.edit(id, number(3), None, Some("")), Ok(number(4)));
    vault.close().unwrap();
    let vault = Vault::open(&place.0).unwrap();
    let mut now = row(id, "new name", "");
    now.version = number(4);
    assert_eq!(vault.list(None, 9, false), Ok((vec![now], false)));
    for (version, expected) in [
        (Some(1), "old value"),
        (Some(2), "new value"),
        (Some(4), "new value"),
        (None, "new value"),
    ] {
        assert_eq!(value(&vault, id, version).unwrap(), expected);
    }
    assert_eq!(value(&vault, id, Some(5)), Err(VaultError::NotFound));
    let (versions, more) = vault.versions(id, Some(number(1)), 2).unwrap();
    let numbers: Vec<_> = versions.iter().map(|(number, _)| number.get()).collect();
    assert_eq!((numbers, more), (vec![2, 3], true));
    // Some day after 2020-09-13.
    assert!(versions.iter().all(|(_, saved)| *saved > 1_600_000_000));
}

#[test]
fn a_deleted_record_is_hidden_until_a_restore() {
    let place = Place::new("delete");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = add(&mut vault, "old name", "old user", "old value").unwrap();
    vault.edit(id, number(1), Some("new name"), None).unwrap();
    assert_eq!(vault.delete(id, number(2)), Ok(()));
    let mut deleted = row(id, "new name", "old user");
    deleted.version = number(2);
    assert_eq!(vault.list(None, 9, false), Ok((Vec::new(), false)));
    assert_eq!(vault.list(None, 9, true), Ok((vec![deleted], false)));
    let hidden = Some(VaultError::NotFound);
    assert_eq!(value(&vault, id, None).err(), hidden);
    assert_eq!(value(&vault, id, Some(1)).err(), hidden);
    assert_eq!(vault.edit(id, number(2), Some("name"), None).err(), hidden);
    assert_eq!(
        vault.set_value(id, number(2), &Value::Generated).err(),
        hidden
    );
    assert_eq!(vault.delete(id, number(2)).err(), hidden);
    assert_eq!(vault.versions(id, None, 9).unwrap().0.len(), 2);
    assert_eq!(vault.restore(id, number(2), number(1)), Ok(number(3)));
    let mut restored = row(id, "old name", "old user");
    restored.version = number(3);
    assert_eq!(vault.list(None, 9, false), Ok((vec![restored], false)));
    assert_eq!(vault.list(None, 9, true), Ok((Vec::new(), false)));
    assert_eq!(value(&vault, id, None).unwrap(), "old value");
}

#[test]
fn a_change_of_another_version_than_the_current_one_saves_nothing() {
    let place = Place::new("conflict");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = add(&mut vault, "made-up name", "", MARKER).unwrap();
    vault.edit(id, number(1), Some("new name"), None).unwrap();
    let conflict = Some(VaultError::Conflict);
    for expected in [1, 3].map(number) {
        let generated = vault.set_value(id, expected, &Value::Generated);
        assert_eq!(generated.err(), conflict);
        assert_eq!(vault.edit(id, expected, None, Some("user")).err(), conflict);
        assert_eq!(vault.restore(id, expected, number(1)).err(), conflict);
        assert_eq!(vault.delete(id, expected).err(), conflict);
    }
    let mut current = row(id, "new name", "");
    current.version = number(2);
    assert_eq!(vault.list(None, 9, false), Ok((vec![current], false)));
}

#[test]
fn an_api_key_has_no_username_and_is_never_generated() {
    let place = Place::new("api-key");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = vault
        .add(&New::ApiKey {
            name: "made-up key",
            value: &secret(MARKER),
        })
        .unwrap();
    let mut key = row(id, "made-up key", "");
    key.kind = RecordKind::ApiKey;
    assert_eq!(vault.list(None, 9, false), Ok((vec![key], false)));
    assert_eq!(value(&vault, id, None).unwrap(), MARKER);
    let first = VersionNumber::FIRST;
    let invalid = Some(VaultError::Invalid);
    assert_eq!(vault.set_value(id, first, &Value::Generated).err(), invalid);
    assert_eq!(vault.edit(id, first, None, Some("user")).err(), invalid);
    assert_eq!(vault.edit(id, first, None, None).err(), invalid);
    let given = secret("new value");
    let second = vault.set_value(id, first, &Value::Given(&given));
    assert_eq!(second, Ok(number(2)));
    assert_eq!(
        vault.edit(id, number(2), Some("new name"), None),
        Ok(number(3))
    );
    assert_eq!(value(&vault, id, None).unwrap(), "new value");
}

#[test]
fn a_login_keeps_its_website_and_takes_only_a_host_name() {
    let place = Place::new("website");
    let mut vault = Vault::create(&place.0).unwrap();
    let mut add = |website| {
        vault.add(&New::Login {
            name: "made-up name",
            username: "",
            website,
            password: Value::Generated,
        })
    };
    assert_eq!(add("https://example.com"), Err(VaultError::BadHost));
    let id = add("example.com").unwrap();
    vault.edit(id, number(1), Some("new name"), None).unwrap();
    let mut login = row(id, "new name", "");
    login.website = "example.com".to_owned();
    login.version = number(2);
    assert_eq!(vault.list(None, 9, false), Ok((vec![login], false)));
}

#[test]
fn a_generated_password_is_saved_and_a_new_one_replaces_it() {
    let place = Place::new("generated");
    let mut vault = Vault::create(&place.0).unwrap();
    let id = add(&mut vault, "made-up name", "", MARKER).unwrap();
    for version in 1..=2 {
        let next = vault.set_value(id, number(version), &Value::Generated);
        assert_eq!(next, Ok(number(version + 1)));
    }
    let [first, second] = [2, 3].map(|version| value(&vault, id, Some(version)).unwrap());
    assert_eq!((first.len(), second.len()), (20, 20));
    assert!(first != second);
    let origins = [1, 2, 3].map(|version| vault.version(id, number(version)).unwrap().origin);
    let generated = Origin::VaultGenerated;
    assert_eq!(origins, [Origin::AgentTyped, generated, generated]);
}

/// `kexatd` hands the vault to the thread that owns it.
#[test]
fn a_vault_can_go_to_another_thread() {
    fn send<T: Send>() {}
    send::<Vault>();
}

/// The folder of the vault that [`child_saves_until_it_is_killed`] fills.
const CHILD_FOLDER: &str = "KEXAT_TEST_SAVE_FOLDER";

/// The work of the child: it says so after each saved record. In a normal run of the tests it does
/// nothing.
#[test]
fn child_saves_until_it_is_killed() {
    let Some(folder) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let mut vault = Vault::open(Path::new(&folder)).unwrap();
    let mut out = io::stdout().lock();
    // The end of the numbers stops a child whose parent is gone.
    for number in 0..5000 {
        add(&mut vault, &format!("record-{number}"), "", MARKER).unwrap();
        writeln!(out, "\nsaved record-{number}").unwrap();
    }
}

/// It shows what a killed process leaves, not what a Mac without power leaves.
#[test]
fn a_process_killed_while_it_saves_loses_no_saved_record() {
    for round in 0..20_u64 {
        let place = Place::new(&format!("killed-{round}"));
        Vault::create(&place.0).unwrap().close().unwrap();
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "vault::tests::child_saves_until_it_is_killed"])
            .env(CHILD_FOLDER, &place.0)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| line.strip_prefix("saved ").map(str::to_owned));
        let mut saved: BTreeSet<String> = lines.by_ref().take(3).collect();
        // Another moment of a save in each round.
        thread::sleep(Duration::from_micros(round * 150));
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        saved.extend(lines);
        assert!(saved.len() >= 3);

        let mut vault = Vault::open(&place.0).unwrap();
        let (rows, more) = vault.list(None, 10_000, false).unwrap();
        assert!(!more);
        for row in &rows {
            assert_eq!(value(&vault, row.id, None).unwrap(), MARKER);
        }
        let found: BTreeSet<String> = rows.into_iter().map(|row| row.name).collect();
        assert!(found.is_superset(&saved));
        // The last save may have ended before the child could say so.
        assert!(found.len() <= saved.len() + 1);
        add(&mut vault, "made-up name", "", MARKER).unwrap();
    }
}
