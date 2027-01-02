use std::{
    cell::RefCell,
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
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

use rusqlite::Connection;

use super::*;
use crate::{
    database::tests::{OTHER_PROVIDER, alone},
    tables::tests::save_in_log,
};

/// What one case does to the place of its test.
type Change = fn(&Place);

/// What one case does to an entry of a vault. The second path is free, for what it moves away.
type Move<'a> = &'a dyn Fn(&Path, &Path);

/// A way to end a setup after the step with this number. Says whether it has ended there.
type Way = fn(&Place, usize) -> bool;

/// The password of every vault in the tests. It is made up.
const PASSWORD: &[u8] = b"made-up master password";
/// The master key of every vault that [`made_vault`] makes. It is made up.
const MASTER_KEY: &[u8; KEY_LENGTH] = b"made-up master key for the tests";

fn password() -> MasterPassword<'static> {
    MasterPassword::new(PASSWORD).unwrap()
}

fn master_key() -> SecretBuf {
    let mut master_key = SecretBuf::new(KEY_LENGTH).unwrap();
    master_key.expose_mut().copy_from_slice(MASTER_KEY);
    master_key
}

/// Makes a vault with [`PASSWORD`] and [`MASTER_KEY`], in the two steps that [`create`] has for it, with
/// one run of Argon2id. Its two files can name different vaults.
fn made_vault(folder: &Path, in_key_file: VaultId, in_database: VaultId) -> Store {
    database::start().unwrap();
    new_folder(folder).unwrap();
    let key_file = seal_key_file(in_key_file, &master_key(), &password()).unwrap();
    write_new(&folder.join(KEY_FILE), &key_file).unwrap();
    let key = derive_key(&master_key(), in_key_file).unwrap();
    let database = Database::create(&folder.join(DATABASE), &key).unwrap();
    let row = VaultRow {
        vault_id: in_database,
        key_epoch: KeyEpoch::FIRST,
    };
    Store::create(database, row).unwrap()
}

/// [`open()`] for a vault that [`made_vault`] has made, but with its known master key and so without
/// Argon2id, which would take most of the time of the tests. Everything else is the code of [`open()`].
pub(crate) fn open_known(folder: &Path) -> Result<OpenVault, StoreError> {
    let (_, folder) = find(folder)?;
    let vault_id = read_key_file(&folder.join(KEY_FILE), &mut [0; KEY_FILE_READ])?.vault_id;
    open_database(&folder, vault_id, master_key())
}

