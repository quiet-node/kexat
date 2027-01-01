//! The vault, which belongs to one thread (ADR 0055, item 5). That thread never touches a socket.

use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender};

use kexat_ipc::message::{
    CreateError, Fault, ListError, ListPart, ListedLogin, MOST_LISTED, NewLogin, SetupError,
    VaultState,
};
use kexat_store::{DATABASE, ItemId, KEY_FILE, LoginEntry, OpenVault, StoreError};
use kexat_sys::SecretBuf;

/// The folder of the vault in the folder of Kexat. Only `kexat_store::create` makes it.
pub(crate) const VAULT_FOLDER: &str = "vault";

/// The fault for any cause without a reason of its own (ADR 0060, amendment of 2026-12-31, point 4).
const OTHER: Fault = Fault::new(12, 0).unwrap();

/// The answer to a save: the 16 bytes of the new item id, or the code for the reply.
pub(crate) type Saved = Result<[u8; 16], CreateError>;

/// Marks one open of a vault. Each open makes its own, and [`Arc::ptr_eq`] tells two of them apart for as
/// long as somebody holds the older one.
pub(crate) type Opening = Arc<()>;

/// The answer to a request for the list: a part of it with the open that it is from, or the code for the
/// reply.
pub(crate) type Listed = Result<(ListPart, Opening), ListError>;

/// The step that saves a name, a username and a password: [`OpenVault::add_login`], or a test in front of
/// it that sees what it gets.
pub(crate) type AddLogin = fn(&mut OpenVault, &str, &str, &[u8]) -> Result<ItemId, StoreError>;

/// What a connection asks the vault for, with the way back for the answer.
pub(crate) enum Job {
    /// The state of the vault.
    State(SyncSender<VaultState>),
    /// A new vault. The answer is the outcome, and the state after it.
    Setup(SyncSender<(Result<(), SetupError>, VaultState)>),
    /// A new login, with its password in the locked buffer that the connection has read it into. The
    /// answer is the outcome, and the state after it.
    Save(NewLogin, SecretBuf, SyncSender<(Saved, VaultState)>),
    /// The part of the list after the login with this item id, or the first one. The answer is the outcome,
    /// and the state after it.
    List(Option<[u8; 16]>, SyncSender<(Listed, VaultState)>),
    /// The end of the process, because no connection can come any more.
    End,
}

/// What this process knows of the vault.
struct Vault {
    state: VaultState,
    /// The open vault, where it is, and the mark of this open. It is there exactly in the state unlocked.
    open: Option<(OpenVault, Place, Opening)>,
}

/// What the names of a vault lead to: its folder, its key file and its database.
#[derive(PartialEq, Eq)]
struct Place {
    /// The device and the number of each of the three. A link counts as itself.
    entries: [(u64, u64); 3],
    /// When somebody last wrote the key file, in seconds and nanoseconds. Nothing holds that file open,
    /// so another one can get its number, and it can be written over under the same number.
    key_written: (i64, i64),
}

impl Vault {
    /// Opens the vault in `folder`. This repairs no damage and deletes no save.
    fn open(folder: &Path) -> Self {
        // Before the open: if something else takes the place in between, the first save is refused and
        // does not go into a file that nobody finds again.
        let place = place_of(folder);
        let opened = kexat_store::open(folder)
            .and_then(|vault| Ok((vault, place.ok_or(StoreError::Storage)?, Opening::default())));
        match opened {
            Ok(open) => Self {
                state: VaultState::Unlocked,
                open: Some(open),
            },
            // The system can refuse something, for example the memory for a key, before the store has
            // looked at the folder. Without an entry of that name there still is no vault (ADR 0060,
            // amendment of 2026-12-31, point 4).
            Err(StoreError::Storage) if is_free(folder) => Self::refused(StoreError::NotFound),
            Err(error) => Self::refused(error),
        }
    }

    /// No open vault, for this reason.
    const fn refused(error: StoreError) -> Self {
        Self {
            state: state_after(error),
            open: None,
        }
    }

