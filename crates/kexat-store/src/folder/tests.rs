use std::{
    cell::RefCell,
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::Permissions,
    os::unix::{
        ffi::OsStringExt,
        fs::{PermissionsExt, symlink},
    },
    panic,
    process::{self, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use super::*;
use crate::tables::tests::save_in_log;

/// The write-ahead log of SQLite, which holds a change until it is in the database file.
const LOG: &str = "vault.db-wal";
/// The index of the log. SQLite writes it anew at each open.
const INDEX: &str = "vault.db-shm";

/// A folder of one test, which goes when the test ends. The vault of the test is `vault` in it.
struct Place(PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let name = format!("kexat-folder-{}-{test}", process::id());
        // On a Mac this folder is behind a link, and SQLite refuses that. `Database` gets such a path
        // from some tests, without the step that `create` and `open` take against it.
        let path = env::temp_dir().canonicalize().unwrap().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn with_vault(test: &str) -> Self {
        let place = Self::new(test);
        create(&place.vault()).unwrap();
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn vault(&self) -> PathBuf {
        self.path("vault")
    }

    /// The folder in which a setup builds the vault.
    fn setup(&self) -> PathBuf {
        self.path("vault.new")
    }

    /// What an open says: `None` for a whole vault, which is closed again.
    fn refusal(&self) -> Option<StoreError> {
        open(&self.vault())
            .map(|opened| opened.store.close().unwrap())
            .err()
    }

    /// An open is refused with this error and leaves every byte of the vault.
    #[track_caller]
    fn refuses(&self, error: StoreError, case: &str) {
        let before = content(&self.vault());
        assert_eq!(self.refusal(), Some(error), "{case}");
        assert!(content(&self.vault()) == before, "{case}");
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The names in a folder, each with the bytes of the file or the target of the link. The index of the
/// log and a log without a byte are left out: an open makes both, and they hold nothing of the vault.
fn content(folder: &Path) -> BTreeMap<OsString, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let (name, path) = (entry.file_name(), entry.path());
        let kind = entry.file_type().unwrap();
        let bytes = if kind.is_symlink() {
            fs::read_link(&path).unwrap().into_os_string().into_vec()
        } else if kind.is_dir() {
            Vec::new()
        } else {
            fs::read(&path).unwrap()
        };
        if name != INDEX && (name != LOG || !bytes.is_empty()) {
            found.insert(name, bytes);
        }
    }
    found
}

fn mode(path: &Path) -> u32 {
    path.symlink_metadata().unwrap().permissions().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

fn chmod(path: &Path, arguments: &[&str]) {
    let status = Command::new("/bin/chmod")
        .args(arguments)
        .arg(path)
        .status();
    assert!(status.unwrap().success());
}

/// Changes one byte of a file in place.
fn flip(path: &Path, position: usize) {
    let mut bytes = fs::read(path).unwrap();
    bytes[position] ^= 1;
    fs::write(path, bytes).unwrap();
}

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[test]
fn a_new_vault_opens_with_the_id_and_the_key_of_its_key_file() {
    let place = Place::with_vault("new");
    let key_file = fs::read(place.vault().join(KEY_FILE)).unwrap();
    assert_eq!(key_file.len(), KEY_FILE_LENGTH);
    for _ in 0..2 {
        let opened = open(&place.vault()).unwrap();
        let vault = opened.store.vault().unwrap();
        assert_eq!(vault.vault_id.as_bytes()[..], key_file[9..25]);
        assert_eq!(vault.key_epoch, KeyEpoch::FIRST);
        assert!(opened.master_key.expose() == &key_file[25..]);
        opened.store.close().unwrap();
    }
}

#[test]
fn each_vault_has_its_own_id_and_key() {
    let [one, two] = ["first", "second"].map(|test| {
        let place = Place::with_vault(test);
        fs::read(place.vault().join(KEY_FILE)).unwrap()
    });
    assert!(one[9..25] != two[9..25]);
    assert!(one[25..] != two[25..]);
}

#[test]
fn a_vault_is_a_private_folder_with_two_private_files() {
    let place = Place::with_vault("private");
    assert!(content(&place.0).keys().eq(["vault"]));
    let names: Vec<_> = content(&place.vault()).into_keys().collect();
    assert_eq!(names, [DATABASE, KEY_FILE]);

    // SQLite keeps its own files beside the database as long as it is open.
    let opened = open(&place.vault()).unwrap();
    assert_eq!(mode(&place.vault()), 0o700);
    let modes: Vec<_> = fs::read_dir(place.vault())
        .unwrap()
        .map(|entry| mode(&entry.unwrap().path()))
        .collect();
    assert_eq!(modes, [0o600; 4]);
    opened.store.close().unwrap();
}

/// Whatever has the name of the vault stays as it is, byte by byte.
#[test]
fn a_create_refuses_whatever_has_the_name() {
    let place = Place::new("taken");
    let vault = place.vault();
    let refused = |case: &str| {
        let look = || {
            let inside = vault.is_dir().then(|| content(&vault));
            (content(&place.0), inside)
        };
        let before = look();
        assert_eq!(create(&vault), Err(StoreError::Exists), "{case}");
        assert!(look() == before, "{case}");
    };
    // A rename would replace an empty folder.
    fs::create_dir(&vault).unwrap();
    refused("an empty folder");
    fs::remove_dir(&vault).unwrap();

    fs::write(&vault, "made-up content").unwrap();
    refused("a file");
    fs::remove_file(&vault).unwrap();

    symlink(place.path("elsewhere"), &vault).unwrap();
    refused("a link to nothing");
    fs::create_dir(place.path("elsewhere")).unwrap();
    refused("a link to a folder");
    fs::remove_file(&vault).unwrap();

    create(&vault).unwrap();
    refused("a vault");
    assert_eq!(place.refusal(), None);
}

/// A rename would replace the empty folder, so `create` has to look again before it.
#[test]
fn a_create_leaves_an_entry_that_appears_meanwhile() {
    for is_folder in [true, false] {
        let place = Place::new(&format!("appears-{is_folder}"));
        let vault = place.vault();
        let created = create_with(&place, move || {
            // The call after the first step makes the entry, and the later ones find it there.
            let _ = if is_folder {
                fs::create_dir(&vault)
            } else {
                File::create_new(&vault).map(drop)
            };
        });
        assert_eq!(created.unwrap(), Err(StoreError::Exists));
        let vault = place.vault();
        assert_eq!(vault.is_dir(), is_folder);
        if is_folder {
            assert!(content(&vault).is_empty());
            fs::remove_dir(&vault).unwrap();
        } else {
            assert!(fs::read(&vault).unwrap().is_empty());
            fs::remove_file(&vault).unwrap();
        }
        create(&vault).unwrap();
        assert_eq!(place.refusal(), None);
    }
}

/// A place with every name that a setup can leave in its folder.
fn with_leftover(test: &str) -> Place {
    let place = Place::new(test);
    fs::create_dir(place.setup()).unwrap();
    set_mode(&place.setup(), 0o700);
    for name in [KEY_FILE, DATABASE].into_iter().chain(SQLITE_FILES) {
        let path = place.setup().join(name);
        fs::write(&path, "made-up content").unwrap();
        set_mode(&path, 0o600);
    }
    place
}

#[test]
fn a_create_removes_what_a_setup_left() {
    let place = with_leftover("leftover");
    assert_eq!(place.refusal(), Some(StoreError::NotFound));
    create(&place.vault()).unwrap();
    assert!(!place.setup().exists());
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_create_removes_an_empty_folder_that_failed_its_check() {
    let place = Place::new("failed-check");
    fs::create_dir(place.setup()).unwrap();
    set_mode(&place.setup(), 0o755);
    create(&place.vault()).unwrap();
    assert_eq!(place.refusal(), None);
}

/// Each case changes one thing in a leftover that would otherwise go.
#[test]
fn a_create_leaves_what_no_setup_left() {
    let cases: [(&str, fn(&Place)); 7] = [
        ("an unknown file", |place| {
            fs::write(place.setup().join("other"), "made-up content").unwrap();
        }),
        ("a file with another mode", |place| {
            set_mode(&place.setup().join(KEY_FILE), 0o644);
        }),
        ("a link with a known name", |place| {
            let path = place.setup().join(LOG);
            fs::rename(&path, place.path("elsewhere")).unwrap();
            symlink(place.path("elsewhere"), &path).unwrap();
        }),
        ("a folder with a known name", |place| {
            let path = place.setup().join(LOG);
            fs::remove_file(&path).unwrap();
            fs::create_dir(&path).unwrap();
        }),
        ("a file with two names", |place| {
            fs::hard_link(place.setup().join(KEY_FILE), place.path("second")).unwrap();
        }),
        ("a folder with another mode", |place| {
            set_mode(&place.setup(), 0o755);
        }),
        ("a link to a folder", |place| {
            fs::rename(place.setup(), place.path("elsewhere")).unwrap();
            symlink(place.path("elsewhere"), place.setup()).unwrap();
        }),
    ];
    for (case, change) in cases {
        let place = with_leftover("stranger");
        change(&place);
        let look = || (content(&place.0), content(&place.setup()));
        let before = look();
        assert_eq!(create(&place.vault()), Err(StoreError::Storage), "{case}");
        assert!(look() == before, "{case}");
    }
    let place = Place::new("no-folder");
    fs::write(place.setup(), "made-up content").unwrap();
    assert_eq!(create(&place.vault()), Err(StoreError::Storage));
    assert_eq!(fs::read(place.setup()).unwrap(), b"made-up content");
}

/// The parent hands down what the check of a new folder refuses: the setgid bit on Linux, an access
/// list on macOS.
#[test]
fn a_create_works_when_the_cause_of_a_refusal_is_gone() {
    let place = Place::new("cause-gone");
    let macos = cfg!(target_os = "macos");
    if macos {
        chmod(&place.0, &["+a", "everyone allow list,directory_inherit"]);
    } else {
        chmod(&place.0, &["g+s"]);
    }
    assert_eq!(create(&place.vault()), Err(StoreError::NotPrivate));
    assert!(!place.vault().exists());
    chmod(&place.0, &[if macos { "-N" } else { "g-s" }]);
    create(&place.vault()).unwrap();
    assert_eq!(place.refusal(), None);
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

/// The key in memory is right, so only the open from the disk can notice it.
#[test]
fn a_key_file_that_changed_on_the_disk_ends_the_create() {
    // A byte of the vault id and one of the master key.
    for position in [9, 56] {
        let place = Place::new(&format!("changed-{position}"));
        let key_file = place.setup().join(KEY_FILE);
        let database = place.setup().join(DATABASE);
        let mut is_changed = false;
        let created = create_with(&place, move || {
            if !is_changed && database.exists() {
                flip(&key_file, position);
                is_changed = true;
            }
        });
        // The derived key then differs too, and the database does not open.
        assert_eq!(created.unwrap(), Err(StoreError::Damaged), "{position}");
        assert_eq!(place.refusal(), Some(StoreError::NotFound));
        create(&place.vault()).unwrap();
        assert_eq!(place.refusal(), None);
    }
}

#[test]
fn only_an_absolute_path_with_a_name_is_taken() {
    for folder in ["kexat-made-up-vault", "", "/", "/.."] {
        let folder = Path::new(folder);
        assert_eq!(create(folder), Err(StoreError::Storage));
        assert_eq!(open(folder).err(), Some(StoreError::Storage));
    }
    assert!(!Path::new("kexat-made-up-vault").exists());
    assert!(!Path::new("kexat-made-up-vault.new").exists());
}

/// On a Mac the folder for temporary files is behind one, and a home folder can be.
#[test]
fn a_link_above_the_vault_is_followed() {
    let place = Place::new("linked");
    let [real, link] = ["real", "link"].map(|name| place.path(name));
    assert_eq!(open(&link.join("vault")).err(), Some(StoreError::NotFound));
    assert_eq!(create(&link.join("vault")), Err(StoreError::Storage));
    fs::create_dir_all(real.join("home")).unwrap();
    symlink(&real, &link).unwrap();
    for parent in ["", "home"] {
        create(&link.join(parent).join("vault")).unwrap();
        for above in [&link, &real] {
            let opened = open(&above.join(parent).join("vault")).unwrap();
            opened.store.close().unwrap();
        }
    }
}

/// The system follows a link when a slash comes after it, also where it is told not to.
#[test]
fn a_linked_vault_folder_is_refused_with_a_slash_at_its_end_too() {
    let place = Place::new("slash");
    let real = place.path("real");
    create(&real).unwrap();
    symlink(&real, place.vault()).unwrap();
    let before = content(&real);
    for end in ["", "/", "//", "/."] {
        let mut link = place.vault().into_os_string();
        link.push(end);
        let link = Path::new(&link);
        let refused = open(link).err();
        assert_eq!(refused, Some(StoreError::NotPrivate), "{end:?}");
        assert_eq!(create(link), Err(StoreError::Exists), "{end:?}");
    }
    assert!(content(&real) == before);
    assert!(!place.setup().exists());
    // At the end of the path of a real folder it changes nothing.
    open(&real.join("")).unwrap().store.close().unwrap();
}

#[test]
fn only_a_missing_folder_means_no_vault() {
    let place = Place::new("none");
    assert_eq!(place.refusal(), Some(StoreError::NotFound));
    fs::create_dir(place.vault()).unwrap();
    set_mode(&place.vault(), 0o700);
    place.refuses(StoreError::DataMissing(0), "an empty folder");
    fs::remove_dir(place.vault()).unwrap();

    create(&place.vault()).unwrap();
    for name in [KEY_FILE, DATABASE] {
        let path = place.vault().join(name);
        fs::rename(&path, place.path("elsewhere")).unwrap();
        // The comparison of the names shows that the open made nothing in its place.
        place.refuses(StoreError::DataMissing(0), name);
        fs::rename(place.path("elsewhere"), &path).unwrap();
        assert_eq!(place.refusal(), None, "{name}");
    }
}

#[test]
fn a_damaged_key_file_is_refused_by_the_number_of_its_check() {
    let place = Place::with_vault("bytes");
    let path = place.vault().join(KEY_FILE);
    let good = fs::read(&path).unwrap();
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
        place.refuses(StoreError::DataMissing(detail), &detail.to_string());
    }
    fs::write(&path, good).unwrap();
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_damaged_database_is_refused() {
    let place = Place::with_vault("damaged");
    let path = place.vault().join(DATABASE);
    let good = fs::read(&path).unwrap();
    // Nothing, a part of the first page of 4,096 bytes, that page alone, and a last page without its end.
    for length in [0, 1, 2048, 4096, good.len().saturating_sub(16)] {
        fs::write(&path, &good[..length]).unwrap();
        place.refuses(StoreError::Damaged, &format!("{length} bytes"));
    }
    // The first page: its salt, its content and its check value.
    for position in [0, 16, 2000, 4095] {
        fs::write(&path, &good).unwrap();
        flip(&path, position);
        place.refuses(StoreError::Damaged, &format!("byte {position}"));
    }
    fs::write(&path, good).unwrap();
    assert_eq!(place.refusal(), None);
}

#[test]
fn a_file_of_another_vault_is_refused() {
    let place = Place::with_vault("other");
    let other = Place::with_vault("other-two");
    for name in [KEY_FILE, DATABASE] {
        let path = place.vault().join(name);
        let good = fs::read(&path).unwrap();
        fs::copy(other.vault().join(name), &path).unwrap();
        place.refuses(StoreError::Damaged, name);
        fs::write(&path, good).unwrap();
        assert_eq!(place.refusal(), None, "{name}");
    }
    // Another key under the same vault id, and the same key under another one.
    for position in [56, 9] {
        flip(&place.vault().join(KEY_FILE), position);
        place.refuses(StoreError::Damaged, &format!("byte {position}"));
        flip(&place.vault().join(KEY_FILE), position);
    }
    assert_eq!(place.refusal(), None);
}

/// The key of the key file opens this database, so only the comparison of the two ids notices it. At
/// that moment the database is open already, and its newest change is in the log alone.
#[test]
fn a_database_that_names_another_vault_is_refused_and_keeps_its_log() {
    let place = Place::new("other-id");
    let folder = place.vault();
    let [in_key_file, in_database] =
        [[0x11; 16], [0x22; 16]].map(|id| VaultId::from_bytes(id).unwrap());
    let mut master_key = SecretBuf::new(KEY_LENGTH).unwrap();
    master_key
        .expose_mut()
        .copy_from_slice(b"made-up master key for the tests");
    new_folder(&folder).unwrap();
    let key_file = encode_key_file(in_key_file, &master_key).unwrap();
    write_new(&folder.join(KEY_FILE), key_file.expose()).unwrap();
    let key = derive_key(&master_key, in_key_file).unwrap();
    let row = VaultRow {
        vault_id: in_database,
        key_epoch: KeyEpoch::FIRST,
    };
    let database = Database::create(&folder.join(DATABASE), &key).unwrap();
    let store = Store::create(database, row).unwrap();
    save_in_log(&store, 2);
    drop(store);

    assert!(!fs::read(folder.join(LOG)).unwrap().is_empty());
    place.refuses(StoreError::DataMissing(12), "another id");
    assert!(!fs::read(folder.join(LOG)).unwrap().is_empty());
}

#[test]
fn an_accepted_vault_has_the_change_of_its_log_in_the_database() {
    let place = Place::with_vault("log");
    let opened = open(&place.vault()).unwrap();
    save_in_log(&opened.store, 2);
    drop(opened);
    assert!(!fs::read(place.vault().join(LOG)).unwrap().is_empty());

    let opened = open(&place.vault()).unwrap();
    assert_eq!(opened.store.vault().unwrap().key_epoch.get(), 2);
    assert!(fs::read(place.vault().join(LOG)).unwrap().is_empty());
}

/// A vault whose folder has all entries that an open checks, the log included.
fn with_log(test: &str) -> (Place, [PathBuf; 4]) {
    let place = Place::with_vault(test);
    let folder = place.vault();
    let opened = open(&folder).unwrap();
    save_in_log(&opened.store, 2);
    drop(opened);
    let [key_file, database, log] = [KEY_FILE, DATABASE, LOG].map(|name| folder.join(name));
    (place, [folder, key_file, database, log])
}

#[test]
fn every_entry_with_another_mode_is_refused() {
    let (place, entries) = with_log("modes");
    for path in &entries {
        let good = mode(path);
        // Each lets in the group or everybody, or keeps the owner from writing.
        for wrong in [good | 0o040, good | 0o004, good & 0o500] {
            set_mode(path, wrong);
            place.refuses(StoreError::NotPrivate, &format!("{path:?} {wrong:o}"));
        }
        set_mode(path, good);
    }
    assert_eq!(place.refusal(), None);
}

#[test]
fn every_entry_that_is_a_link_is_refused() {
    let (place, entries) = with_log("links");
    let elsewhere = place.path("elsewhere");
    for path in &entries {
        fs::rename(path, &elsewhere).unwrap();
        symlink(&elsewhere, path).unwrap();
        place.refuses(StoreError::NotPrivate, &format!("{path:?}"));
        fs::remove_file(path).unwrap();
        fs::rename(&elsewhere, path).unwrap();
    }
    assert_eq!(place.refusal(), None);
}

/// An access list can let others in whatever the mode says.
#[cfg(target_os = "macos")]
#[test]
fn every_entry_with_an_access_list_is_refused() {
    let (place, entries) = with_log("lists");
    for path in &entries {
        chmod(path, &["+a", "everyone allow read"]);
        place.refuses(StoreError::NotPrivate, &format!("{path:?}"));
        chmod(path, &["-N"]);
    }
    assert_eq!(place.refusal(), None);
}

#[test]
fn an_entry_of_another_kind_or_with_two_names_is_refused() {
    let (place, [folder, files @ ..]) = with_log("kinds");
    let elsewhere = place.path("elsewhere");
    for path in &files {
        fs::hard_link(path, &elsewhere).unwrap();
        place.refuses(StoreError::NotPrivate, &format!("{path:?}"));
        fs::remove_file(path).unwrap();
        fs::create_dir(path).unwrap();
        place.refuses(StoreError::NotPrivate, &format!("{path:?}"));
        fs::remove_dir(path).unwrap();
        fs::rename(&elsewhere, path).unwrap();
    }
    assert_eq!(place.refusal(), None);

    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "made-up content").unwrap();
    assert_eq!(place.refusal(), Some(StoreError::NotPrivate));
    assert_eq!(fs::read(&folder).unwrap(), b"made-up content");
}

#[test]
fn the_database_and_its_log_show_neither_the_table_nor_the_id_nor_a_key() {
    let place = Place::with_vault("clear");
    let [key_file, database, log] = [KEY_FILE, DATABASE, LOG].map(|name| place.vault().join(name));
    let (vault_id, master_key) = read_key_file(&key_file).unwrap();
    let database_key = derive_key(&master_key, vault_id).unwrap();
    // The first statement brings the page with the vault id into the log, and the second one the page
    // that names the tables.
    let changes = "UPDATE vault SET key_epoch = 2; CREATE TABLE made_up (value TEXT) STRICT";
    let opened = Database::open(&database, &database_key).unwrap();
    opened.read(|db| db.execute_batch(changes)).unwrap();
    drop(opened);
    for path in [database, log] {
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.is_empty());
        for (part, what) in [
            (&b"vault"[..], "the name of the table"),
            (&vault_id.as_bytes()[..], "the vault id"),
            (master_key.expose(), "the master key"),
            (database_key.expose(), "the key of the database"),
        ] {
            assert!(!holds(&bytes, part), "{what} is in {path:?}");
        }
    }
    // The search finds what is there.
    let bytes = fs::read(&key_file).unwrap();
    assert!(holds(&bytes, vault_id.as_bytes()) && holds(&bytes, master_key.expose()));
    assert!(!holds(&bytes, database_key.expose()));
}

thread_local! {
    /// What the test of this thread does after each step of `create`.
    static AFTER_STEP: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
}

/// Makes the vault of the place and runs `action` after each step. `Err` means that it has panicked.
fn create_with(
    place: &Place,
    action: impl FnMut() + 'static,
) -> thread::Result<Result<(), StoreError>> {
    AFTER_STEP.set(Some(Box::new(action)));
    let created = panic::catch_unwind(|| create(&place.vault()));
    AFTER_STEP.set(None);
    created
}

// A child process, which is this test program again, ends itself after one step of `create`.
const CHILD_FOLDER: &str = "KEXAT_TEST_CHILD_FOLDER";
const CHILD_LAST_STEP: &str = "KEXAT_TEST_CHILD_LAST_STEP";
const CHILD_ENDED: i32 = 77;

/// Runs the action of the test, and ends the process after the step that the environment names. Only a
/// child has such a variable.
pub(super) fn step() {
    AFTER_STEP.with_borrow_mut(|action| {
        if let Some(action) = action {
            action();
        }
    });
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    if let Ok(last) = env::var(CHILD_LAST_STEP)
        && NEXT.fetch_add(1, Ordering::Relaxed).to_string() == last
    {
        process::exit(CHILD_ENDED);
    }
}

/// A panic leaves `create` as an error does: the program goes on, so every open file and the database
/// are closed on the way out.
#[test]
fn an_error_after_any_step_leaves_no_vault_or_a_whole_one() {
    for last in 1..=40_usize {
        let place = Place::new(&format!("error-{last}"));
        let mut left = last;
        let created = create_with(&place, move || {
            left = left.saturating_sub(1);
            assert!(left > 0, "the step that this test lets fail");
        });
        if let Ok(created) = created {
            // `create` has fewer steps than `last`, so every step had its turn.
            assert_eq!(created, Ok(()));
            assert_eq!(place.refusal(), None);
            assert!(last > 11);
            return;
        }
        if !place.vault().exists() {
            assert_eq!(place.refusal(), Some(StoreError::NotFound), "{last}");
            create(&place.vault()).unwrap();
        }
        assert_eq!(place.refusal(), None, "{last}");
    }
    panic!("create has more steps than this test tries");
}

/// The work of the child. In a normal run of the tests it does nothing.
#[test]
fn child_creates_a_vault() {
    if let Some(folder) = env::var_os(CHILD_FOLDER) {
        create(Path::new(&folder)).unwrap();
    }
}

#[test]
fn an_end_after_any_step_leaves_no_vault_or_a_whole_one() {
    let mut refusals: Vec<Option<StoreError>> = Vec::new();
    for last in 1..=40_usize {
        let place = Place::new(&format!("step-{last}"));
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "folder::tests::child_creates_a_vault"])
            .env(CHILD_FOLDER, place.vault())
            .env(CHILD_LAST_STEP, last.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        let refusal = place.refusal();
        // Without a vault the next setup works at once.
        if refusal.is_some() {
            create(&place.vault()).unwrap();
            assert_eq!(place.refusal(), None, "{last}");
            assert!(!place.setup().exists(), "{last}");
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