/// A folder of one test, which goes when the test ends. The vault of the test is `vault` in it.
pub(crate) struct Place(pub(crate) PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let name = format!("kexat-folder-{}-{test}", process::id());
        // On a Mac this folder is behind a link, and SQLite refuses that. `Database` gets such a
        // path from some tests, without the step that `create` and `open` take against it.
        let path = env::temp_dir().canonicalize().unwrap().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(crate) fn with_vault(test: &str) -> Self {
        let place = Self::new(test);
        let vault_id = VaultId::from_bytes(random_bytes().unwrap()).unwrap();
        let store = made_vault(&place.vault(), vault_id, vault_id);
        store.close().unwrap();
        place
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub(crate) fn vault(&self) -> PathBuf {
        self.path("vault")
    }

    /// The folder in which a setup builds the vault.
    fn setup(&self) -> PathBuf {
        self.path("vault.new")
    }

    /// The vault id and the key of the database, which [`MASTER_KEY`] gives.
    fn known_keys(&self) -> (VaultId, SecretBuf) {
        let mut bytes = [0; KEY_FILE_READ];
        let key_file = read_key_file(&self.vault().join(KEY_FILE), &mut bytes).unwrap();
        let key = derive_key(&master_key(), key_file.vault_id).unwrap();
        (key_file.vault_id, key)
    }

    /// What [`open_known`] says: `None` for a whole vault, which is closed again.
    fn refusal(&self) -> Option<StoreError> {
        open_known(&self.vault())
            .map(|opened| opened.store.close().unwrap())
            .err()
    }

    /// As [`Place::refusal`] for [`open()`] with a password, which runs Argon2id.
    fn refusal_with(&self, password: &MasterPassword<'_>) -> Option<StoreError> {
        open(&self.vault(), password)
            .map(|opened| opened.store.close().unwrap())
            .err()
    }

    /// What is in the place, in the vault and in the folder of a setup.
    fn files(&self) -> [Option<BTreeMap<OsString, Vec<u8>>>; 3] {
        [self.0.clone(), self.vault(), self.setup()]
            .map(|folder| folder.is_dir().then(|| content(&folder)))
    }

    /// A look finds a closed vault, and an open with the right key is refused with this error. Neither
    /// changes anything.
    #[track_caller]
    pub(crate) fn refuses(&self, error: StoreError, case: &str) {
        let before = self.files();
        assert_eq!(look(&self.vault()), Ok(()), "{case}");
        assert_eq!(self.refusal(), Some(error), "{case}");
        assert!(self.files() == before, "{case}");
    }

    /// A look and an open with the right key are both refused with this error and change nothing.
    #[track_caller]
    fn refuses_a_look(&self, error: StoreError, case: &str) {
        let before = self.files();
        assert_eq!(look(&self.vault()), Err(error), "{case}");
        assert_eq!(self.refusal(), Some(error), "{case}");
        assert!(self.files() == before, "{case}");
    }

    /// A look finds a closed vault, and its key does not open with the password, which changes nothing.
    #[track_caller]
    fn refuses_the_password(&self, password: &MasterPassword<'_>, case: &str) {
        let before = self.files();
        assert_eq!(look(&self.vault()), Ok(()), "{case}");
        let refusal = self.refusal_with(password);
        assert_eq!(refusal, Some(StoreError::KeyNotOpened), "{case}");
        assert!(self.files() == before, "{case}");
    }

    /// A setup is refused with this error and changes nothing.
    #[track_caller]
    fn refuses_a_setup(&self, error: StoreError, case: &str) {
        let before = self.files();
        assert_eq!(create(&self.vault(), &password()), Err(error), "{case}");
        assert!(self.files() == before, "{case}");
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The names in a folder, each with the bytes of the file or the target of the link. The index of
/// the log and a log without a byte are left out: an open makes both, and they hold nothing of the
/// vault.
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

/// The check of the build comes before everything that a setup makes. The second setup shows that
/// nothing else stood in the way of the first one.
#[test]
fn a_setup_with_another_provider_leaves_the_folder_empty() {
    alone(
        "folder::tests::a_setup_with_another_provider_leaves_the_folder_empty",
        || {
            let place = Place::new("provider");
            let refused = create_as(&place.vault(), &password(), &OTHER_PROVIDER);
            assert_eq!(refused, Err(StoreError::Guard));
            assert_eq!(fs::read_dir(&place.0).unwrap().count(), 0);
            let created = create_as(&place.vault(), &password(), &database::BUILD);
            assert_eq!(created, Ok(()));
        },
    );
}

fn mode(path: &Path) -> u32 {
    path.symlink_metadata().unwrap().permissions().mode() & 0o7777
}

pub(crate) fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

fn chmod(path: &Path, arguments: &[&str]) {
    let status = Command::new("/bin/chmod")
        .args(arguments)
        .arg(path)
        .status();
    assert!(status.unwrap().success());
}

/// The bytes with one of them changed.
pub(crate) fn flipped(bytes: &[u8], position: usize) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[position] ^= 1;
    bytes
}

pub(crate) fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[test]
fn two_new_vaults_with_one_password_have_nothing_in_common() {
    let [first, second] = ["first", "second"].map(|test| {
        let place = Place::new(test);
        create(&place.vault(), &password()).unwrap();
        let files = [KEY_FILE, DATABASE].map(|name| fs::read(place.vault().join(name)).unwrap());
        let key_file = &files[0];
        let master_keys = [(); 2].map(|()| {
            let opened = open(&place.vault(), &password()).unwrap();
            let vault = opened.store.vault().unwrap();
            assert_eq!(vault.vault_id.as_bytes()[..], key_file[9..25]);
            assert_eq!(vault.key_epoch, KeyEpoch::FIRST);
            opened.store.close().unwrap();
            opened.master_key.expose().to_vec()
        });
        let [master_key, again] = master_keys;
        assert!(master_key == again);
        // Neither file holds the master key or the password in the clear.
        for file in &files {
            assert!(!holds(file, &master_key) && !holds(file, PASSWORD));
        }
        (files, master_key)
    });
    let ([first_key_file, first_database], first_master_key) = first;
    let ([second_key_file, second_database], second_master_key) = second;
    // The vault id, the salt, the nonce, and the encrypted master key with its tag.
    for part in [9_usize..25, 25..41, 41..65, 65..97, 97..113] {
        assert!(
            first_key_file[part.clone()] != second_key_file[part.clone()],
            "{part:?}"
        );
    }
    assert!(first_master_key != second_master_key);
    assert!(first_database != second_database);
}

/// Nobody can tell a wrong password from a damaged key file, so this is no state of the vault, and
/// nothing counts the tries (ADR 0008, amendment of 2027-01-01, point 7).
#[test]
fn a_wrong_password_changes_nothing_and_the_right_one_opens_afterwards() {
    let place = Place::new("wrong");
    create(&place.vault(), &password()).unwrap();
    let mut opened = open(&place.vault(), &password()).unwrap();
    opened.add_login("made-up name", "", b"made up").unwrap();
    // The login is in the log or in the database, and both stay as they are.
    drop(opened);
    // One more character, and another case.
    for wrong in [&b"made-up master password "[..], b"made-up Master password"] {
        let wrong = MasterPassword::new(wrong).unwrap();
        place.refuses_the_password(&wrong, "a wrong password");
    }
    let mut opened = open(&place.vault(), &password()).unwrap();
    let again = opened.add_login("made-up name", "", b"made up");
    assert_eq!(again, Err(StoreError::LoginExists));
}

#[test]
fn a_vault_is_a_private_folder_with_two_private_files() {
    let place = Place::new("private");
    create(&place.vault(), &password()).unwrap();
    assert!(content(&place.0).keys().eq(["vault"]));
    let names: Vec<_> = content(&place.vault()).into_keys().collect();
    assert_eq!(names, [DATABASE, KEY_FILE]);

    // SQLite keeps its own files beside the database as long as it is open.
    let opened = open(&place.vault(), &password()).unwrap();
    assert_eq!(mode(&place.vault()), 0o700);
    let modes: Vec<_> = fs::read_dir(place.vault())
        .unwrap()
        .map(|entry| mode(&entry.unwrap().path()))
        .collect();
    assert_eq!(modes, [0o600; 4]);
    opened.store.close().unwrap();
}

#[test]
fn a_create_refuses_whatever_has_the_name() {
    let cases: [(&str, Change); 5] = [
        // A rename would replace it.
        ("an empty folder", |place| {
            fs::create_dir(place.vault()).unwrap();
        }),
        ("a file", |place| {
            fs::write(place.vault(), "made-up content").unwrap();
        }),
        ("a link to nothing", |place| {
            symlink(place.path("elsewhere"), place.vault()).unwrap();
        }),
        ("a link to a folder", |place| {
            fs::create_dir(place.path("elsewhere")).unwrap();
            symlink(place.path("elsewhere"), place.vault()).unwrap();
        }),
        ("a vault", |place| {
            create(&place.vault(), &password()).unwrap();
        }),
    ];
    for (case, make) in cases {
        let place = Place::new("taken");
        make(&place);
        place.refuses_a_setup(StoreError::Exists, case);
    }
}

/// A rename would replace the empty folder, so `create` has to look again before it.
#[test]
fn a_create_leaves_a_folder_that_appears_meanwhile() {
    let place = Place::new("appears");
    let vault = place.vault();
    let created = create_with(&place, move || {
        // The call after the first step makes the folder, and the later ones find it there.
        let _ = fs::create_dir(&vault);
    });
    assert_eq!(created.unwrap(), Err(StoreError::Exists));
    assert!(content(&place.vault()).is_empty());
}

/// A place with every name that a setup can leave in its folder.
fn with_leftover(test: &str) -> Place {
    let place = Place::new(test);
    fs::create_dir(place.setup()).unwrap();
    set_mode(&place.setup(), 0o700);
    for name in SETUP_FILES {
        let path = place.setup().join(name);
        fs::write(&path, "made-up content").unwrap();
        set_mode(&path, 0o600);
    }
    place
}

#[test]
fn a_create_removes_what_a_setup_left() {
    let place = with_leftover("leftover");
    assert_eq!(look(&place.vault()), Err(StoreError::NotFound));
    create(&place.vault(), &password()).unwrap();
    assert!(!place.setup().exists());
    assert_eq!(place.refusal_with(&password()), None);
}

/// Each case changes one thing in a leftover that would otherwise go.
#[test]
fn a_create_leaves_what_no_setup_left() {
    let cases: [(&str, Change); 8] = [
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
        ("a file in place of the folder", |place| {
            fs::remove_dir_all(place.setup()).unwrap();
            fs::write(place.setup(), "made-up content").unwrap();
        }),
    ];
    for (case, change) in cases {
        let place = with_leftover("stranger");
        change(&place);
        place.refuses_a_setup(StoreError::Leftover, case);
    }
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
    let refused = create(&place.vault(), &password());
    assert_eq!(refused, Err(StoreError::NotPrivate));
    assert!(!place.vault().exists());
    chmod(&place.0, &[if macos { "-N" } else { "g-s" }]);
    create(&place.vault(), &password()).unwrap();
    assert_eq!(place.refusal_with(&password()), None);
}

/// A file that stayed would be a leftover that no later setup removes. The mask of a process of its
/// own takes a bit from the mode of every new file.
#[test]
fn a_new_file_that_fails_its_check_is_removed() {
    const TEST: &str = "folder::tests::a_new_file_that_fails_its_check_is_removed";
    if let Some(folder) = env::var_os(CHILD_FOLDER) {
        let folder = Path::new(&folder);
        let refused = new_file(&folder.join("file"));
        assert_eq!(refused, Err(StoreError::NotPrivate));
        fs::create_dir(folder.join("child has run")).unwrap();
        return;
    }
    let place = Place::new("mask");
    let status = Command::new("/bin/sh")
        .args(["-c", "umask 0200 && exec \"$0\" --exact \"$1\""])
        .arg(env::current_exe().unwrap())
        .arg(TEST)
        .env(CHILD_FOLDER, &place.0)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    assert!(status.unwrap().success());
    assert!(content(&place.0).keys().eq(["child has run"]));
}

/// The rename of the finished vault would work there, and the flush after it would not.
#[test]
fn a_create_makes_nothing_in_a_folder_that_it_cannot_read() {
    let place = Place::new("unreadable");
    set_mode(&place.0, 0o300);
    let created = create(&place.vault(), &password());
    set_mode(&place.0, 0o700);
    assert_eq!(created, Err(StoreError::Storage));
    assert!(content(&place.0).is_empty());
}

/// The key in memory is right, so only the open from the disk can notice it. Every cause is an error of
/// the storage: the password is the one of this very setup, so nobody has typed a wrong one (ADR 0008,
/// amendment of 2027-01-01, points 5 and 7).
#[test]
fn a_key_file_that_changed_on_the_disk_ends_the_create() {
    // The version, and a byte of the salt and of the encrypted master key.
    for position in [8, 25, 70] {
        let place = Place::new(&format!("changed-{position}"));
        let key_file = place.setup().join(KEY_FILE);
        let database = place.setup().join(DATABASE);
        let mut is_changed = false;
        let created = create_with(&place, move || {
            if !is_changed && database.exists() {
                let bytes = fs::read(&key_file).unwrap();
                fs::write(&key_file, flipped(&bytes, position)).unwrap();
                is_changed = true;
            }
        });
        assert_eq!(created.unwrap(), Err(StoreError::Storage), "{position}");
        assert!(!place.vault().exists(), "{position}");
        assert_eq!(look(&place.vault()), Err(StoreError::NotFound));
        // Nothing of it is in the way of the next setup.
        assert_eq!(remove_leftover(&place.setup()), Ok(()), "{position}");
        assert!(!place.setup().exists(), "{position}");
    }
}

/// A setup for `vault` would delete a vault with the name `vault.new` as its own leftover.
#[test]
fn a_path_that_names_no_vault_is_refused() {
    let place = Place::new("names");
    let relative = Path::new("kexat-made-up-vault");
    let mut paths = vec![relative.to_owned()];
    paths.extend(["", "/", "/.."].map(PathBuf::from));
    paths.extend(["vault.new", "vault.NeW"].map(|name| place.path(name)));
    for path in paths {
        let refusals = [
            create(&path, &password()).err(),
            look(&path).err(),
            open(&path, &password()).err(),
        ];
        assert_eq!(refusals, [Some(StoreError::Storage); 3], "{path:?}");
    }
    assert!(content(&place.0).is_empty());
    assert!(!relative.exists() && !relative.with_extension("new").exists());
}

/// On a Mac the folder for temporary files is behind one, and a home folder can be.
#[test]
fn a_link_above_the_vault_is_followed() {
    let place = Place::new("linked");
    let [real, link] = ["real", "link"].map(|name| place.path(name));
    let vault = link.join("vault");
    assert_eq!(look(&vault), Err(StoreError::NotFound));
    let refused = open(&vault, &password()).err();
    assert_eq!(refused, Some(StoreError::NotFound));
    assert_eq!(create(&vault, &password()), Err(StoreError::Storage));
    fs::create_dir_all(real.join("home")).unwrap();
    symlink(&real, &link).unwrap();
    for parent in ["", "home"] {
        create(&link.join(parent).join("vault"), &password()).unwrap();
        for above in [&link, &real] {
            let vault = above.join(parent).join("vault");
            assert_eq!(look(&vault), Ok(()));
            let opened = open(&vault, &password()).unwrap();
            opened.store.close().unwrap();
        }
    }
}

/// The system follows a link when a slash comes after it, also where it is told not to.
#[test]
fn a_linked_vault_folder_is_refused_with_a_slash_at_its_end_too() {
    let place = Place::new("slash");
    let real = place.path("real");
    create(&real, &password()).unwrap();
    symlink(&real, place.vault()).unwrap();
    let before = content(&real);
    for end in ["/", "//", "/."] {
        let mut link = place.vault().into_os_string();
        link.push(end);
        let link = Path::new(&link);
        assert_eq!(look(link), Err(StoreError::NotPrivate), "{end:?}");
        let refused = open(link, &password()).err();
        assert_eq!(refused, Some(StoreError::NotPrivate), "{end:?}");
        let refused = create(link, &password());
        assert_eq!(refused, Err(StoreError::Exists), "{end:?}");
    }
    assert!(content(&real) == before);
    assert!(!place.setup().exists());
    // At the end of the path of a real folder it changes nothing.
    let opened = open(&real.join(""), &password()).unwrap();
    opened.store.close().unwrap();
}

#[test]
fn only_a_missing_folder_means_no_vault() {
    let place = Place::new("none");
    place.refuses_a_look(StoreError::NotFound, "nothing");
    fs::create_dir(place.vault()).unwrap();
    set_mode(&place.vault(), 0o700);
    place.refuses_a_look(StoreError::DataMissing(0), "an empty folder");
}

/// A byte of each field that only the key can check, which a look takes as it is. Then the whole key
/// file of another vault with the same password, which opens and gives the key of the other database.
#[test]
fn a_damaged_field_of_the_key_file_is_a_key_that_does_not_open() {
    let place = Place::with_vault("fields");
    let path = place.vault().join(KEY_FILE);
    let key_file = fs::read(&path).unwrap();
    // The vault id, the salt, the nonce, the encrypted master key and the tag.
    for position in [9, 25, 41, 65, 97] {
        fs::write(&path, flipped(&key_file, position)).unwrap();
        place.refuses_the_password(&password(), &format!("byte {position}"));
    }

    let other = Place::with_vault("fields-other");
    fs::copy(other.vault().join(KEY_FILE), &path).unwrap();
    let before = place.files();
    let refusal = place.refusal_with(&password());
    assert_eq!(refusal, Some(StoreError::Damaged));
    assert!(place.files() == before);

    fs::write(&path, &key_file).unwrap();
    assert_eq!(place.refusal_with(&password()), None);
}

/// A key file is refused by the number of its check, before any work with the password.
#[test]
fn a_missing_or_damaged_file_is_refused() {
    use StoreError::{Damaged, DataMissing};

    let place = Place::with_vault("damaged");
    let other = Place::with_vault("damaged-other");
    let read = |place: &Place| [KEY_FILE, DATABASE].map(|name| fs::read(place.vault().join(name)));
    let [key_file, database] = read(&place).map(Result::unwrap);
    let [_, other_database] = read(&other).map(Result::unwrap);
    let longer = [&key_file[..], &[0]].concat();
    let without_id = [&key_file[..9], &[0; 16], &key_file[25..]].concat();
    // Version 1 had the master key in the clear, here a made-up one (ADR 0008, amendment of
    // 2026-12-22). No code reads it any more.
    let version_1 = [&key_file[..8], &[1], &[0x11; 16], &[0x22; 32]].concat();
    // `None` stands for no file.
    let mut cases = vec![
        (KEY_FILE, None, DataMissing(0)),
        (KEY_FILE, Some(Vec::new()), DataMissing(7)),
        (KEY_FILE, Some(key_file[..8].to_vec()), DataMissing(7)),
        (KEY_FILE, Some(flipped(&key_file, 0)), DataMissing(8)),
        (KEY_FILE, Some(flipped(&key_file, 8)), DataMissing(9)),
        (KEY_FILE, Some(version_1), DataMissing(9)),
        (KEY_FILE, Some(key_file[..112].to_vec()), DataMissing(10)),
        (KEY_FILE, Some(longer), DataMissing(10)),
        (KEY_FILE, Some(without_id), DataMissing(11)),
        (DATABASE, None, DataMissing(0)),
        (DATABASE, Some(other_database), Damaged),
        (DATABASE, Some(vec![0x5a; database.len()]), Damaged),
    ];
    // Nothing, a part of the first page of 4,096 bytes, that page alone, everything except the last
    // page, and everything except the end of that page.
    let without = |end: usize| database.len().saturating_sub(end);
    for length in [0, 1, 16, 4095, 4096, without(4096), without(16)] {
        cases.push((DATABASE, Some(database[..length].to_vec()), Damaged));
    }
    // The salt, the encrypted part, the nonce and the tag of the first page.
    for position in [0, 15, 16, 2000, 4015, 4016, 4031, 4032, 4095] {
        cases.push((DATABASE, Some(flipped(&database, position)), Damaged));
    }
    for (number, (name, bytes, error)) in cases.into_iter().enumerate() {
        let path = place.vault().join(name);
        match bytes {
            Some(bytes) => fs::write(&path, bytes).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }
        let case = format!("case {number}, {name}");
        // A look sees no damage inside the database.
        if error == Damaged {
            place.refuses(error, &case);
        } else {
            place.refuses_a_look(error, &case);
            if name == KEY_FILE {
                // It needs no password either.
                assert_eq!(place.refusal_with(&password()), Some(error), "{case}");
            }
        }
        let good = if name == KEY_FILE {
            &key_file
        } else {
            &database
        };
        fs::write(&path, good).unwrap();
        set_mode(&path, 0o600);
    }
    assert_eq!(place.refusal_with(&password()), None);
}

/// It has the tables, the vault id, the row and the journal mode of the vault, so only the page
/// checks can refuse it.
#[test]
fn a_database_without_encryption_is_refused() {
    let place = Place::with_vault("plain");
    let database = place.vault().join(DATABASE);
    let (vault_id, database_key) = place.known_keys();
    let encrypted = Database::open(&database, &database_key).unwrap();
    let both = "SELECT group_concat(sql, ';') FROM sqlite_schema";
    let tables: String = encrypted
        .read(|db| db.query_one(both, (), |row| row.get(0)))
        .unwrap();
    encrypted.close().unwrap();

    fs::remove_file(&database).unwrap();
    let plain = Connection::open(&database).unwrap();
    plain.execute_batch("PRAGMA journal_mode = WAL").unwrap();
    plain.execute_batch(&tables).unwrap();
    let row = "INSERT INTO vault VALUES (1, ?1, 1, 1)";
    plain.execute(row, (vault_id.as_bytes(),)).unwrap();
    drop(plain);
    set_mode(&database, 0o600);

    let bytes = fs::read(&database).unwrap();
    assert!(bytes.starts_with(b"SQLite format 3\0") && holds(&bytes, vault_id.as_bytes()));
    // The header names the write-ahead log, as that of a vault does.
    assert_eq!(bytes[18..20], [2, 2]);
    place.refuses(StoreError::Damaged, "a database without encryption");
}

/// SQLite takes the pages of any whole log that lies there, and the key of this vault fits none of
/// them.
#[test]
fn a_log_of_another_vault_is_refused_and_stays() {
    let place = Place::with_vault("log-here");
    let other = Place::with_vault("log-other");
    // The other vault is open while its files are read, because a close would empty its log.
    let opened = open_known(&other.vault()).unwrap();
    save_in_log(&opened.store, 2);
    let [log, index] = [LOG, INDEX].map(|name| fs::read(other.vault().join(name)).unwrap());
    drop(opened);
    // The header of the log has 32 bytes, and a page in it 4,096 and a header of 24.
    assert!(log.len() >= 4152);

    for files in [&[(LOG, &log)][..], &[(LOG, &log), (INDEX, &index)]] {
        for (name, bytes) in files {
            let path = place.vault().join(name);
            fs::write(&path, bytes).unwrap();
            set_mode(&path, 0o600);
        }
        place.refuses(StoreError::Damaged, &format!("{} files", files.len()));
    }
    // Without them the vault opens with its own id, so they were the only cause.
    for name in [LOG, INDEX] {
        fs::remove_file(place.vault().join(name)).unwrap();
    }
    assert_eq!(place.refusal(), None);
}

/// SQLite can take such a file for a new database and delete the log. With the first page in the
/// log it can also read the vault from there alone.
#[test]
fn a_missing_or_short_database_is_refused_and_keeps_its_log() {
    let place = Place::with_vault("short");
    let [database, log] = [DATABASE, LOG].map(|name| place.vault().join(name));
    let (_, database_key) = place.known_keys();
    let opened = Database::open(&database, &database_key).unwrap();
    // Each statement writes the first page, and together they leave the table of a vault alone.
    let changes = "CREATE TABLE made_up (value TEXT) STRICT; DROP TABLE made_up";
    opened.read(|db| db.execute_batch(changes)).unwrap();
    drop(opened);
    // After the 32 bytes of its header the log has the pages, each after 24 bytes that start with
    // its number.
    let pages = fs::read(&log).unwrap();
    assert!(
        pages[32..]
            .as_chunks::<4120>()
            .0
            .iter()
            .any(|page| page[..4] == [0, 0, 0, 1])
    );

    let good = fs::read(&database).unwrap();
    for length in [0, 1, 16, 4095] {
        fs::write(&database, &good[..length]).unwrap();
        place.refuses(StoreError::Damaged, &format!("{length} bytes"));
    }
    fs::remove_file(&database).unwrap();
    place.refuses_a_look(StoreError::DataMissing(0), "no database");
    assert!(fs::read(&log).unwrap() == pages);

    fs::write(&database, &good).unwrap();
    set_mode(&database, 0o600);
    assert_eq!(place.refusal(), None);
}

/// Both pages are authentic, and only their places are wrong. The twin has a row that reads like
/// the one of the vault, so without the page checks its number would come back.
#[test]
fn a_database_with_two_swapped_pages_is_refused() {
    let place = Place::with_vault("swapped");
    let database = place.vault().join(DATABASE);
    let (_, database_key) = place.known_keys();
    let change = |sql: &str| {
        let opened = Database::open(&database, &database_key).unwrap();
        opened.read(|db| db.execute_batch(sql)).unwrap();
        opened.close().unwrap();
    };
    let key_epoch = || -> Result<i64, StoreError> {
        let opened = Database::open(&database, &database_key)?;
        opened.read(|db| db.query_one("SELECT key_epoch FROM vault", (), |row| row.get(0)))
    };
    // Exchanges the second page, which holds the row of the vault, and the fourth and last one. The
    // third one is that of the logins.
    let swap = || {
        let bytes = fs::read(&database).unwrap();
        assert_eq!(bytes.len(), 16384);
        let [first, second, third, fourth] =
            [0, 4096, 8192, 12288].map(|start: usize| &bytes[start..start.saturating_add(4096)]);
        let swapped = [first, fourth, third, second].concat();
        fs::write(&database, &swapped).unwrap();
        swapped
    };

    change(
        "CREATE TABLE twin (only_row INTEGER PRIMARY KEY, vault_id, schema_version, key_epoch);
        INSERT INTO twin SELECT only_row, vault_id, schema_version, 7 FROM vault",
    );
    assert_eq!(key_epoch(), Ok(1));
    let swapped = swap();
    assert_eq!(key_epoch(), Err(StoreError::Damaged));
    assert!(fs::read(&database).unwrap() == swapped);
    swap();

    // An open takes no third table. Its page stays in the file without it.
    change("DROP TABLE twin");
    assert_eq!(place.refusal(), None);
    swap();
    place.refuses(StoreError::Damaged, "two swapped pages");
}

/// The key, the tables and the vault id are right. The setup alone turns the log on, so an open that
/// finds another mode refuses the file and does not repair it.
#[test]
fn a_database_in_another_journal_mode_is_refused_and_stays() {
    let place = Place::with_vault("journal-mode");
    let opened = open_known(&place.vault()).unwrap();
    let database = &opened.store.database;
    database
        .read(|db| db.execute_batch("PRAGMA journal_mode = DELETE"))
        .unwrap();
    let mode: Result<String, _> =
        database.read(|db| db.query_one("PRAGMA journal_mode", (), |row| row.get(0)));
    assert_eq!(mode, Ok("delete".to_owned()));
    assert!(opened.store.vault().is_ok());
    opened.store.close().unwrap();
    // A journal or a log would be another reason to refuse it.
    for name in [JOURNAL, LOG] {
        assert!(!place.vault().join(name).exists(), "{name}");
    }
    place.refuses(StoreError::Damaged, "another journal mode");
}

/// SQLite would write a journal back into the database, or delete it, before any check.
#[test]
fn a_vault_with_a_journal_is_refused() {
    let place = Place::with_vault("journal");
    let journal = place.vault().join(JOURNAL);
    fs::write(&journal, "made-up content").unwrap();
    set_mode(&journal, 0o600);
    place.refuses_a_look(StoreError::Damaged, "a journal");
}

/// The key of the key file opens this database, so only the comparison of the two ids notices it.
/// At that moment the database is open already, and its newest change is in the log alone.
#[test]
fn a_database_that_names_another_vault_is_refused_and_keeps_its_log() {
    let place = Place::new("other-id");
    let folder = place.vault();
    let [in_key_file, in_database] =
        [[0x11; 16], [0x22; 16]].map(|id| VaultId::from_bytes(id).unwrap());
    let store = made_vault(&folder, in_key_file, in_database);
    save_in_log(&store, 2);
    drop(store);

    assert!(!fs::read(folder.join(LOG)).unwrap().is_empty());
    place.refuses(StoreError::DataMissing(12), "another id");
    let refusal = place.refusal_with(&password());
    assert_eq!(refusal, Some(StoreError::DataMissing(12)));
    assert!(!fs::read(folder.join(LOG)).unwrap().is_empty());
}

#[test]
fn an_accepted_vault_keeps_its_log_and_its_database() {
    let place = Place::with_vault("log");
    let opened = open_known(&place.vault()).unwrap();
    save_in_log(&opened.store, 2);
    drop(opened);
    assert!(!fs::read(place.vault().join(LOG)).unwrap().is_empty());

    let before = place.files();
    assert_eq!(look(&place.vault()), Ok(()));
    assert!(place.files() == before);
    let opened = open(&place.vault(), &password()).unwrap();
    assert_eq!(opened.store.vault().unwrap().key_epoch.get(), 2);
    drop(opened);
    assert!(place.files() == before);
}

/// The check of the pages reads the log and does not empty it, so nobody else has to be done with it.
#[test]
fn an_open_beside_a_reader_of_the_log_is_accepted() {
    let place = Place::with_vault("log-in-use");
    let reader = open_known(&place.vault()).unwrap();
    save_in_log(&reader.store, 2);
    // A read that has not ended keeps its place in the log.
    let begin = "BEGIN; SELECT key_epoch FROM vault";
    let database = &reader.store.database;
    database.read(|db| db.execute_batch(begin)).unwrap();
    assert_eq!(place.refusal(), None);
    assert!(!fs::read(place.vault().join(LOG)).unwrap().is_empty());
    drop(reader);

    let opened = open_known(&place.vault()).unwrap();
    assert_eq!(opened.store.vault().unwrap().key_epoch.get(), 2);
}

/// Every entry of a vault that is not private is refused, the log of SQLite included: the key file
/// by the number of its check, the others without one.
#[test]
fn every_entry_that_is_not_private_is_refused() {
    let place = Place::with_vault("not-private");
    let opened = open_known(&place.vault()).unwrap();
    save_in_log(&opened.store, 2);
    drop(opened);

    // Each case gets the path of the entry and one that is free. An entry that it moves goes there.
    let set = |path: &Path, bits: u32| set_mode(path, mode(path) | bits);
    let cases: [(&str, u32, Move<'_>); 7] = [
        ("open to the group", 4, &|path, _| set(path, 0o040)),
        ("open to everybody", 4, &|path, _| set(path, 0o004)),
        ("closed to a write of the owner", 4, &|path, _| {
            set_mode(path, mode(path) & 0o500);
        }),
        ("a link", 1, &|path, free| {
            fs::rename(path, free).unwrap();
            symlink(free, path).unwrap();
        }),
        ("of another kind", 2, &|path, free| {
            fs::rename(path, free).unwrap();
            if free.is_dir() {
                fs::write(path, "made-up content").unwrap();
            } else {
                fs::create_dir(path).unwrap();
            }
        }),
        ("a file with two names", 5, &|path, free| {
            // A folder cannot have a second name, so it gets another mode.
            if path.is_dir() {
                set(path, 0o001);
            } else {
                fs::hard_link(path, free).unwrap();
            }
        }),
        ("with an access list", 6, &|path, _| {
            chmod(path, &["+a", "everyone allow read"]);
        }),
    ];
    let folder = place.vault();
    let [key_file, database, log, index] =
        [KEY_FILE, DATABASE, LOG, INDEX].map(|name| folder.join(name));
    let free = place.path("elsewhere");
    for path in [&folder, &key_file, &database, &log, &index] {
        let good = mode(path);
        for (case, detail, change) in cases {
            // Only macOS has access lists.
            if detail == 6 && !cfg!(target_os = "macos") {
                continue;
            }
            change(path, &free);
            let error = if *path == key_file {
                StoreError::DataMissing(detail)
            } else {
                StoreError::NotPrivate
            };
            place.refuses_a_look(error, &format!("{path:?} is {case}"));
            if free.exists() {
                if path.is_dir() && !path.is_symlink() {
                    fs::remove_dir(path).unwrap();
                } else {
                    fs::remove_file(path).unwrap();
                }
                fs::rename(&free, path).unwrap();
            }
            if cfg!(target_os = "macos") {
                chmod(path, &["-N"]);
            }
            set_mode(path, good);
        }
    }
    assert_eq!(place.refusal(), None);
}

#[test]
fn the_database_and_its_log_show_neither_the_table_nor_the_id_nor_a_key() {
    let place = Place::with_vault("clear");
    let [key_file, database] = [KEY_FILE, DATABASE].map(|name| place.vault().join(name));
    let (vault_id, database_key) = place.known_keys();
    // The first statement brings the page with the vault id into the log, and the second one the
    // page that names the tables.
    let changes = "UPDATE vault SET key_epoch = 2; CREATE TABLE made_up (value TEXT) STRICT";
    let opened = Database::open(&database, &database_key).unwrap();
    opened.read(|db| db.execute_batch(changes)).unwrap();
    drop(opened);
    // The change is in the log alone at first. In the second round a close has moved it.
    for file_count in [3, 2] {
        if file_count == 2 {
            let opened = Database::open(&database, &database_key).unwrap();
            opened.close().unwrap();
        }
        let mut files = content(&place.vault());
        assert_eq!(files.len(), file_count);
        files.remove(OsStr::new(KEY_FILE)).unwrap();
        for (name, bytes) in files {
            for (part, what) in [
                (&b"SQLite format 3"[..], "the start of a plain database"),
                (&b"vault"[..], "the name of the table"),
                (&vault_id.as_bytes()[..], "the vault id"),
                (&MASTER_KEY[..], "the master key"),
                (PASSWORD, "the password"),
                (database_key.expose(), "the key of the database"),
            ] {
                assert!(!holds(&bytes, part), "{what} is in {name:?}");
            }
        }
    }
    // The search finds what is there. The key file names the vault, and it holds none of the secrets.
    let bytes = fs::read(&key_file).unwrap();
    assert!(holds(&bytes, vault_id.as_bytes()));
    for secret in [&MASTER_KEY[..], database_key.expose(), PASSWORD] {
        assert!(!holds(&bytes, secret));
    }
}

thread_local! {
    /// What the test of this thread does after each step of `create`.
    static AFTER_STEP: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
}

/// Makes the vault of the place and runs `action` after each step. `Err` means that it has
/// panicked.
fn create_with(
    place: &Place,
    action: impl FnMut() + 'static,
) -> thread::Result<Result<(), StoreError>> {
    AFTER_STEP.set(Some(Box::new(action)));
    let created = panic::catch_unwind(|| create(&place.vault(), &password()));
    AFTER_STEP.set(None);
    created
}

// A child process, which is this test program again, ends itself after one step of `create` or of a
// save.
pub(crate) const CHILD_FOLDER: &str = "KEXAT_TEST_CHILD_FOLDER";
const CHILD_LAST_STEP: &str = "KEXAT_TEST_CHILD_LAST_STEP";
const CHILD_ENDED: i32 = 77;

/// Runs the action of the test, and ends the process after the step that the environment names.
/// Only a child has such a variable.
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

/// The work of the child. In a normal run of the tests it does nothing.
#[test]
fn child_creates_a_vault() {
    if let Some(folder) = env::var_os(CHILD_FOLDER) {
        create(Path::new(&folder), &password()).unwrap();
    }
}

/// This program again, as a child that runs one test, with its name and all modules, on the vault of
/// the place.
pub(crate) fn child(test: &str, place: &Place) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", test])
        .env(CHILD_FOLDER, place.vault());
    command
}

/// Runs a child that ends itself after the step. Says whether it did.
pub(crate) fn ends_after(mut child: Command, last: usize) -> bool {
    let status = child
        .env(CHILD_LAST_STEP, last.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success() || status.code() == Some(CHILD_ENDED));
    !status.success()
}

/// Makes the vault of the place in a child that ends itself after the step. Says whether it did.
fn is_killed(place: &Place, last: usize) -> bool {
    ends_after(child("folder::tests::child_creates_a_vault", place), last)
}

/// Makes the vault of the place with a panic after the step, which leaves `create` as an error
/// does: the program goes on, so every open file and the database are closed on the way out.
fn has_failed(place: &Place, last: usize) -> bool {
    let mut left = last;
    let created = create_with(place, move || {
        left = left.saturating_sub(1);
        assert!(left > 0, "the step that this test lets fail");
    });
    created.map(Result::unwrap).is_err()
}

#[test]
fn an_end_after_any_step_leaves_no_vault_or_a_whole_one() {
    let ways: [(&str, Way); 2] = [("killed", is_killed), ("failed", has_failed)];
    for (way, has_ended) in ways {
        let mut refusals = Vec::new();
        for last in 1_usize.. {
            let place = Place::new(&format!("{way}-{last}"));
            let is_last = !has_ended(&place, last);
            // Without a vault this costs no Argon2id.
            refusals.push(place.refusal_with(&password()));
            if is_last {
                break;
            }
            // Without a vault the next setup can remove what is left. Only the one after the last such
            // step, which has every file to remove, is a whole one, because Argon2id takes long.
            if !place.vault().exists() {
                assert_eq!(look(&place.vault()), Err(StoreError::NotFound));
                if last == 11 {
                    create(&place.vault(), &password()).unwrap();
                    assert_eq!(place.refusal_with(&password()), None, "{way} {last}");
                } else {
                    assert_eq!(remove_leftover(&place.setup()), Ok(()), "{way} {last}");
                }
                assert!(!place.setup().exists(), "{way} {last}");
            }
        }
        // Eleven steps come before the rename and one after it. The last round is a whole `create`.
        let mut expected = vec![Some(StoreError::NotFound); 11];
        expected.extend([None; 2]);
        assert_eq!(refusals, expected, "{way}");
    }
}