    /// Makes a new vault in `folder` and opens it, if there is none. A vault that is there is never
    /// written over, also when it does not open.
    ///
    /// # Errors
    ///
    /// The code for the reply of setup. The state beside it is the one that this call leaves.
    fn setup(&mut self, folder: &Path) -> Result<(), SetupError> {
        match self.state {
            VaultState::Uninitialized => {}
            VaultState::Degraded(_) => return Err(SetupError::VaultLocked),
            // Somebody has deleted or moved the open vault. It is closed before the new one is made, so
            // that SQLite cannot take the files of the new one for its own.
            VaultState::Unlocked if is_free(folder) => *self = Self::refused(StoreError::NotFound),
            VaultState::Unlocked => return Err(SetupError::VaultExists),
        }
        let made = kexat_store::create(folder);
        *self = match made {
            // With a SQLCipher that failed its check or its start the vault is degraded, whatever lies
            // in the folder (ADR 0013, amendments of 2026-12-26, point 2, and of 2026-12-28, point 4).
            // A new open could pass the check and report that there is no vault.
            Err(error @ (StoreError::Guard | StoreError::NotStarted)) => Self::refused(error),
            // Also after an error, which can come when the vault is already in its place.
            _ => Self::open(folder),
        };
        outcome(made, self.state)
    }

    /// Saves a new login in the open vault in `folder`, with the step `add`. `password` holds the password
    /// at its start. The text is checked here and not in the decoder (ADR 0060, amendment of 2026-12-31,
    /// point 2).
    ///
    /// A vault that somebody has deleted or replaced while it was open still takes the save, into a
    /// file that nobody finds again or that no key opens. So the save stands between two looks
    /// ([`in_place`]).
    ///
    /// # Errors
    ///
    /// The code for the reply, with the state beside it that this call leaves:
    ///
    /// - [`CreateError::VaultLocked`] when no vault is open, and when the store finds this one damaged,
    ///   which closes it. Nothing is saved.
    /// - [`CreateError::InvalidRequest`] when the name or the username is not UTF-8 or has a control
    ///   character. Nothing is saved.
    /// - [`CreateError::LoginExists`] when a login with this name and username is there. Nothing is
    ///   saved.
    /// - [`CreateError::StorageError`] when a write failed or the vault is not in its place.
    ///   Nobody knows whether the login is saved. The vault is opened again, which shows its state.
    fn save(
        &mut self,
        folder: &Path,
        login: &NewLogin,
        password: &SecretBuf,
        add: AddLogin,
    ) -> Saved {
        let Some((vault, place, _)) = &mut self.open else {
            return Err(CreateError::VaultLocked);
        };
        let (Some(name), Some(username), Some(password)) = (
            text(&login.name),
            text(&login.username),
            password.expose().get(..login.password_length),
        ) else {
            return Err(CreateError::InvalidRequest);
        };
        match in_place(folder, place, || add(vault, name, username, password)) {
            Ok(id) => Ok(*id.as_bytes()),
            Err(StoreError::LoginExists) => Err(CreateError::LoginExists),
            Err(error) => {
                self.close_after(folder, error);
                Err(match error {
                    StoreError::Storage => CreateError::StorageError,
                    _ => CreateError::VaultLocked,
                })
            }
        }
    }

