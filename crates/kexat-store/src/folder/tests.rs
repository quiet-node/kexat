use std::{
    cell::Cell,
    env,
    fs::Permissions,
    os::unix::fs::{PermissionsExt, symlink},
    panic,
    path::PathBuf,
    process::{self, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

use kexat_types::{ItemId, KeyEpoch, RecordKind, VersionId};

use super::*;
use crate::tables::{CreatedBy, NewRecord, Origin, tests::save_in_log};

// Made-up values.
const MASTER_KEY: &[u8; 32] = b"made-up master key for the tests";
const MARKER: &str = "made-up marker that no file may hold in the clear";

const GENERATION: &str = "data/g1";
const KEY_FILE_PATH: &str = "data/g1/vault.key";
const DATABASE_PATH: &str = "data/g1/vault.db";
const CURRENT_PATH: &str = "data/CURRENT";
const LOG_PATH: &str = "data/g1/vault.db-wal";

/// A folder of one test, which goes when the test ends.
struct Place(PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let name = format!("kexat-folder-{}-{test}", process::id());
        let path = env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn with_vault(test: &str) -> Self {
        let place = Self::new(test);
        create_vault(&place.0).unwrap().store.close().unwrap();
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// What an open says: `None` for a whole vault, whose content is compared.
    fn refusal(&self) -> Option<StoreError> {
        match open(&self.0, derive) {
            Ok(opened) => {
                assert!(opened.master_key.expose() == MASTER_KEY);
                assert_eq!(opened.store.vault(), Ok(vault()));
                None
            }
            Err(error) => Some(error),
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn vault() -> VaultRow {
    VaultRow {
        vault_id: VaultId::from_bytes([0x11; 16]).unwrap(),
        key_epoch: KeyEpoch::FIRST,
    }
}

fn master_key() -> SecretBuf {
    let mut key = SecretBuf::new(MASTER_KEY.len()).unwrap();
    key.expose_mut().copy_from_slice(MASTER_KEY);
    key
}

/// Stands in for the real derivation: another master key or vault id gives another key.
fn derive(master_key: &SecretBuf, vault_id: VaultId) -> Result<SecretBuf, StoreError> {
    let mut key = derive_without_id(master_key, vault_id)?;
    let id = vault_id.as_bytes().iter().cycle();
    for (place, byte) in key.expose_mut().iter_mut().zip(id) {
        *place ^= byte;
    }
    Ok(key)
}

/// A derivation that does not notice another vault id, so that only the comparison can.
fn derive_without_id(master_key: &SecretBuf, _: VaultId) -> Result<SecretBuf, StoreError> {
    let mut key = SecretBuf::new(MASTER_KEY.len()).unwrap();
    for (place, byte) in key.expose_mut().iter_mut().zip(master_key.expose()) {
        *place = byte ^ 0x5a;
    }
    Ok(key)
}

fn create_vault(folder: &Path) -> Result<OpenVault, StoreError> {
    create(folder, vault(), &master_key(), derive)
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// Changes one byte of a file in place.
fn flip(path: &Path, position: usize) {
    let mut bytes = fs::read(path).unwrap();
    bytes[position] ^= 1;
    fs::write(path, bytes).unwrap();
}

#[test]
fn a_new_vault_is_open_and_opens_again() {
    let place = Place::new("new");
    let opened = create_vault(&place.0).unwrap();
    assert!(opened.master_key.expose() == MASTER_KEY);
    assert_eq!(opened.store.vault(), Ok(vault()));
    opened.store.close().unwrap();
    assert_eq!(fs::read(place.path(CURRENT_PATH)).unwrap(), b"g1");
    assert!(!place.path("data/CURRENT.tmp").exists());
    assert!(!place.path("data.new").exists());
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_second_create_changes_nothing() {
    let place = Place::with_vault("second");
    assert_eq!(create_vault(&place.0).err(), Some(StoreError::Exists));
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_create_refuses_whatever_is_at_data() {
    let place = Place::new("taken");
    fs::write(place.path("data"), "made-up content").unwrap();
    assert_eq!(create_vault(&place.0).err(), Some(StoreError::Exists));
    fs::remove_file(place.path("data")).unwrap();
    symlink(place.path("elsewhere"), place.path("data")).unwrap();
    assert_eq!(create_vault(&place.0).err(), Some(StoreError::Exists));
    assert!(!place.path("elsewhere").exists());
    fs::remove_file(place.path("data")).unwrap();
    // A rename would replace an empty folder.
    fs::create_dir(place.path("data")).unwrap();
    assert_eq!(create_vault(&place.0).err(), Some(StoreError::Exists));
    assert_eq!(fs::read_dir(place.path("data")).unwrap().count(), 0);
    assert!(!place.path("data.new").exists());
}

/// A folder with every name that a setup can leave in `data.new`.
fn with_leftover(test: &str) -> Place {
    let place = Place::new(test);
    for folder in ["data.new", "data.new/g1"] {
        fs::create_dir(place.path(folder)).unwrap();
        set_mode(&place.path(folder), 0o700);
    }
    for file in [
        "CURRENT",
        "CURRENT.tmp",
        "g1/vault.key",
        "g1/vault.db",
        "g1/vault.db-journal",
        "g1/vault.db-wal",
        "g1/vault.db-shm",
    ] {
        fs::write(place.path("data.new").join(file), "made-up content").unwrap();
    }
    place
}

#[test]
fn a_create_removes_what_a_setup_left() {
    let place = with_leftover("leftover");
    assert_eq!(place.refusal(), Some(StoreError::NotFound));
    create_vault(&place.0).unwrap().store.close().unwrap();
    assert!(!place.path("data.new").exists());
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_create_removes_an_empty_folder_that_failed_its_check() {
    for folder in ["data.new", "data.new/g1"] {
        let place = Place::new("failed-check");
        for made in ["data.new", folder] {
            let _ = DirBuilder::new().mode(0o700).create(place.path(made));
        }
        set_mode(&place.path(folder), 0o755);
        create_vault(&place.0).unwrap().store.close().unwrap();
        assert_eq!(place.refusal(), None, "{folder}");
    }
}

/// The parent hands down what the check of a new folder refuses: the setgid bit on Linux, an access
/// list on macOS.
#[test]
fn a_create_works_when_the_cause_of_a_refusal_is_gone() {
    let place = Place::new("cause-gone");
    let chmod = |argument: &[&str]| {
        let status = Command::new("/bin/chmod")
            .args(argument)
            .arg(&place.0)
            .status();
        assert!(status.unwrap().success());
    };
    let macos = cfg!(target_os = "macos");
    if macos {
        chmod(&["+a", "everyone allow list,directory_inherit"]);
    } else {
        chmod(&["g+s"]);
    }
    assert_eq!(create_vault(&place.0).err(), Some(StoreError::NotPrivate));
    assert!(!place.path("data").exists());
    chmod(&[if macos { "-N" } else { "g-s" }]);
    create_vault(&place.0).unwrap().store.close().unwrap();
    assert_eq!(place.refusal(), None);
}

/// As with an end of the process, but the program goes on, so that every open file and the database are
/// closed on the way out.
#[test]
fn an_error_after_any_step_leaves_no_vault_or_a_whole_one() {
    for last in 1..=40 {
        let place = Place::new(&format!("error-{last}"));
        FAILING_STEP.set(last);
        let created =
            panic::catch_unwind(|| create_vault(&place.0).and_then(|vault| vault.store.close()));
        let steps_left = FAILING_STEP.replace(0);
        if place.path("data").exists() {
            assert_eq!(place.refusal(), None, "{last}");
        } else {
            create_vault(&place.0).unwrap().store.close().unwrap();
        }
        if steps_left > 0 {
            assert!(matches!(created, Ok(Ok(()))));
            assert!(last > 10);
            return;
        }
        assert!(created.is_err(), "{last}");
    }
    panic!("create has more steps than this test tries");
}

#[test]
fn a_create_leaves_what_no_setup_left() {
    let refused = |place: &Place| {
        assert_eq!(create_vault(&place.0).err(), Some(StoreError::Storage));
        assert!(!place.path("data").exists());
    };
    for stranger in ["data.new/other", "data.new/g1/other"] {
        let place = with_leftover("stranger");
        fs::write(place.path(stranger), "made-up content").unwrap();
        refused(&place);
        for file in [stranger, "data.new/CURRENT", "data.new/g1/vault.key"] {
            assert!(place.path(file).exists(), "{file}");
        }
    }
    for folder in ["data.new", "data.new/g1"] {
        let place = with_leftover("open-to-others");
        set_mode(&place.path(folder), 0o755);
        refused(&place);
        assert!(place.path("data.new/g1/vault.key").exists());
    }
    let place = with_leftover("link");
    fs::rename(place.path("data.new"), place.path("elsewhere")).unwrap();
    symlink(place.path("elsewhere"), place.path("data.new")).unwrap();
    refused(&place);
    assert!(place.path("elsewhere/g1/vault.key").exists());
}

#[test]
fn a_master_key_of_another_length_writes_nothing() {
    let place = Place::new("length");
    for length in [31, 33] {
        let key = SecretBuf::new(length).unwrap();
        let refused = create(&place.0, vault(), &key, derive).err();
        assert_eq!(refused, Some(StoreError::Storage));
        assert!(!place.path("data").exists());
        assert!(!place.path("data.new").exists());
    }
}

#[test]
fn a_new_file_never_replaces_one() {
    let place = Place::new("file");
    let path = place.path("file");
    assert_eq!(new_file(&path), Ok(()));
    assert!(open_private(&path, PrivateKind::File).is_ok());
    assert_eq!(fs::read(&path).unwrap(), b"");
    fs::write(&path, "made-up content").unwrap();
    assert_eq!(new_file(&path), Err(StoreError::Exists));
    assert_eq!(fs::read(&path).unwrap(), b"made-up content");
}

#[test]
fn a_key_file_that_changed_on_the_disk_ends_the_create() {
    // A byte of the vault id and one of the master key.
    for position in [9, 56] {
        let place = Place::new(&format!("changed-{position}"));
        let calls = Cell::new(0);
        let changing = |master_key: &SecretBuf, vault_id: VaultId| {
            // The first call comes after the write of the key file and before it is read back.
            if calls.replace(1) == 0 {
                flip(&place.path("data.new/g1/vault.key"), position);
            }
            derive(master_key, vault_id)
        };
        let refused = create(&place.0, vault(), &master_key(), changing).err();
        // The derived key then differs too, and the database does not open.
        assert_eq!(refused, Some(StoreError::Damaged), "{position}");
        assert!(!place.path("data.new/CURRENT").exists());
        assert!(!place.path("data.new/CURRENT.tmp").exists());
        assert_eq!(place.refusal(), Some(StoreError::NotFound));
    }
}

#[test]
fn an_error_of_the_derivation_ends_create_and_open() {
    let failing = |_: &SecretBuf, _: VaultId| Err(StoreError::NotStarted);
    let place = Place::new("derive");
    let refused = create(&place.0, vault(), &master_key(), failing).err();
    assert_eq!(refused, Some(StoreError::NotStarted));
    assert_eq!(place.refusal(), Some(StoreError::NotFound));

    let place = Place::with_vault("derive-open");
    assert_eq!(open(&place.0, failing).err(), Some(StoreError::NotStarted));
}

#[test]
fn every_entry_with_another_mode_is_refused() {
    let place = Place::with_vault("modes");
    for (name, good, wrong, refusal) in [
        ("data", 0o700, 0o755, StoreError::DataMissing(0)),
        (GENERATION, 0o700, 0o750, StoreError::DataMissing(0)),
        (CURRENT_PATH, 0o600, 0o644, StoreError::DataMissing(0)),
        (DATABASE_PATH, 0o600, 0o644, StoreError::DataMissing(0)),
        (KEY_FILE_PATH, 0o600, 0o640, StoreError::DataMissing(4)),
    ] {
        let path = place.path(name);
        set_mode(&path, wrong);
        assert_eq!(place.refusal(), Some(refusal), "{name}");
        set_mode(&path, good);
        assert_eq!(place.refusal(), None, "{name}");
    }
}

#[test]
fn every_entry_that_is_a_link_is_refused() {
    let place = Place::with_vault("links");
    let elsewhere = place.path("elsewhere");
    for (name, refusal) in [
        ("data", StoreError::DataMissing(0)),
        (GENERATION, StoreError::DataMissing(0)),
        (CURRENT_PATH, StoreError::DataMissing(0)),
        (DATABASE_PATH, StoreError::DataMissing(0)),
        (KEY_FILE_PATH, StoreError::DataMissing(1)),
    ] {
        let path = place.path(name);
        fs::rename(&path, &elsewhere).unwrap();
        symlink(&elsewhere, &path).unwrap();
        assert_eq!(place.refusal(), Some(refusal), "{name}");
        fs::remove_file(&path).unwrap();
        fs::rename(&elsewhere, &path).unwrap();
        assert_eq!(place.refusal(), None, "{name}");
    }
}

#[test]
fn a_key_file_of_another_kind_or_with_two_names_is_refused() {
    let place = Place::with_vault("key-file");
    let path = place.path(KEY_FILE_PATH);
    let second = place.path("second");
    fs::hard_link(&path, &second).unwrap();
    assert_eq!(place.refusal(), Some(StoreError::DataMissing(5)));
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(place.refusal(), Some(StoreError::DataMissing(2)));
}

/// On a Mac the folder for temporary files is behind one, and a home folder can be.
#[test]
fn a_link_above_the_vault_is_followed() {
    let place = Place::new("linked");
    let [real, link] = ["real", "link"].map(|name| place.path(name));
    assert_eq!(open(&link, derive).err(), Some(StoreError::NotFound));
    fs::create_dir_all(real.join("home")).unwrap();
    symlink(&real, &link).unwrap();
    for folder in [link.clone(), link.join("home")] {
        create_vault(&folder).unwrap().store.close().unwrap();
        open(&folder, derive).unwrap().store.close().unwrap();
    }
    open(&real, derive).unwrap().store.close().unwrap();
}

#[test]
fn only_a_missing_data_folder_means_no_vault() {
    let place = Place::new("none");
    assert_eq!(place.refusal(), Some(StoreError::NotFound));
    create_vault(&place.0).unwrap().store.close().unwrap();
    for name in [DATABASE_PATH, KEY_FILE_PATH, GENERATION, CURRENT_PATH] {
        let path = place.path(name);
        fs::rename(&path, place.path("elsewhere")).unwrap();
        let refusal = place.refusal();
        assert_eq!(refusal, Some(StoreError::DataMissing(0)), "{name}");
        // The open made nothing in its place.
        assert!(!path.exists());
        fs::rename(place.path("elsewhere"), &path).unwrap();
        assert_eq!(place.refusal(), None, "{name}");
    }
}

#[test]
fn a_current_that_names_no_generation_of_the_vault_is_missing_data() {
    let place = Place::with_vault("current");
    for content in [
        "",
        "g",
        "g1\n",
        "g2",
        "../g1",
        "g18446744073709551615",
        "g100000000000000000000",
        "g1000000000000000000000000000",
    ] {
        fs::write(place.path(CURRENT_PATH), content).unwrap();
        let refusal = place.refusal();
        assert_eq!(refusal, Some(StoreError::DataMissing(0)), "{content:?}");
    }
    fs::write(place.path(CURRENT_PATH), "g1").unwrap();
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_key_file_with_other_bytes_is_refused_by_the_number_of_its_check() {
    let place = Place::with_vault("bytes");
    let path = place.path(KEY_FILE_PATH);
    let good = fs::read(&path).unwrap();
    assert_eq!(good.len(), 57);
    let mut longer = good.clone();
    longer.push(0);
    let mut without_id = good.clone();
    without_id[9..25].fill(0);
    let changed = |position: usize| {
        let mut bytes = good.clone();
        bytes[position] ^= 1;
        bytes
    };
    for (content, detail) in [
        (Vec::new(), 7),
        (good[..8].to_vec(), 7),
        (changed(0), 8),
        (changed(8), 9),
        (good[..56].to_vec(), 10),
        (longer, 10),
        (without_id, 11),
    ] {
        fs::write(&path, content).unwrap();
        assert_eq!(place.refusal(), Some(StoreError::DataMissing(detail)));
    }
}

#[test]
fn the_key_file_of_another_vault_does_not_open_the_database() {
    let place = Place::new("other");
    let created = create(&place.0, vault(), &master_key(), derive_without_id);
    created.unwrap().store.close().unwrap();
    assert!(open(&place.0, derive_without_id).is_ok());

    // The same master key under another vault id: the database opens, and the ids differ.
    flip(&place.path(KEY_FILE_PATH), 9);
    let refused = open(&place.0, derive_without_id).err();
    assert_eq!(refused, Some(StoreError::DataMissing(12)));
    flip(&place.path(KEY_FILE_PATH), 9);

    // Another master key under the same vault id.
    flip(&place.path(KEY_FILE_PATH), 56);
    let refused = open(&place.0, derive_without_id).err();
    assert_eq!(refused, Some(StoreError::Damaged));
}

/// A made-up record that holds the marker.
fn marked_record() -> NewRecord<'static> {
    NewRecord {
        item_id: ItemId::from_bytes([0x22; 16]).unwrap(),
        version_id: VersionId::from_bytes([0x33; 16]).unwrap(),
        kind: RecordKind::ApiKey,
        name: MARKER,
        created_by: CreatedBy::Owner,
        place_host: None,
        created_at: 0,
        origin: Origin::Owner,
        key_epoch: KeyEpoch::FIRST,
        sealed: MARKER.as_bytes(),
    }
}

/// The files of a vault, as a refusal has to leave them. `vault.db-shm` is left out: SQLite writes
/// that index of the log anew at each open, and it holds nothing that is not in the log.
const FILES: [&str; 4] = [CURRENT_PATH, KEY_FILE_PATH, DATABASE_PATH, LOG_PATH];

/// The newest save is in the log, as after a kill. A refusal at the last check, when the database is
/// open already, leaves every byte.
#[test]
fn a_refused_vault_keeps_its_files_and_its_newest_save() {
    let place = Place::new("refused");
    let opened = create(&place.0, vault(), &master_key(), derive_without_id).unwrap();
    save_in_log(&opened.store, 1, MARKER);
    drop(opened);
    flip(&place.path(KEY_FILE_PATH), 9);
    let before = FILES.map(|file| fs::read(place.path(file)).unwrap());
    assert!(before.iter().all(|content| !content.is_empty()));

    let refused = open(&place.0, derive_without_id).err();
    assert_eq!(refused, Some(StoreError::DataMissing(12)));
    assert!(before == FILES.map(|file| fs::read(place.path(file)).unwrap()));

    flip(&place.path(KEY_FILE_PATH), 9);
    let opened = open(&place.0, derive_without_id).unwrap();
    let (saved, _) = opened.store.list(None, 9, false).unwrap();
    assert_eq!(saved.len(), 1);
    // An accepted vault has the save in its database at once.
    assert!(fs::read(place.path(LOG_PATH)).unwrap().is_empty());
}

#[test]
fn the_master_key_is_in_the_key_file_only_and_a_marker_in_no_file() {
    let place = Place::new("clear");
    let mut opened = create_vault(&place.0).unwrap();
    opened.store.add(&marked_record()).unwrap();
    // Once with a record in the write-ahead log, and once with all in the database.
    save_in_log(&opened.store, 9, MARKER);
    assert!(!fs::read(place.path(LOG_PATH)).unwrap().is_empty());
    only_the_key_file_holds_the_master_key(&place);
    opened.store.close().unwrap();
    only_the_key_file_holds_the_master_key(&place);
}

fn only_the_key_file_holds_the_master_key(place: &Place) {
    let database_key = derive(&master_key(), vault().vault_id).unwrap();
    let mut with_master_key = Vec::new();
    for folder in ["data", GENERATION] {
        for entry in fs::read_dir(place.path(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            assert!(!holds(&bytes, MARKER.as_bytes()), "{path:?}");
            assert!(!holds(&bytes, database_key.expose()), "{path:?}");
            if holds(&bytes, MASTER_KEY) {
                with_master_key.push(path);
            }
        }
    }
    assert_eq!(with_master_key, [place.path(KEY_FILE_PATH)]);
}

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

// A child process, which is this test program again, ends itself after one step of `create`.
const CHILD_FOLDER: &str = "KEXAT_TEST_CHILD_FOLDER";
const CHILD_LAST_STEP: &str = "KEXAT_TEST_CHILD_LAST_STEP";
const CHILD_ENDED: i32 = 77;

thread_local! {
    /// The step of this thread that fails, counted down to 0, which means none.
    static FAILING_STEP: Cell<usize> = const { Cell::new(0) };
}

/// Ends the process after the step that the environment names. Only a child has such a variable. A test
/// in the same process lets a step fail with a panic, which leaves `create` as an error does.
pub(super) fn step() {
    if let Some(left) = FAILING_STEP.get().checked_sub(1) {
        FAILING_STEP.set(left);
        assert!(left > 0, "the step that this test lets fail");
    }
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    if let Ok(last) = env::var(CHILD_LAST_STEP)
        && NEXT.fetch_add(1, Ordering::Relaxed).to_string() == last
    {
        process::exit(CHILD_ENDED);
    }
}

/// The work of the child. In a normal run of the tests it does nothing.
#[test]
fn child_creates_a_vault() {
    if let Some(folder) = env::var_os(CHILD_FOLDER) {
        create_vault(Path::new(&folder)).unwrap();
    }
}

#[test]
fn an_end_after_any_step_leaves_no_vault_or_a_whole_one() {
    let mut refusals: Vec<Option<StoreError>> = Vec::new();
    for last in 1..=40 {
        let place = Place::new(&format!("step-{last}"));
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "folder::tests::child_creates_a_vault"])
            .env(CHILD_FOLDER, &place.0)
            .env(CHILD_LAST_STEP, last.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        let refusal = place.refusal();
        // Without a vault the next setup works at once.
        if refusal.is_some() {
            create_vault(&place.0).unwrap().store.close().unwrap();
            assert_eq!(place.refusal(), None, "{last}");
        }
        if status.success() {
            // `create` has fewer steps than `last`, so every step had its turn.
            assert_eq!(refusal, None);
            let ended = refusals.iter().filter(|refusal| refusal.is_some()).count();
            let (before, after) = refusals.split_at(ended);
            let no_vault = Some(StoreError::NotFound);
            assert!(before.iter().all(|r| *r == no_vault), "{before:?}");
            assert!(after.iter().all(Option::is_none), "{after:?}");
            assert!(before.len() > 10 && !after.is_empty());
            return;
        }
        assert_eq!(status.code(), Some(CHILD_ENDED), "{last}");
        refusals.push(refusal);
    }
    panic!("create has more steps than this test tries");
}