    /// The part of the list of the open vault in `folder` after the login with the item id `after`, or the
    /// first one. The read stands between two looks ([`in_place`]), so nobody gets a part of
    /// a vault that is no longer there. The mark beside the part lets the caller see that two parts are from
    /// the same open.
    ///
    /// # Errors
    ///
    /// The code for the reply, with the state beside it that this call leaves:
    ///
    /// - [`ListError::VaultLocked`] when no vault is open, and when the store finds this one damaged, which
    ///   closes it.
    /// - [`ListError::StorageError`] when a read failed or the vault is not in its place. The vault is
    ///   opened again, which shows its state.
    fn list(&mut self, folder: &Path, after: Option<[u8; 16]>) -> Listed {
        let Some((vault, place, opening)) = &self.open else {
            return Err(ListError::VaultLocked);
        };
        match in_place(folder, place, || vault.list_logins(after, MOST_LISTED)) {
            Ok((entries, more)) => {
                let listed = |entry: LoginEntry| ListedLogin {
                    id: *entry.item_id.as_bytes(),
                    name: entry.name,
                    username: entry.username,
                };
                let logins = entries.into_iter().map(listed).collect();
                Ok((ListPart { logins, more }, Opening::clone(opening)))
            }
            Err(error) => {
                self.close_after(folder, error);
                Err(match error {
                    StoreError::Storage => ListError::StorageError,
                    _ => ListError::VaultLocked,
                })
            }
        }
    }

    /// Closes the vault after this error of a call on it. After [`StoreError::Storage`] it opens the one in
    /// `folder` again.
    fn close_after(&mut self, folder: &Path, error: StoreError) {
        // It is closed first: a process opens a vault once at a time (`kexat_store::open`).
        self.open = None;
        *self = match error {
            StoreError::Storage => Self::open(folder),
            // This came after the open, which checks every page, or it is a login with a wrong seal. A
            // new open opens no seal of a login, so it would not see the second one.
            _ => Self::refused(error),
        };
    }
}

/// The text of a field, or `None` if it is not UTF-8 or has a control character (ADR 0060, amendment of
/// 2026-12-31, point 2).
fn text(field: &[u8]) -> Option<&str> {
    str::from_utf8(field)
        .ok()
        .filter(|text| !text.contains(char::is_control))
}

/// What the names of the vault in `folder` lead to now, or `None` if one of them leads to nothing.
fn place_of(folder: &Path) -> Option<Place> {
    let key = folder.join(KEY_FILE).symlink_metadata().ok()?;
    let database = folder.join(DATABASE).symlink_metadata().ok()?;
    let folder = folder.symlink_metadata().ok()?;
    Some(Place {
        entries: [&folder, &key, &database].map(|entry| (entry.dev(), entry.ino())),
        key_written: (key.mtime(), key.mtime_nsec()),
    })
}

/// Does a call on the vault only if the one in `folder` is still in this place, and looks again after it.
/// If the vault goes right after the second look, the result is still that of the call.
///
/// # Errors
///
/// [`StoreError::Storage`] when a look finds something else, else the error of the call.
fn in_place<T>(
    folder: &Path,
    place: &Place,
    call: impl FnOnce() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let look = || match place_of(folder) {
        Some(found) if found == *place => Ok(()),
        _ => Err(StoreError::Storage),
    };
    look()?;
    let result = call()?;
    look()?;
    Ok(result)
}

/// Whether nothing has this name. A link has it, also one to nothing.
fn is_free(folder: &Path) -> bool {
    matches!(folder.symlink_metadata(), Err(error) if error.kind() == ErrorKind::NotFound)
}

/// The state of a vault whose open ended with this error (ADR 0060, amendment of 2026-12-31, point 4).
/// Only a name that nothing has counts as no vault.
const fn state_after(error: StoreError) -> VaultState {
    let fault = match error {
        StoreError::NotFound => return VaultState::Uninitialized,
        StoreError::DataMissing(check) => Fault::new(4, check),
        StoreError::Damaged => Fault::new(5, 0),
        StoreError::UnknownFormat => Fault::new(10, 0),
        StoreError::Guard => Fault::new(11, 0),
        StoreError::NotStarted => Fault::new(13, 0),
        // An open never ends with the first three.
        StoreError::Exists
        | StoreError::Leftover
        | StoreError::LoginExists
        | StoreError::NotPrivate
        | StoreError::Storage => None,
    };
    VaultState::Degraded(match fault {
        Some(fault) => fault,
        None => OTHER,
    })
}

/// What setup answers, from the result of `create` and the state that is known after it.
///
/// # Errors
///
/// - [`SetupError::VaultExists`] when an open vault was there before (ADR 0060, amendment of 2027-01-01
///   on a second setup).
/// - [`SetupError::VaultLocked`] when something was there before that does not open, and when SQLCipher
///   failed its check or its start, after which every request gets this answer (ADR 0013, amendment of
///   2026-12-26, point 2).
/// - [`SetupError::StorageError`] when this setup left no vault or one that does not open.
const fn outcome(made: Result<(), StoreError>, state: VaultState) -> Result<(), SetupError> {
    match (made, state) {
        (Err(StoreError::Exists), VaultState::Unlocked) => Err(SetupError::VaultExists),
        // `create` can fail at its last flush, with the whole vault in its place. The open has done
        // that flush again, so the vault is ready.
        (_, VaultState::Unlocked) => Ok(()),
        (
            Err(StoreError::Exists | StoreError::Guard | StoreError::NotStarted),
            VaultState::Degraded(_),
        ) => Err(SetupError::VaultLocked),
        (_, VaultState::Degraded(_) | VaultState::Uninitialized) => Err(SetupError::StorageError),
    }
}

/// Opens the vault in `folder` and does the jobs one after the other, so no two of them run at once.
/// It returns at [`Job::End`], also while connections are still open, and closes the vault before that.
///
/// The caller runs this on the first thread of the process, whose stack has just under 8 MiB on a Mac. A
/// database needs a thread with at least 256 KiB, because a crafted file can use up a smaller stack and
/// end the process (ADR 0013, amendment of 2026-12-31 on the limits of SQLite, point 5).
pub(crate) fn run(folder: &Path, jobs: &Receiver<Job>) {
    run_with(folder, jobs, OpenVault::add_login);
}

/// [`run`] with this step for every save.
pub(crate) fn run_with(folder: &Path, jobs: &Receiver<Job>, add: AddLogin) {
    let mut vault = Vault::open(folder);
    for job in jobs {
        // A connection that has ended has no use for its answer.
        match job {
            Job::State(answer) => {
                let _ = answer.send(vault.state);
            }
            Job::Setup(answer) => {
                let outcome = vault.setup(folder);
                let _ = answer.send((outcome, vault.state));
            }
            Job::Save(login, password, answer) => {
                let outcome = vault.save(folder, &login, &password, add);
                // This wipes the password, before anybody has the answer.
                drop(password);
                let _ = answer.send((outcome, vault.state));
            }
            Job::List(after, answer) => {
                let outcome = vault.list(folder, after);
                let _ = answer.send((outcome, vault.state));
            }
            Job::End => break,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs::{self, File};
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::path::PathBuf;
    use std::sync::mpsc::sync_channel;
    use std::time::SystemTime;

    use kexat_ipc::message::LONGEST_PASSWORD;

    use super::*;
    use crate::run_folder::tests::Home;

    /// The state degraded with these numbers.
    fn degraded(reason: u16, detail: u32) -> VaultState {
        VaultState::Degraded(Fault::new(reason, detail).unwrap())
    }

    /// The place of a vault in a private folder, where nothing is yet.
    pub(crate) fn place(home: &Home) -> PathBuf {
        let folder = home.folder();
        fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
        folder.join(VAULT_FOLDER)
    }

    /// The names of a request, beside a password of this length.
    fn login(name: &[u8], username: &[u8], password_length: usize) -> NewLogin {
        NewLogin {
            name: name.to_vec(),
            username: username.to_vec(),
            password_length,
        }
    }

    /// A buffer as a connection fills it, with a made-up password at its start.
    fn password() -> SecretBuf {
        let mut buffer = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        buffer.expose_mut()[..7].copy_from_slice(b"made up");
        buffer
    }

    /// Saves a login with a made-up password of 7 bytes. Gives back the answer and the state beside it.
    fn save(vault: &mut Vault, folder: &Path, name: &str, username: &str) -> (Saved, VaultState) {
        let login = login(name.as_bytes(), username.as_bytes(), 7);
        let answer = vault.save(folder, &login, &password(), OpenVault::add_login);
        (answer, vault.state)
    }

    /// A vault in `folder` that is open and has no login.
    fn new_vault(folder: &Path) -> Vault {
        let mut vault = Vault::open(folder);
        assert_eq!(vault.setup(folder), Ok(()));
        vault
    }

    #[test]
    fn each_error_of_the_store_has_its_state() {
        let cases = [
            (StoreError::NotFound, VaultState::Uninitialized),
            (StoreError::Damaged, degraded(5, 0)),
            (StoreError::UnknownFormat, degraded(10, 0)),
            (StoreError::Guard, degraded(11, 0)),
            (StoreError::NotStarted, degraded(13, 0)),
            (StoreError::NotPrivate, degraded(12, 0)),
            (StoreError::Storage, degraded(12, 0)),
            (StoreError::Exists, degraded(12, 0)),
            (StoreError::Leftover, degraded(12, 0)),
            (StoreError::LoginExists, degraded(12, 0)),
        ];
        for (error, state) in cases {
            assert_eq!(state_after(error), state, "{error:?}");
        }
        for check in 0..=12 {
            assert_eq!(
                state_after(StoreError::DataMissing(check)),
                degraded(4, check)
            );
        }
    }

    /// A name that the store does not take ends its open as early as a lack of memory, with the same error.
    #[test]
    fn a_refused_open_means_no_vault_only_if_nothing_has_the_name() {
        let home = Home::new("refused");
        let folder = place(&home).with_extension("new");
        let error = kexat_store::open(&folder).err();
        assert_eq!(error, Some(StoreError::Storage));
        assert_eq!(Vault::open(&folder).state, VaultState::Uninitialized);
        symlink("nothing", &folder).unwrap();
        assert_eq!(Vault::open(&folder).state, degraded(12, 0));
    }

    #[test]
    fn the_answer_of_setup_follows_from_the_state_after_it() {
        let (unlocked, damaged) = (VaultState::Unlocked, degraded(5, 0));
        let guard = degraded(11, 0);
        let (exists, storage) = (Err(StoreError::Exists), Err(StoreError::Storage));
        assert_eq!(outcome(exists, unlocked), Err(SetupError::VaultExists));
        assert_eq!(outcome(storage, unlocked), Ok(()));
        assert_eq!(outcome(Ok(()), damaged), Err(SetupError::StorageError));
        let refused = outcome(Err(StoreError::Guard), guard);
        assert_eq!(refused, Err(SetupError::VaultLocked));
    }

    #[test]
    fn a_setup_after_the_open_vault_was_moved_makes_a_new_one() {
        let home = Home::new("moved");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        assert_eq!(vault.setup(&folder), Ok(()));
        assert_eq!(vault.setup(&folder), Err(SetupError::VaultExists));
        let moved = folder.with_file_name("moved");
        fs::rename(&folder, &moved).unwrap();
        assert_eq!(vault.setup(&folder), Ok(()));
        assert_eq!(vault.state, VaultState::Unlocked);
        drop(vault);
        for folder in [folder, moved] {
            assert_eq!(Vault::open(&folder).state, VaultState::Unlocked);
        }
    }

    #[test]
    fn without_an_open_vault_a_save_is_refused_as_locked() {
        let home = Home::new("locked");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        let refused = Err(CreateError::VaultLocked);
        let none = VaultState::Uninitialized;
        assert_eq!(save(&mut vault, &folder, "made up", ""), (refused, none));
        // The state counts before the text, which breaks a rule here.
        assert_eq!(save(&mut vault, &folder, "\n", ""), (refused, none));
        assert!(is_free(&folder));

        // A folder without the files of a vault.
        fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
        let mut vault = Vault::open(&folder);
        let missing = degraded(4, 0);
        assert_eq!(save(&mut vault, &folder, "made up", ""), (refused, missing));
    }

    #[test]
    fn a_pair_is_saved_once_also_after_a_new_open() {
        let home = Home::new("pair");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let (first, state) = save(&mut vault, &folder, "made up", "one");
        assert_eq!(state, VaultState::Unlocked);
        let others = [("made up", "two"), ("made up", ""), ("Made up", "one")];
        for (name, username) in others {
            let (other, _) = save(&mut vault, &folder, name, username);
            assert!(other.is_ok(), "{name} {username}");
            assert_ne!(other, first, "{name} {username}");
        }
        drop(vault);
        let mut vault = Vault::open(&folder);
        let exists = (Err(CreateError::LoginExists), VaultState::Unlocked);
        for (name, username) in [("made up", "one")].into_iter().chain(others) {
            let again = save(&mut vault, &folder, name, username);
            assert_eq!(again, exists, "{name} {username}");
        }
    }

    #[test]
    fn a_text_that_breaks_a_rule_is_refused_and_the_vault_stays_open() {
        let home = Home::new("text");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let invalid = Err(CreateError::InvalidRequest);
        // The ends of both ranges of control characters, a line end, and bytes that are no UTF-8.
        let wrong: [&[u8]; 7] = [
            b"a\0",
            b"a\nb",
            b"\x1f",
            b"\x7f",
            "\u{80}".as_bytes(),
            "\u{9f}".as_bytes(),
            b"a\xff",
        ];
        for text in wrong {
            for login in [login(text, b"made up", 7), login(b"made up", text, 7)] {
                let answer = vault.save(&folder, &login, &password(), OpenVault::add_login);
                assert_eq!(answer, invalid, "{text:?}");
                assert_eq!(vault.state, VaultState::Unlocked);
            }
        }
        // More than the buffer holds, which the decoder never says.
        let login = login(b"made up", b"", LONGEST_PASSWORD.saturating_add(1));
        assert_eq!(
            vault.save(&folder, &login, &password(), OpenVault::add_login),
            invalid
        );

        // The neighbours of the two ranges, and letters of other languages.
        for text in [" ~\u{a0}", "Müller 日本"] {
            let (answer, _) = save(&mut vault, &folder, text, text);
            assert!(answer.is_ok(), "{text}");
        }
    }

    #[test]
    fn a_save_into_a_deleted_vault_is_an_error_and_a_setup_makes_a_new_one() {
        let home = Home::new("deleted");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        fs::remove_dir_all(&folder).unwrap();
        let none = VaultState::Uninitialized;
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), none));
        assert!(is_free(&folder));
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::VaultLocked), none));

        assert_eq!(vault.setup(&folder), Ok(()));
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
    }

    #[test]
    fn a_save_into_a_replaced_vault_is_an_error_and_the_next_one_goes_into_the_new_vault() {
        let home = Home::new("replaced");
        let folder = place(&home);
        let (moved, other) = (
            folder.with_file_name("moved"),
            folder.with_file_name("other"),
        );
        let mut vault = new_vault(&folder);
        kexat_store::create(&other).unwrap();
        fs::rename(&folder, &moved).unwrap();
        fs::rename(&other, &folder).unwrap();
        let answer = save(&mut vault, &folder, "made up", "");
        let unlocked = VaultState::Unlocked;
        assert_eq!(answer, (Err(CreateError::StorageError), unlocked));
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
        drop(vault);

        let exists = Err(CreateError::LoginExists);
        let mut vault = Vault::open(&folder);
        assert_eq!(save(&mut vault, &folder, "made up", "").0, exists);
        drop(vault);
        // Nothing went into the vault that was moved away.
        let mut vault = Vault::open(&moved);
        assert!(save(&mut vault, &moved, "made up", "").0.is_ok());
    }

    /// The folder is the same one, but the next open would not find the login.
    #[test]
    fn a_save_without_a_file_of_the_vault_is_an_error() {
        for file in [KEY_FILE, DATABASE] {
            let home = Home::new(file);
            let folder = place(&home);
            let mut vault = new_vault(&folder);
            fs::remove_file(folder.join(file)).unwrap();
            let answer = save(&mut vault, &folder, "made up", "");
            let missing = degraded(4, 0);
            let refused = (Err(CreateError::StorageError), missing);
            assert_eq!(answer, refused, "{file}");
            let answer = save(&mut vault, &folder, "made up", "");
            assert_eq!(answer, (Err(CreateError::VaultLocked), missing), "{file}");
        }
    }

    #[test]
    fn a_save_beside_another_key_file_is_an_error() {
        let home = Home::new("key");
        let folder = place(&home);
        let other = folder.with_file_name("other");
        kexat_store::create(&other).unwrap();
        let mut vault = new_vault(&folder);
        let key = folder.join(KEY_FILE);
        let own = folder.with_file_name("own");
        fs::rename(&key, &own).unwrap();
        fs::rename(other.join(KEY_FILE), &key).unwrap();
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), degraded(5, 0)));

        // Written over, so the number of the file stays. The time is set, because the clock of a file
        // system can be coarse.
        fs::rename(&own, &key).unwrap();
        let mut vault = Vault::open(&folder);
        assert_eq!(vault.state, VaultState::Unlocked);
        fs::write(&key, b"made up").unwrap();
        let file = File::options().write(true).open(&key).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), degraded(4, 7)));
    }

    /// The store opens no vault behind a link.
    #[test]
    fn a_save_through_a_link_to_the_moved_vault_is_an_error() {
        let home = Home::new("moved-link");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let moved = folder.with_file_name("moved");
        fs::rename(&folder, &moved).unwrap();
        symlink(&moved, &folder).unwrap();
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), degraded(12, 0)));
        // Nothing was saved.
        let mut vault = Vault::open(&moved);
        assert!(save(&mut vault, &moved, "made up", "").0.is_ok());
    }

    #[test]
    fn a_vault_that_goes_during_a_write_makes_it_an_error() {
        let home = Home::new("during");
        let folder = place(&home);
        drop(new_vault(&folder));
        let place = place_of(&folder).unwrap();
        assert_eq!(in_place(&folder, &place, || Ok(7)), Ok(7));
        let error = in_place(&folder, &place, || Err::<(), _>(StoreError::Damaged));
        assert_eq!(error, Err(StoreError::Damaged));

        let moved = folder.with_file_name("moved");
        let mut is_done = false;
        let written = in_place(&folder, &place, || {
            fs::rename(&folder, &moved).unwrap();
            is_done = true;
            Ok(())
        });
        assert_eq!(written, Err(StoreError::Storage));
        assert!(is_done);
        // Now the first look finds it, and there is no write.
        let refused = in_place(&folder, &place, || -> Result<(), _> { panic!("a write") });
        assert_eq!(refused, Err(StoreError::Storage));
    }

    /// The list of a whole vault with few logins: the name and the username of each, sorted, and the state
    /// beside it.
    fn list(
        vault: &mut Vault,
        folder: &Path,
    ) -> (Result<Vec<(String, String)>, ListError>, VaultState) {
        let answer = vault.list(folder, None).map(|(part, _)| {
            assert!(!part.more);
            let texts = part
                .logins
                .into_iter()
                .map(|login| (login.name, login.username));
            let mut texts: Vec<_> = texts.collect();
            texts.sort_unstable();
            texts
        });
        (answer, vault.state)
    }

    #[test]
    fn the_list_has_every_login_of_the_open_vault() {
        let home = Home::new("list");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        let locked = Err(ListError::VaultLocked);
        assert_eq!(
            list(&mut vault, &folder),
            (locked, VaultState::Uninitialized)
        );
        let mut vault = new_vault(&folder);
        assert_eq!(
            list(&mut vault, &folder),
            (Ok(vec![]), VaultState::Unlocked)
        );
        let logins = [("made up", ""), ("made up", "me"), ("made up too", "me")];
        for (name, username) in logins {
            assert!(save(&mut vault, &folder, name, username).0.is_ok());
        }
        let logins = logins.map(|(name, username)| (name.to_owned(), username.to_owned()));
        let all = (Ok(logins.to_vec()), VaultState::Unlocked);
        assert_eq!(list(&mut vault, &folder), all);
        drop(vault);
        assert_eq!(list(&mut Vault::open(&folder), &folder), all);
    }

    #[test]
    fn the_list_of_a_deleted_vault_is_an_error() {
        let home = Home::new("list-deleted");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
        fs::remove_dir_all(&folder).unwrap();
        for error in [ListError::StorageError, ListError::VaultLocked] {
            let refused = (Err(error), VaultState::Uninitialized);
            assert_eq!(list(&mut vault, &folder), refused);
        }
    }

    /// An open vault with one login, and a damaged page in its file. Gives back the whole file too.
    fn damaged_vault(folder: &Path) -> (Vault, Vec<u8>) {
        let vault = new_vault(folder);
        // The open has left every page in the memory of its connection, where no damage of the file
        // shows. A save of another connection makes SQLite drop these pages. That save also empties the
        // write-ahead log, so the next read of a page comes from the file. Two open vaults at once can
        // cost SQLite its locks, which only matter to another process, and none is here.
        let mut second = Vault::open(folder);
        assert!(save(&mut second, folder, "made up", "").0.is_ok());
        drop(second);
        let file = folder.join(DATABASE);
        let whole = fs::read(&file).unwrap();
        let mut damaged = whole.clone();
        // A byte in the last page, which is the one of the logins.
        let place = damaged.len().checked_sub(2_000).unwrap();
        damaged[place] ^= 1;
        fs::write(&file, &damaged).unwrap();
        (vault, whole)
    }

    /// The damage comes after the open, which checks every page, so the list has to find it.
    #[test]
    fn a_list_that_finds_damage_closes_the_vault() {
        let home = Home::new("list-damage");
        let folder = place(&home);
        let (mut vault, whole) = damaged_vault(&folder);
        let refused = (Err(ListError::VaultLocked), degraded(5, 0));
        assert_eq!(list(&mut vault, &folder), refused);
        // The vault stays closed, also when its file is whole again.
        fs::write(folder.join(DATABASE), whole).unwrap();
        assert_eq!(list(&mut vault, &folder), refused);
    }

    /// The same for a save.
    #[test]
    fn a_save_that_finds_damage_closes_the_vault() {
        let home = Home::new("damage");
        let folder = place(&home);
        let (mut vault, whole) = damaged_vault(&folder);
        let refused = (Err(CreateError::VaultLocked), degraded(5, 0));
        assert_eq!(save(&mut vault, &folder, "other", ""), refused);

        // The vault stays closed, also when its file is whole again.
        fs::write(folder.join(DATABASE), &whole).unwrap();
        assert_eq!(save(&mut vault, &folder, "other", ""), refused);
        assert_eq!(vault.setup(&folder), Err(SetupError::VaultLocked));
        // The refused saves left nothing.
        let mut vault = Vault::open(&folder);
        assert!(save(&mut vault, &folder, "other", "").0.is_ok());
    }

    #[test]
    fn the_end_waits_for_the_setup_before_it_and_not_for_a_connection() {
        let home = Home::new("end");
        let folder = place(&home);
        // `jobs` stays open, like that of a connection that waits for its next request.
        let (jobs, inbox) = sync_channel(2);
        let (answer, result) = sync_channel(1);
        jobs.send(Job::Setup(answer)).unwrap();
        jobs.send(Job::End).unwrap();
        run(&folder, &inbox);
        assert_eq!(result.recv(), Ok((Ok(()), VaultState::Unlocked)));
        assert_eq!(Vault::open(&folder).state, VaultState::Unlocked);
    }
}
