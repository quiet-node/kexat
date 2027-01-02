//! The vault, which belongs to one thread (ADR 0055, item 5). That thread never touches a socket.

use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender};

use kexat_crypto::equal_bytes;
use kexat_ipc::message::{
    CreateError, Edited, Fault, LONGEST_PASSWORD, ListError, ListPart, ListedLogin, MOST_LISTED,
    NewLogin, Revealed, SetupError, Target, VaultState,
};
use kexat_store::{DATABASE, FoundLogin, ItemId, KEY_FILE, LoginEntry, OpenVault, StoreError};
use kexat_sys::SecretBuf;

/// The folder of the vault in the folder of Kexat. Only `kexat_store::create` makes it.
pub(crate) const VAULT_FOLDER: &str = "vault";

/// The fault for any cause without a reason of its own (ADR 0060, amendment of 2026-12-31, point 4).
const OTHER: Fault = Fault::new(12, 0).unwrap();

/// The answer to a save: the 16 bytes of the new item id, or the code for the reply.
pub(crate) type Saved = Result<[u8; 16], CreateError>;

/// The answer to a request for the list: a part of it with the place of the vault that it is from, or the
/// code for the reply.
pub(crate) type Listed = Result<(ListPart, Place), ListError>;

/// The answer to a request to show a login: what was found, with the password if it is one login, or the code
/// for the reply.
pub(crate) type Shown = Result<(Revealed, Option<SecretBuf>), ListError>;

/// The answer to a request to change or delete a login: what came of it, or the code for the reply.
pub(crate) type Changed = Result<Edited, ListError>;

/// The step that saves a name, a username and a password.
type AddLogin = fn(&mut OpenVault, &str, &str, &[u8]) -> Result<ItemId, StoreError>;

/// The step that reads the logins after this item id, at most so many, and whether more follow.
type ListLogins =
    fn(&OpenVault, Option<[u8; 16]>, usize) -> Result<(Vec<LoginEntry>, bool), StoreError>;

/// The step that finds the login with this name and this username, or any username. Of several logins it gives
/// at most so many usernames, or none.
type FindLogin = fn(&OpenVault, &[u8], Option<&[u8]>, usize) -> Result<FoundLogin, StoreError>;

/// The step that replaces the password of the login with this name and this username. If the request does not
/// name it in full, the step gives at most so many usernames, or none.
type ChangePassword = fn(
    &mut OpenVault,
    &[u8],
    Option<&[u8]>,
    &[u8],
    usize,
) -> Result<kexat_store::Edited, StoreError>;

/// The same for the step that deletes the login.
type DeleteLogin =
    fn(&mut OpenVault, &[u8], Option<&[u8]>, usize) -> Result<kexat_store::Edited, StoreError>;

/// The steps of the store: those of [`STORE`], or a test in front of some of them.
pub(crate) struct Steps {
    pub(crate) look: fn(&Path) -> Result<(), StoreError>,
    pub(crate) create: fn(&Path, SecretBuf, usize) -> Result<(), StoreError>,
    pub(crate) open: fn(&Path, SecretBuf, usize) -> Result<OpenVault, StoreError>,
    pub(crate) add: AddLogin,
    pub(crate) list: ListLogins,
    pub(crate) find: FindLogin,
    pub(crate) change: ChangePassword,
    pub(crate) delete: DeleteLogin,
}

/// The steps as the store has them, the only ones outside the tests.
pub(crate) const STORE: Steps = Steps {
    look: kexat_store::look,
    create: kexat_store::create,
    open: kexat_store::open,
    add: OpenVault::add_login,
    list: OpenVault::list_logins,
    find: OpenVault::find_by_name,
    change: OpenVault::change_password,
    delete: OpenVault::delete_login,
};

/// An entry of the master password or of a new password, in the locked buffer that the connection has read it
/// into. The master password moves with that buffer into the step that runs Argon2id, which wipes it (ADR 0008,
/// amendment of 2027-01-01, point 9).
pub(crate) struct Entry {
    /// The buffer, which holds the password at its start.
    pub(crate) buffer: SecretBuf,
    /// The number of bytes of the password.
    pub(crate) length: usize,
}

impl Entry {
    /// Whether both entries are the same, in constant time. Only their lengths can show (ADR 0045,
    /// amendment of 2027-01-01).
    fn equals(&self, other: &Self) -> bool {
        let typed = self.buffer.expose().get(..self.length);
        let again = other.buffer.expose().get(..other.length);
        matches!((typed, again), (Some(typed), Some(again)) if equal_bytes(typed, again))
    }
}

/// What a connection asks the vault for, with the way back for the answer.
pub(crate) enum Job {
    /// The state of the vault.
    State(SyncSender<VaultState>),
    /// A new vault, with the two entries of its master password. The answer is the outcome, and the state
    /// after it.
    Setup(
        Entry,
        Entry,
        SyncSender<(Result<(), SetupError>, VaultState)>,
    ),
    /// A new login, with its password in the locked buffer that the connection has read it into, and the
    /// master password. The answer is the outcome, and the state after it.
    Save(NewLogin, SecretBuf, Entry, SyncSender<(Saved, VaultState)>),
    /// The part of the list after the login with this item id, or the first one, with the place that the
    /// connection keeps of the first part and the master password. The answer is the outcome, and the state
    /// after it.
    List(
        Option<[u8; 16]>,
        Option<Place>,
        Entry,
        SyncSender<(Listed, VaultState)>,
    ),
    /// The login with this name and this username, or the only one with this name, and the master password.
    /// The answer is the outcome, and the state after it.
    Reveal(Target, Entry, SyncSender<(Shown, VaultState)>),
    /// The login to change, with the two entries of its new password, or to delete without them, and the master
    /// password. The answer is the outcome, and the state after it.
    Edit(
        Target,
        Option<[Entry; 2]>,
        Entry,
        SyncSender<(Changed, VaultState)>,
    ),
    /// The end of the process, because no connection can come any more.
    End,
}

/// What this process knows of the vault. Between two requests no vault is open (ADR 0060, amendment of
/// 2027-01-01 on the master password, point 4).
///
/// An open vault is dropped before the next look: a look closes the files of the vault again, and SQLite
/// loses its locks on a file when another handle to it closes in the same process.
struct Vault {
    /// The state after the last request, which goes beside its answer. Every request looks anew.
    state: VaultState,
    /// Whether SQLCipher has failed its check or its start, which is final for the process (the same point).
    /// The store would check again after a failed check.
    sqlcipher_failed: bool,
    steps: Steps,
}

/// What the names of a vault lead to: its folder, its key file and its database.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Place {
    /// The device and the number of each of the three. A link counts as itself.
    entries: [(u64, u64); 3],
    /// When somebody last wrote the key file, in seconds and nanoseconds. Nothing holds that file open,
    /// so another one can get its number, and it can be written over under the same number.
    key_written: (i64, i64),
}

impl Vault {
    /// Nothing is known before the first look.
    const fn new(steps: Steps) -> Self {
        Self {
            state: VaultState::Uninitialized,
            sqlcipher_failed: false,
            steps,
        }
    }

    /// Looks whether a vault is in `folder`. It needs neither the password nor a key, and repairs nothing.
    fn look(&mut self, folder: &Path) {
        if self.sqlcipher_failed {
            return;
        }
        match (self.steps.look)(folder) {
            Ok(()) => self.state = VaultState::Locked,
            Err(error) => self.refuse(folder, error),
        }
    }

    /// Keeps the state that this error of the store stands for.
    fn refuse(&mut self, folder: &Path, error: StoreError) {
        self.sqlcipher_failed = matches!(error, StoreError::Guard | StoreError::NotStarted);
        self.state = state_after(match error {
            // The system can refuse something, for example the memory for a key, before the store has
            // looked at the folder. Without an entry of that name there still is no vault (ADR 0060,
            // amendment of 2026-12-31, point 4).
            StoreError::Storage if is_free(folder) => StoreError::NotFound,
            _ => error,
        });
    }

    /// Makes a new vault in `folder`, if there is none. A vault that is there is never written over, also
    /// when it does not open (ADR 0060, amendment of 2027-01-01 on the master password, point 6).
    ///
    /// # Errors
    ///
    /// The code for the reply of setup. The state beside it is the one that this call leaves.
    fn setup(&mut self, folder: &Path, entry: Entry, again: Entry) -> Result<(), SetupError> {
        self.look(folder);
        match self.state {
            VaultState::Uninitialized => {}
            VaultState::Degraded(_) => return Err(SetupError::VaultLocked),
            VaultState::Locked => return Err(SetupError::VaultExists),
        }
        // Before Argon2id and before anything is written.
        if !entry.equals(&again) {
            return Err(SetupError::EntriesDiffer);
        }
        let mut made = (self.steps.create)(folder, entry.buffer, entry.length);
        match made {
            Ok(()) => self.state = VaultState::Locked,
            // With a SQLCipher that failed its check or its start the vault is degraded, whatever lies
            // in the folder (ADR 0013, amendments of 2026-12-26, point 2, and of 2026-12-28, point 4).
            // A new look could pass the check and report that there is no vault.
            Err(error @ (StoreError::Guard | StoreError::NotStarted)) => self.refuse(folder, error),
            Err(_) => self.look(folder),
        }
        // `create` can fail at its last flush, with the whole vault in its place. The open does that flush
        // again, so the vault is ready if it opens.
        if self.state == VaultState::Locked && !matches!(made, Ok(()) | Err(StoreError::Exists)) {
            // For this open the second entry has stayed (ADR 0008, amendment of 2027-01-01, point 9).
            made = (self.steps.open)(folder, again.buffer, again.length).map(drop);
            if let Err(error) = made {
                self.refuse(folder, error);
            }
        }
        if self.sqlcipher_failed {
            return Err(SetupError::VaultLocked);
        }
        outcome(made, self.state)
    }

    /// Saves a new login in the vault in `folder`. `password` holds the password at its start. The text is
    /// checked here and not in the decoder (ADR 0060, amendment of 2026-12-31, point 2).
    ///
    /// A vault that somebody deletes or replaces while it is open still takes the save, into a
    /// file that nobody finds again or that no key opens. So the save stands between two looks
    /// ([`in_place`]).
    ///
    /// # Errors
    ///
    /// The code for the reply, with the state beside it that this call leaves:
    ///
    /// - [`CreateError::VaultLocked`] when no vault is there or it does not open, and when the store finds
    ///   it damaged. Nothing is saved.
    /// - [`CreateError::KeyNotOpened`] when the password is not that of the vault. Nothing is saved.
    /// - [`CreateError::InvalidRequest`] when the name or the username is not UTF-8 or has a control
    ///   character. Nothing is saved.
    /// - [`CreateError::LoginExists`] when a login with this name and username is there. Nothing is
    ///   saved.
    /// - [`CreateError::StorageError`] when a write failed or the vault is not in its place.
    ///   Nobody knows whether the login is saved. The state is that of a new look.
    fn save(
        &mut self,
        folder: &Path,
        login: &NewLogin,
        password: &SecretBuf,
        entry: Entry,
    ) -> Saved {
        self.look(folder);
        if self.state != VaultState::Locked {
            return Err(CreateError::VaultLocked);
        }
        let (Some(name), Some(username), Some(password)) = (
            text(&login.name),
            text(&login.username),
            password.expose().get(..login.password_length),
        ) else {
            return Err(CreateError::InvalidRequest);
        };
        // Before the open: if something else takes the place in between, the save is refused and does not
        // go into a file that nobody finds again.
        let Some(place) = place_of(folder) else {
            self.look(folder);
            return Err(CreateError::StorageError);
        };
        let mut vault = match (self.steps.open)(folder, entry.buffer, entry.length) {
            Ok(vault) => vault,
            Err(StoreError::KeyNotOpened) => return Err(CreateError::KeyNotOpened),
            Err(error) => {
                self.refuse(folder, error);
                return Err(CreateError::VaultLocked);
            }
        };
        let add = self.steps.add;
        let saved = in_place(folder, &place, || add(&mut vault, name, username, password));
        drop(vault);
        match saved {
            Ok(id) => Ok(*id.as_bytes()),
            Err(StoreError::LoginExists) => Err(CreateError::LoginExists),
            Err(error) => {
                self.state_of_failed(folder, error);
                Err(match error {
                    StoreError::Storage => CreateError::StorageError,
                    _ => CreateError::VaultLocked,
                })
            }
        }
    }

    /// The part of the list of the vault in `folder` after the login with the item id `after`, or the
    /// first one. The read stands between two looks ([`in_place`]), so nobody gets a part of
    /// a vault that is no longer there.
    ///
    /// `kept` is the place of the first part of the list. A later part comes only from there, because a list
    /// of two vaults would be true for none. Else the vault is not opened, so Argon2id does not run (ADR
    /// 0060, amendment of 2027-01-01 on the master password, point 8).
    ///
    /// # Errors
    ///
    /// The code for the reply, with the state beside it that this call leaves:
    ///
    /// - [`ListError::VaultLocked`] when no vault is there or it does not open, and when the store finds it
    ///   damaged.
    /// - [`ListError::KeyNotOpened`] when the password is not that of the vault.
    /// - [`ListError::StorageError`] when a read failed or the vault is not in its place, which for a later
    ///   part is `kept`. The state is that of a new look.
    fn list(
        &mut self,
        folder: &Path,
        after: Option<[u8; 16]>,
        kept: Option<&Place>,
        entry: Entry,
    ) -> Listed {
        let list = self.steps.list;
        let is_expected = |place: &Place| after.is_none() || kept == Some(place);
        let read = |vault: &mut OpenVault| list(vault, after, MOST_LISTED);
        let ((entries, more), place) = self.with_open(folder, entry, is_expected, read)?;
        let listed = |entry: LoginEntry| ListedLogin {
            id: *entry.item_id.as_bytes(),
            name: entry.name,
            username: entry.username,
        };
        let logins = entries.into_iter().map(listed).collect();
        Ok((ListPart { logins, more }, place))
    }

    /// The login with this name and this username in the vault in `folder`, with its password, or the
    /// usernames of several logins with the name. `None` is any username.
    ///
    /// # Errors
    ///
    /// As [`Self::list`], for the first part. A password that is too long for the reply counts as damage
    /// (ADR 0060, amendment "`reveal` in 0.0.1", point 4).
    fn reveal(&mut self, folder: &Path, target: &Target, entry: Entry) -> Shown {
        let find = self.steps.find;
        let (name, username) = (&target.name, target.username.as_deref());
        let read = |vault: &mut OpenVault| match find(vault, name, username, MOST_LISTED)? {
            FoundLogin::One { password, .. } if password.expose().len() > LONGEST_PASSWORD => {
                Err(StoreError::Damaged)
            }
            found => Ok(found),
        };
        let (found, _) = self.with_open(folder, entry, |_| true, read)?;
        Ok(match found {
            FoundLogin::None => (Revealed::None, None),
            FoundLogin::One { username, password } => {
                let password_length = password.expose().len();
                let one = Revealed::One {
                    username,
                    password_length,
                };
                (one, Some(password))
            }
            FoundLogin::Several(usernames) => (Revealed::Several(usernames), None),
        })
    }

    /// Replaces the password of the login that `target` names in the vault in `folder`, or deletes that login
    /// without a new password. Nothing is changed if the two entries of that password differ, or if the target
    /// does not name one login in full (ADR 0060, amendment "`set_value` and `delete_item` in 0.0.1", points 2
    /// and 3).
    ///
    /// # Errors
    ///
    /// As [`Self::list`], for the first part. Only after [`ListError::StorageError`] can the login be changed
    /// all the same.
    fn edit(
        &mut self,
        folder: &Path,
        target: &Target,
        passwords: Option<&[Entry; 2]>,
        entry: Entry,
    ) -> Changed {
        // Before Argon2id and before the vault is opened, as in `setup`.
        if passwords.is_some_and(|[new, again]| !new.equals(again)) {
            self.look(folder);
            return match self.state {
                VaultState::Locked => Ok(Edited::EntriesDiffer),
                _ => Err(ListError::VaultLocked),
            };
        }
        let (change, delete) = (self.steps.change, self.steps.delete);
        let (name, username) = (&target.name, target.username.as_deref());
        let call = |vault: &mut OpenVault| match passwords {
            Some([Entry { buffer, length }, _]) => {
                let new = buffer.expose().get(..*length).ok_or(StoreError::Storage)?;
                change(vault, name, username, new, MOST_LISTED)
            }
            None => delete(vault, name, username, MOST_LISTED),
        };
        let (edited, _) = self.with_open(folder, entry, |_| true, call)?;
        Ok(match edited {
            kexat_store::Edited::Done => Edited::Done,
            kexat_store::Edited::NoLogin => Edited::NoLogin,
            kexat_store::Edited::NotInFull(usernames) => Edited::NotInFull(usernames),
        })
    }

    /// Opens the vault in `folder` for one call, and closes it again. Gives the place of the
    /// vault too. Without the place that `is_expected` takes, the vault is not opened.
    ///
    /// # Errors
    ///
    /// Those of [`Self::list`], which are the same for every call that goes through here.
    fn with_open<T>(
        &mut self,
        folder: &Path,
        entry: Entry,
        is_expected: impl FnOnce(&Place) -> bool,
        call: impl FnOnce(&mut OpenVault) -> Result<T, StoreError>,
    ) -> Result<(T, Place), ListError> {
        self.look(folder);
        if self.state != VaultState::Locked {
            return Err(ListError::VaultLocked);
        }
        // Before the open, as in `save`.
        let Some(place) = place_of(folder).filter(is_expected) else {
            self.look(folder);
            return Err(ListError::StorageError);
        };
        let mut vault = match (self.steps.open)(folder, entry.buffer, entry.length) {
            Ok(vault) => vault,
            Err(StoreError::KeyNotOpened) => return Err(ListError::KeyNotOpened),
            Err(error) => {
                self.refuse(folder, error);
                return Err(ListError::VaultLocked);
            }
        };
        let found = in_place(folder, &place, || call(&mut vault));
        drop(vault);
        match found {
            Ok(found) => Ok((found, place)),
            Err(error) => {
                self.state_of_failed(folder, error);
                Err(match error {
                    StoreError::Storage => ListError::StorageError,
                    _ => ListError::VaultLocked,
                })
            }
        }
    }

    /// Keeps the state after this error of a call on the vault, which is closed again. After
    /// [`StoreError::Storage`] it is that of a new look.
    fn state_of_failed(&mut self, folder: &Path, error: StoreError) {
        match error {
            StoreError::Storage => self.look(folder),
            // This came after the open, which checks every page, or it is a login with a wrong seal. A
            // look would see neither.
            _ => self.refuse(folder, error),
        }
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

/// The state of a vault whose look or open ended with this error (ADR 0060, amendment of 2026-12-31,
/// point 4). Only a name that nothing has counts as no vault.
const fn state_after(error: StoreError) -> VaultState {
    let fault = match error {
        StoreError::NotFound => return VaultState::Uninitialized,
        // A wrong password says nothing against the vault.
        StoreError::KeyNotOpened => return VaultState::Locked,
        StoreError::DataMissing(check) => Fault::new(4, check),
        StoreError::Damaged => Fault::new(5, 0),
        StoreError::UnknownFormat => Fault::new(10, 0),
        StoreError::Guard => Fault::new(11, 0),
        StoreError::NotStarted => Fault::new(13, 0),
        // A look and an open never end with the first three.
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

/// What setup answers, from the result of `create`, or of the open after it, and the state that is known
/// then.
///
/// # Errors
///
/// - [`SetupError::VaultExists`] when a vault is there that this setup did not make (ADR 0060, amendment
///   of 2027-01-01 on a second setup).
/// - [`SetupError::VaultLocked`] when something was there before that is no whole vault.
/// - [`SetupError::StorageError`] when this setup left no vault or one that does not open.
const fn outcome(made: Result<(), StoreError>, state: VaultState) -> Result<(), SetupError> {
    match (made, state) {
        (Err(StoreError::Exists | StoreError::KeyNotOpened), VaultState::Locked) => {
            Err(SetupError::VaultExists)
        }
        (_, VaultState::Locked) => Ok(()),
        (Err(StoreError::Exists), VaultState::Degraded(_)) => Err(SetupError::VaultLocked),
        (_, VaultState::Degraded(_) | VaultState::Uninitialized) => Err(SetupError::StorageError),
    }
}

/// Does the jobs on the vault in `folder` one after the other, so no two of them run at once, and only one
/// Argon2id. It returns at [`Job::End`], also while connections are still open.
///
/// The caller runs this on the first thread of the process, whose stack has just under 8 MiB on a Mac. A
/// database needs a thread with at least 256 KiB, because a crafted file can use up a smaller stack and
/// end the process (ADR 0013, amendment of 2026-12-31 on the limits of SQLite, point 5).
pub(crate) fn run(folder: &Path, jobs: &Receiver<Job>) {
    run_with(folder, jobs, STORE);
}

/// [`run`] with these steps of the store.
pub(crate) fn run_with(folder: &Path, jobs: &Receiver<Job>, steps: Steps) {
    let mut vault = Vault::new(steps);
    for job in jobs {
        // A connection that has ended has no use for its answer. Each call wipes the entries of the master
        // password that it gets before it returns, so before anybody has the answer.
        match job {
            Job::State(answer) => {
                vault.look(folder);
                let _ = answer.send(vault.state);
            }
            Job::Setup(entry, again, answer) => {
                let outcome = vault.setup(folder, entry, again);
                let _ = answer.send((outcome, vault.state));
            }
            Job::Save(login, password, entry, answer) => {
                let outcome = vault.save(folder, &login, &password, entry);
                // This wipes the password, before anybody has the answer.
                drop(password);
                let _ = answer.send((outcome, vault.state));
            }
            Job::List(after, kept, entry, answer) => {
                let outcome = vault.list(folder, after, kept.as_ref(), entry);
                let _ = answer.send((outcome, vault.state));
            }
            Job::Reveal(target, entry, answer) => {
                // The password goes to the connection in its locked buffer. If nobody takes the answer, this
                // wipes it.
                let outcome = vault.reveal(folder, &target, entry);
                let _ = answer.send((outcome, vault.state));
            }
            Job::Edit(target, passwords, entry, answer) => {
                let outcome = vault.edit(folder, &target, passwords.as_ref(), entry);
                // As for a save.
                drop(passwords);
                let _ = answer.send((outcome, vault.state));
            }
            Job::End => break,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::fs::{self, File};
    use std::mem;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::path::PathBuf;
    use std::sync::mpsc::sync_channel;
    use std::time::SystemTime;

    use kexat_ipc::message::LONGEST_PASSWORD;
    use kexat_types::LONGEST_MASTER_PASSWORD;

    use super::*;
    use crate::run_folder::tests::Home;

    /// The made-up master password of every vault in these tests, and another one.
    pub(crate) const MASTER: &[u8] = b"made-up master password";
    pub(crate) const WRONG: &[u8] = b"made-up wrong password";

    type Open = fn(&Path, SecretBuf, usize) -> Result<OpenVault, StoreError>;

    /// What happens to a file or folder of a vault.
    type Change = fn(&Path);

    /// One request, with its expected answer.
    type Ask = fn(&mut Vault, &Path);

    /// Steps of which none may run.
    const NO_STEP: Steps = Steps {
        look: |_| panic!("a look"),
        create: |_, _, _| panic!("a create"),
        open: |_, _, _| panic!("an open"),
        add: |_, _, _, _| panic!("a save"),
        list: |_, _, _| panic!("a read"),
        find: |_, _, _, _| panic!("a search"),
        change: |_, _, _, _, _| panic!("a change"),
        delete: |_, _, _, _| panic!("a delete"),
    };

    thread_local! {
        /// What happens once to the vault in this folder when a request gets to this point.
        static CHANGE: Cell<Option<(&'static str, PathBuf, Change)>> = const { Cell::new(None) };
    }

    /// Lets `change` happen when the next request gets to this point of [`CHANGED`].
    fn change_at(point: &'static str, folder: &Path, change: Change) {
        CHANGE.set(Some((point, folder.to_owned(), change)));
    }

    /// Makes the change that is set for this point.
    fn reach(point: &str) {
        match CHANGE.take() {
            Some((at, folder, change)) if at == point => change(&folder),
            other => CHANGE.set(other),
        }
    }

    /// The steps of the store, with the points where a test can change the files of the vault.
    const CHANGED: Steps = Steps {
        look: |folder| {
            let found = kexat_store::look(folder);
            reach("after the look");
            found
        },
        open: |folder, password, length| {
            reach("before the open");
            let opened = kexat_store::open(folder, password, length);
            reach("after the open");
            opened
        },
        add: |vault, name, username, password| {
            let saved = vault.add_login(name, username, password);
            reach("after the call");
            saved
        },
        list: |vault, after, most| {
            let found = vault.list_logins(after, most);
            reach("after the call");
            found
        },
        find: |vault, name, username, most| {
            let found = vault.find_by_name(name, username, most);
            reach("after the call");
            found
        },
        change: |vault, name, username, password, most| {
            let changed = vault.change_password(name, username, password, most);
            reach("after the call");
            changed
        },
        delete: |vault, name, username, most| {
            let deleted = vault.delete_login(name, username, most);
            reach("after the call");
            deleted
        },
        ..STORE
    };

    impl Vault {
        /// What the process knows of the vault in `folder` after a look.
        fn open(folder: &Path) -> Self {
            let mut vault = Self::new(CHANGED);
            vault.look(folder);
            vault
        }
    }

    /// A buffer as a connection fills it, with this entry.
    fn entry(text: &[u8]) -> Entry {
        let mut buffer = SecretBuf::new(LONGEST_MASTER_PASSWORD).unwrap();
        buffer.expose_mut()[..text.len()].copy_from_slice(text);
        let length = text.len();
        Entry { buffer, length }
    }

    /// Asks for a new vault, with the same entry twice.
    fn setup(vault: &mut Vault, folder: &Path) -> Result<(), SetupError> {
        vault.setup(folder, entry(MASTER), entry(MASTER))
    }

    /// Saves logins with these names, all in one open of the vault, so Argon2id runs once. No request has the
    /// vault open meanwhile.
    pub(crate) fn fill(folder: &Path, names: &[String], username: &str, password: &[u8]) {
        let Entry { buffer, length } = entry(MASTER);
        let mut vault = kexat_store::open(folder, buffer, length).unwrap();
        for name in names {
            vault.add_login(name, username, password).unwrap();
        }
    }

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
        let answer = vault.save(folder, &login, &password(), entry(MASTER));
        (answer, vault.state)
    }

    /// A new vault in `folder`, which has no login.
    fn new_vault(folder: &Path) -> Vault {
        let mut vault = Vault::open(folder);
        assert_eq!(setup(&mut vault, folder), Ok(()));
        vault
    }

    #[test]
    fn each_error_of_the_store_has_its_state() {
        let cases = [
            (StoreError::NotFound, VaultState::Uninitialized),
            (StoreError::KeyNotOpened, VaultState::Locked),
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

    /// A name that the store does not take ends its look as early as a lack of memory, with the same error.
    #[test]
    fn a_refused_open_means_no_vault_only_if_nothing_has_the_name() {
        let home = Home::new("refused");
        let folder = place(&home).with_extension("new");
        let error = kexat_store::look(&folder).err();
        assert_eq!(error, Some(StoreError::Storage));
        assert_eq!(Vault::open(&folder).state, VaultState::Uninitialized);
        symlink("nothing", &folder).unwrap();
        assert_eq!(Vault::open(&folder).state, degraded(12, 0));
    }

    #[test]
    fn the_answer_of_setup_follows_from_the_state_after_it() {
        let (locked, damaged) = (VaultState::Locked, degraded(5, 0));
        let (exists, storage) = (Err(StoreError::Exists), Err(StoreError::Storage));
        assert_eq!(outcome(exists, locked), Err(SetupError::VaultExists));
        assert_eq!(outcome(Ok(()), locked), Ok(()));
        assert_eq!(outcome(storage, damaged), Err(SetupError::StorageError));
        assert_eq!(outcome(Ok(()), damaged), Err(SetupError::StorageError));
        assert_eq!(outcome(exists, damaged), Err(SetupError::VaultLocked));
    }

    /// Gives the whole vault beside `folder` its name, as `create` does, and then ends with this error.
    fn arrive(folder: &Path, error: StoreError) -> Result<(), StoreError> {
        fs::rename(folder.with_file_name("ready"), folder).unwrap();
        Err(error)
    }

    #[test]
    fn a_setup_that_ends_with_an_error_answers_with_what_is_there_after_it() {
        type Create = fn(&Path, SecretBuf, usize) -> Result<(), StoreError>;
        let home = Home::new("setup-error");
        let folder = place(&home);
        let ready = folder.with_file_name("ready");
        new_vault(&ready);
        let (none, there) = (VaultState::Uninitialized, VaultState::Locked);
        let (exists, storage) = (Err(SetupError::VaultExists), Err(SetupError::StorageError));
        let locked = Err(SetupError::VaultLocked);
        // With the whole vault in its place, at the last flush.
        let flush: Create = |folder, _, _| arrive(folder, StoreError::Storage);
        let taken: Create = |folder, _, _| arrive(folder, StoreError::Exists);
        let blocked: Create = |folder, _, _| {
            fs::DirBuilder::new().mode(0o700).create(folder).unwrap();
            Err(StoreError::Exists)
        };
        let (no_open, open): (Open, Open) = (NO_STEP.open, kexat_store::open);
        let cases: [(Create, Open, &[u8], _, _); 10] = [
            (taken, no_open, MASTER, exists, there),
            (blocked, no_open, MASTER, locked, degraded(4, 0)),
            // Free again at the look, and never taken.
            (
                |_, _, _| Err(StoreError::Exists),
                no_open,
                MASTER,
                storage,
                none,
            ),
            (
                |_, _, _| Err(StoreError::Storage),
                no_open,
                MASTER,
                storage,
                none,
            ),
            // The store refuses a password that is too short, before anything gets the name of the vault.
            (
                kexat_store::create,
                no_open,
                b"made-up short",
                storage,
                none,
            ),
            // Something without the files of a vault is there after another error than `Exists`.
            (
                |folder, _, _| {
                    fs::DirBuilder::new().mode(0o700).create(folder).unwrap();
                    Err(StoreError::NotPrivate)
                },
                no_open,
                MASTER,
                storage,
                degraded(4, 0),
            ),
            (flush, open, MASTER, Ok(()), there),
            // Somebody else has made that vault.
            (flush, open, WRONG, exists, there),
            (
                flush,
                |_, _, _| Err(StoreError::Damaged),
                MASTER,
                storage,
                degraded(5, 0),
            ),
            (
                flush,
                |_, _, _| Err(StoreError::Guard),
                MASTER,
                locked,
                degraded(11, 0),
            ),
        ];
        for (case, (create, open, typed, answer, state)) in cases.into_iter().enumerate() {
            let mut vault = Vault::new(Steps {
                create,
                open,
                ..STORE
            });
            assert_eq!(
                vault.setup(&folder, entry(typed), entry(typed)),
                answer,
                "{case}"
            );
            assert_eq!(vault.state, state, "{case}");
            if is_free(&ready) {
                fs::rename(&folder, &ready).unwrap();
            } else if !is_free(&folder) {
                fs::remove_dir(&folder).unwrap();
            }
        }
    }

    #[test]
    fn two_entries_that_differ_make_no_vault() {
        let home = Home::new("differ");
        let folder = place(&home);
        let mut vault = Vault::new(Steps {
            look: kexat_store::look,
            ..NO_STEP
        });
        // Another length, and another last byte.
        for other in [WRONG, b"made-up master passwore"] {
            let answer = vault.setup(&folder, entry(MASTER), entry(other));
            assert_eq!(answer, Err(SetupError::EntriesDiffer));
            assert_eq!(vault.state, VaultState::Uninitialized);
            assert!(is_free(&folder));
        }
        // What is there counts before the entries.
        fs::create_dir(&folder).unwrap();
        let answer = vault.setup(&folder, entry(MASTER), entry(WRONG));
        assert_eq!(answer, Err(SetupError::VaultLocked));
        vault.steps.look = |_| Ok(());
        let answer = vault.setup(&folder, entry(MASTER), entry(WRONG));
        assert_eq!(answer, Err(SetupError::VaultExists));
    }

    /// After the first failure no step of the store runs, which would check again and could pass.
    #[test]
    fn a_failure_of_sqlcipher_is_final_wherever_it_shows() {
        let home = Home::new("sqlcipher");
        let folder = place(&home);
        // Three names are enough for a request to get to its open.
        fs::create_dir(&folder).unwrap();
        for file in [KEY_FILE, DATABASE] {
            fs::write(folder.join(file), b"").unwrap();
        }
        let first_setup = |vault: &mut Vault, folder: &Path| {
            assert_eq!(setup(vault, folder), Err(SetupError::VaultLocked));
        };
        let first_save = |vault: &mut Vault, folder: &Path| {
            let (answer, _) = save(vault, folder, "made up", "");
            assert_eq!(answer, Err(CreateError::VaultLocked));
        };
        let first_list = |vault: &mut Vault, folder: &Path| {
            assert_eq!(list(vault, folder).0, Err(ListError::VaultLocked));
        };
        let there = |open: Open| Steps {
            look: |_| Ok(()),
            open,
            ..NO_STEP
        };
        let cases: [(Steps, Ask, u16); 5] = [
            (
                Steps {
                    look: |_| Err(StoreError::Guard),
                    ..NO_STEP
                },
                first_list,
                11,
            ),
            (
                Steps {
                    look: |_| Err(StoreError::NotFound),
                    create: |_, _, _| Err(StoreError::Guard),
                    ..NO_STEP
                },
                first_setup,
                11,
            ),
            (
                Steps {
                    look: |_| Err(StoreError::NotFound),
                    create: |_, _, _| Err(StoreError::NotStarted),
                    ..NO_STEP
                },
                first_setup,
                13,
            ),
            (there(|_, _, _| Err(StoreError::Guard)), first_save, 11),
            (there(|_, _, _| Err(StoreError::NotStarted)), first_list, 13),
        ];
        let requests: [Ask; 3] = [first_setup, first_save, first_list];
        for (steps, first, reason) in cases {
            let mut vault = Vault::new(steps);
            first(&mut vault, &folder);
            vault.steps = NO_STEP;
            for request in requests {
                request(&mut vault, &folder);
                assert_eq!(vault.state, degraded(reason, 0));
            }
            vault.look(&folder);
            assert_eq!(vault.state, degraded(reason, 0));
        }
    }

    #[test]
    fn a_setup_after_the_vault_was_moved_makes_a_new_one() {
        let home = Home::new("moved");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        assert_eq!(setup(&mut vault, &folder), Ok(()));
        assert_eq!(setup(&mut vault, &folder), Err(SetupError::VaultExists));
        let moved = folder.with_file_name("moved");
        fs::rename(&folder, &moved).unwrap();
        assert_eq!(setup(&mut vault, &folder), Ok(()));
        assert_eq!(vault.state, VaultState::Locked);
        // Both open, which a look alone does not show.
        for folder in [folder, moved] {
            let empty = (Ok(vec![]), VaultState::Locked);
            assert_eq!(list(&mut Vault::open(&folder), &folder), empty);
        }
    }

    #[test]
    fn without_a_vault_a_save_and_a_list_are_refused_as_locked() {
        let home = Home::new("locked");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        let refused = Err(CreateError::VaultLocked);
        let none = VaultState::Uninitialized;
        assert_eq!(save(&mut vault, &folder, "made up", ""), (refused, none));
        // The state counts before the text, which breaks a rule here.
        assert_eq!(save(&mut vault, &folder, "\n", ""), (refused, none));
        // And before the place that the connection does not keep.
        let answer = vault.list(&folder, Some([1; 16]), None, entry(MASTER));
        assert_eq!((answer, vault.state), (Err(ListError::VaultLocked), none));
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
        assert_eq!(state, VaultState::Locked);
        let others = [("made up", "two"), ("made up", ""), ("Made up", "one")];
        for (name, username) in others {
            let (other, _) = save(&mut vault, &folder, name, username);
            assert!(other.is_ok(), "{name} {username}");
            assert_ne!(other, first, "{name} {username}");
        }
        let mut vault = Vault::open(&folder);
        let exists = (Err(CreateError::LoginExists), VaultState::Locked);
        for (name, username) in [("made up", "one")].into_iter().chain(others) {
            let again = save(&mut vault, &folder, name, username);
            assert_eq!(again, exists, "{name} {username}");
        }
    }

    #[test]
    fn a_text_that_breaks_a_rule_is_refused_before_the_open() {
        let home = Home::new("text");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let invalid = Err(CreateError::InvalidRequest);
        // Before Argon2id.
        vault.steps.open = NO_STEP.open;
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
                let answer = vault.save(&folder, &login, &password(), entry(MASTER));
                assert_eq!(answer, invalid, "{text:?}");
                assert_eq!(vault.state, VaultState::Locked);
            }
        }
        // More than the buffer holds, which the decoder never says.
        let login = login(b"made up", b"", LONGEST_PASSWORD.saturating_add(1));
        assert_eq!(
            vault.save(&folder, &login, &password(), entry(MASTER)),
            invalid
        );

        vault.steps = STORE;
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
        change_at("after the open", &folder, |folder| {
            fs::remove_dir_all(folder).unwrap()
        });
        let none = VaultState::Uninitialized;
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), none));
        assert!(is_free(&folder));
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::VaultLocked), none));

        assert_eq!(setup(&mut vault, &folder), Ok(()));
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
    }

    #[test]
    fn a_save_into_a_replaced_vault_is_an_error_and_the_next_one_goes_into_the_new_vault() {
        let home = Home::new("replaced");
        let folder = place(&home);
        let moved = folder.with_file_name("moved");
        new_vault(&folder.with_file_name("other"));
        let mut vault = new_vault(&folder);
        // That vault opens, and is another one than the look has found.
        change_at("before the open", &folder, |folder| {
            fs::rename(folder, folder.with_file_name("moved")).unwrap();
            fs::rename(folder.with_file_name("other"), folder).unwrap();
        });
        let answer = save(&mut vault, &folder, "made up", "");
        let locked = VaultState::Locked;
        assert_eq!(answer, (Err(CreateError::StorageError), locked));
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());

        let exists = Err(CreateError::LoginExists);
        let mut vault = Vault::open(&folder);
        assert_eq!(save(&mut vault, &folder, "made up", "").0, exists);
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
            change_at("after the open", &folder.join(file), |file| {
                fs::remove_file(file).unwrap()
            });
            let answer = save(&mut vault, &folder, "made up", "");
            let missing = degraded(4, 0);
            let refused = (Err(CreateError::StorageError), missing);
            assert_eq!(answer, refused, "{file}");
            let answer = save(&mut vault, &folder, "made up", "");
            assert_eq!(answer, (Err(CreateError::VaultLocked), missing), "{file}");
        }
    }

    /// Sets the time of the last write to this file back.
    fn set_old(file: &Path) {
        let file = File::options().write(true).open(file).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    }

    #[test]
    fn a_save_beside_another_key_file_is_an_error() {
        let home = Home::new("key");
        let folder = place(&home);
        new_vault(&folder.with_file_name("other"));
        let mut vault = new_vault(&folder);
        let key = folder.join(KEY_FILE);
        change_at("after the open", &folder, |folder| {
            let key = folder.join(KEY_FILE);
            fs::rename(&key, folder.with_file_name("own")).unwrap();
            fs::rename(folder.with_file_name("other").join(KEY_FILE), key).unwrap();
        });
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::StorageError), VaultState::Locked));
        // Only an open sees that the two files do not belong together.
        let answer = save(&mut vault, &folder, "made up", "");
        assert_eq!(answer, (Err(CreateError::VaultLocked), degraded(5, 0)));

        // Written over, so the number of the file stays. The time is set, because the clock of a file
        // system can be coarse.
        fs::rename(folder.with_file_name("own"), &key).unwrap();
        change_at("after the open", &key, |key| {
            fs::write(key, b"made up").unwrap();
            set_old(key);
        });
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
        change_at("after the open", &folder, |folder| {
            let moved = folder.with_file_name("moved");
            fs::rename(folder, &moved).unwrap();
            symlink(moved, folder).unwrap();
        });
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
        new_vault(&folder);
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
        let answer = vault
            .list(folder, None, None, entry(MASTER))
            .map(|(part, _)| {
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

    /// The login that a request names.
    fn target(name: &str, username: Option<&str>) -> Target {
        Target {
            name: name.as_bytes().to_vec(),
            username: username.map(|text| text.as_bytes().to_vec()),
        }
    }

    /// Changes the password of a login to `made up`, or deletes the login. Gives back the answer and the state
    /// beside it.
    fn edit(
        vault: &mut Vault,
        folder: &Path,
        deletes: bool,
        name: &str,
        username: Option<&str>,
    ) -> (Changed, VaultState) {
        let new = (!deletes).then(|| [entry(b"made up"), entry(b"made up")]);
        let target = target(name, username);
        let answer = vault.edit(folder, &target, new.as_ref(), entry(MASTER));
        (answer, vault.state)
    }

    /// What was found for this name and username, with the made-up password if it is one login, and the state
    /// beside it.
    fn reveal(
        vault: &mut Vault,
        folder: &Path,
        name: &str,
        username: Option<&str>,
    ) -> (Result<(Revealed, Vec<u8>), ListError>, VaultState) {
        let answer = vault.reveal(folder, &target(name, username), entry(MASTER));
        let answer = answer.map(|(found, password)| {
            let password = password.map_or_else(Vec::new, |password| password.expose().to_vec());
            (found, password)
        });
        (answer, vault.state)
    }

    /// One login without a username and with this password, as [`reveal`] gives it.
    fn one(password: &[u8]) -> (Revealed, Vec<u8>) {
        let one = Revealed::One {
            username: String::new(),
            password_length: password.len(),
        };
        (one, password.to_vec())
    }

    #[test]
    fn a_login_is_shown_only_when_it_is_the_one_that_was_asked_for() {
        let home = Home::new("reveal");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        let refused = (Err(ListError::VaultLocked), VaultState::Uninitialized);
        assert_eq!(reveal(&mut vault, &folder, "made up", None), refused);
        let mut vault = new_vault(&folder);
        let names = ["made up", "made up too"].map(str::to_owned);
        fill(&folder, &names, "", b"made-up first");
        fill(&folder, &names[..1], "me", b"made-up second");
        let none = || (Revealed::None, vec![]);
        let second = Revealed::One {
            username: "me".to_owned(),
            password_length: 14,
        };
        let cases = [
            ("made up too", None, one(b"made-up first")),
            ("made up", Some(""), one(b"made-up first")),
            ("made up", Some("me"), (second, b"made-up second".to_vec())),
            ("made up", Some("Me"), none()),
            ("Made up", None, none()),
            ("made", None, none()),
        ];
        for (name, username, found) in cases {
            let answer = reveal(&mut vault, &folder, name, username);
            assert_eq!(
                answer,
                (Ok(found), VaultState::Locked),
                "{name} {username:?}"
            );
        }
        let (found, state) = reveal(&mut vault, &folder, "made up", None);
        let (Revealed::Several(mut usernames), password) = found.unwrap() else {
            panic!("not several logins");
        };
        usernames.sort_unstable();
        assert_eq!(
            (usernames, state),
            (vec![String::new(), "me".to_owned()], VaultState::Locked)
        );
        assert!(password.is_empty());
    }

    /// With one login more than the reply has room for, it has no username at all.
    #[test]
    fn too_many_logins_with_one_name_give_no_username() {
        let home = Home::new("reveal-many");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let save = |usernames: &mut dyn Iterator<Item = usize>| {
            let Entry { buffer, length } = entry(MASTER);
            let mut vault = kexat_store::open(&folder, buffer, length).unwrap();
            for username in usernames {
                let username = username.to_string();
                vault.add_login("made up", &username, b"made up").unwrap();
            }
        };
        let mut numbers = 0..=MOST_LISTED;
        save(&mut numbers.by_ref().take(MOST_LISTED));
        let (found, _) = reveal(&mut vault, &folder, "made up", None);
        assert!(matches!(found.unwrap().0, Revealed::Several(all) if all.len() == MOST_LISTED));
        save(&mut numbers);
        let (found, _) = reveal(&mut vault, &folder, "made up", None);
        assert_eq!(found, Ok((Revealed::Several(vec![]), vec![])));
    }

    /// The reply has room for the password up to its limit. No request can save a longer one.
    #[test]
    fn a_password_over_the_limit_counts_as_damage_only_when_it_would_be_shown() {
        let home = Home::new("reveal-long");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let names = ["longest", "longer"].map(str::to_owned);
        let longer = vec![b'x'; LONGEST_PASSWORD + 1];
        fill(&folder, &names[..1], "", &longer[1..]);
        fill(&folder, &names[1..], "", &longer);
        let found = (Ok(one(&longer[1..])), VaultState::Locked);
        assert_eq!(reveal(&mut vault, &folder, "longest", None), found);
        let refused = (Err(ListError::VaultLocked), degraded(5, 0));
        assert_eq!(reveal(&mut vault, &folder, "longer", None), refused);
        // The next request looks anew.
        assert_eq!(reveal(&mut vault, &folder, "longest", None), found);
    }

    /// A close of the store removes the write-ahead log only if nothing else has the database open.
    #[test]
    fn the_vault_is_closed_when_the_login_is_there() {
        let close_another = |folder: &Path| {
            let Entry { buffer, length } = entry(MASTER);
            let vault = kexat_store::open(folder, buffer, length).unwrap();
            vault.store.close().unwrap();
        };
        let home = Home::new("reveal-closed");
        let folder = place(&home);
        let log = folder.join(format!("{DATABASE}-wal"));
        let mut vault = new_vault(&folder);
        fill(&folder, &["made up".to_owned()], "", b"made up");
        change_at("after the call", &folder, close_another);
        let found = (Ok(one(b"made up")), VaultState::Locked);
        assert_eq!(reveal(&mut vault, &folder, "made up", None), found);
        assert!(log.exists());
        close_another(&folder);
        assert!(!log.exists());
    }

    #[test]
    fn a_login_is_shown_from_the_vault_that_is_there_now() {
        let home = Home::new("reveal-replaced");
        let folder = place(&home);
        let other = folder.with_file_name("other");
        new_vault(&other);
        fill(&other, &["made up".to_owned()], "", b"made-up other");
        let mut vault = new_vault(&folder);
        fill(&folder, &["made up".to_owned()], "", b"made-up first");
        let replace = |folder: &Path| {
            let [other, moved] = ["other", "moved"].map(|name| folder.with_file_name(name));
            fs::rename(folder, &moved).unwrap();
            fs::rename(&other, folder).unwrap();
            fs::rename(&moved, &other).unwrap();
        };
        let refused = (Err(ListError::StorageError), VaultState::Locked);
        for point in ["before the open", "after the open", "after the call"] {
            change_at(point, &folder, replace);
            assert_eq!(
                reveal(&mut vault, &folder, "made up", None),
                refused,
                "{point}"
            );
        }
        // Three changes, so the other vault is there.
        let found = (Ok(one(b"made-up other")), VaultState::Locked);
        assert_eq!(reveal(&mut vault, &folder, "made up", None), found);
        replace(&folder);
        let found = (Ok(one(b"made-up first")), VaultState::Locked);
        assert_eq!(reveal(&mut vault, &folder, "made up", None), found);
    }

    #[test]
    fn the_list_has_every_login_of_the_vault() {
        let home = Home::new("list");
        let folder = place(&home);
        let mut vault = Vault::open(&folder);
        let locked = Err(ListError::VaultLocked);
        assert_eq!(
            list(&mut vault, &folder),
            (locked, VaultState::Uninitialized)
        );
        let mut vault = new_vault(&folder);
        assert_eq!(list(&mut vault, &folder), (Ok(vec![]), VaultState::Locked));
        let logins = [("made up", ""), ("made up", "me"), ("made up too", "me")];
        for (name, username) in logins {
            assert!(save(&mut vault, &folder, name, username).0.is_ok());
        }
        let logins = logins.map(|(name, username)| (name.to_owned(), username.to_owned()));
        let all = (Ok(logins.to_vec()), VaultState::Locked);
        assert_eq!(list(&mut vault, &folder), all);
        assert_eq!(list(&mut Vault::open(&folder), &folder), all);
    }

    #[test]
    fn the_list_of_a_deleted_vault_is_an_error() {
        let home = Home::new("list-deleted");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
        change_at("after the open", &folder, |folder| {
            fs::remove_dir_all(folder).unwrap()
        });
        for error in [ListError::StorageError, ListError::VaultLocked] {
            let refused = (Err(error), VaultState::Uninitialized);
            assert_eq!(list(&mut vault, &folder), refused);
        }
    }

    /// Lets the vault in `folder` and the one in the folder `other` beside it change places.
    fn exchange(folder: &Path) {
        let (other, moved) = (
            folder.with_file_name("other"),
            folder.with_file_name("moved"),
        );
        fs::rename(folder, &moved).unwrap();
        fs::rename(&other, folder).unwrap();
        fs::rename(moved, other).unwrap();
    }

    /// The vault that comes instead is a whole one with the same password, so only its place tells it apart.
    #[test]
    fn the_list_of_a_replaced_vault_is_an_error() {
        let home = Home::new("list-replaced");
        let folder = place(&home);
        let other = folder.with_file_name("other");
        new_vault(&other);
        let mut vault = new_vault(&folder);
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
        for point in ["before the open", "after the open", "after the call"] {
            change_at(point, &folder, exchange);
            let refused = (Err(ListError::StorageError), VaultState::Locked);
            assert_eq!(list(&mut vault, &folder), refused, "{point}");
        }
        // Three changes have put the other vault there, which has no login.
        assert_eq!(list(&mut vault, &folder).0, Ok(vec![]));
        assert_eq!(list(&mut vault, &other).0.unwrap().len(), 1);
    }

    #[test]
    fn a_vault_that_goes_at_another_point_of_a_request_makes_it_an_error() {
        let home = Home::new("points");
        let folder = place(&home);
        let moved = folder.with_file_name("moved");
        let mut vault = new_vault(&folder);
        // What the open finds counts as found by the look.
        let cases = [
            (
                "after the look",
                CreateError::StorageError,
                ListError::StorageError,
            ),
            (
                "before the open",
                CreateError::VaultLocked,
                ListError::VaultLocked,
            ),
            (
                "after the call",
                CreateError::StorageError,
                ListError::StorageError,
            ),
        ];
        let none = VaultState::Uninitialized;
        for (point, save_error, list_error) in cases {
            let goes = |folder: &Path| fs::rename(folder, folder.with_file_name("moved")).unwrap();
            change_at(point, &folder, goes);
            let answer = save(&mut vault, &folder, point, "");
            assert_eq!(answer, (Err(save_error), none), "{point}");
            fs::rename(&moved, &folder).unwrap();
            change_at(point, &folder, goes);
            assert_eq!(
                list(&mut vault, &folder),
                (Err(list_error), none),
                "{point}"
            );
            fs::rename(&moved, &folder).unwrap();
            change_at(point, &folder, goes);
            let answer = reveal(&mut vault, &folder, point, None);
            assert_eq!(answer, (Err(list_error), none), "{point}");
            fs::rename(&moved, &folder).unwrap();
            for deletes in [false, true] {
                change_at(point, &folder, goes);
                let answer = edit(&mut vault, &folder, deletes, point, None);
                assert_eq!(answer, (Err(list_error), none), "{point} {deletes}");
                fs::rename(&moved, &folder).unwrap();
            }
        }
    }

    #[test]
    fn a_later_part_of_a_list_needs_the_place_of_the_first_one() {
        let home = Home::new("list-place");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        fill(&folder, &["a", "b"].map(str::to_owned), "", b"made up");
        let first = vault.list(&folder, None, None, entry(MASTER));
        let (first, kept) = first.unwrap();
        let after = Some(first.logins[0].id);
        let next = vault.list(&folder, after, Some(&kept), entry(MASTER));
        let (next, place) = next.unwrap();
        assert_eq!(next.logins, first.logins[1..]);
        assert!(place == kept);

        // Without an open, so Argon2id does not run.
        vault.steps.open = NO_STEP.open;
        let refused = Err(ListError::StorageError);
        assert_eq!(vault.list(&folder, after, None, entry(MASTER)), refused);
        set_old(&folder.join(KEY_FILE));
        let answer = vault.list(&folder, after, Some(&kept), entry(MASTER));
        assert_eq!((answer, vault.state), (refused, VaultState::Locked));
    }

    #[test]
    fn a_wrong_password_changes_nothing_and_the_right_one_opens_the_vault_after_it() {
        let home = Home::new("wrong");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let files = || [KEY_FILE, DATABASE].map(|file| fs::read(folder.join(file)).unwrap());
        let before = files();
        let login = login(b"made up", b"", 7);
        let answer = vault.save(&folder, &login, &password(), entry(WRONG));
        let refused = (Err(CreateError::KeyNotOpened), VaultState::Locked);
        assert_eq!((answer, vault.state), refused);
        let answer = vault.list(&folder, None, None, entry(WRONG));
        let refused = (Err(ListError::KeyNotOpened), VaultState::Locked);
        assert_eq!((answer, vault.state), refused);
        // No search runs, and the answer has neither a name nor a password.
        let find = mem::replace(&mut vault.steps.find, NO_STEP.find);
        let answer = vault.reveal(&folder, &target("made up", None), entry(WRONG));
        assert!(matches!(answer, Err(ListError::KeyNotOpened)));
        assert_eq!(vault.state, VaultState::Locked);
        vault.steps.find = find;
        for new in [Some([entry(b"made up"), entry(b"made up")]), None] {
            let target = target("made up", None);
            let answer = vault.edit(&folder, &target, new.as_ref(), entry(WRONG));
            assert_eq!(answer, Err(ListError::KeyNotOpened));
            assert_eq!(vault.state, VaultState::Locked);
        }
        assert!(files() == before);
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
    }

    #[test]
    fn a_damaged_key_file_shows_in_the_look_or_as_a_key_that_does_not_open() {
        let home = Home::new("damaged-key");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        let key = folder.join(KEY_FILE);
        let whole = fs::read(&key).unwrap();
        // In the tag, which only the open checks, in the magic and in the version.
        let last = whole.len().checked_sub(1).unwrap();
        let (not_opened, locked) = (CreateError::KeyNotOpened, CreateError::VaultLocked);
        let cases = [
            (
                last,
                not_opened,
                ListError::KeyNotOpened,
                VaultState::Locked,
            ),
            (0, locked, ListError::VaultLocked, degraded(4, 8)),
            (8, locked, ListError::VaultLocked, degraded(4, 9)),
        ];
        for (place, error, list_error, state) in cases {
            let mut damaged = whole.clone();
            damaged[place] ^= 1;
            fs::write(&key, damaged).unwrap();
            let answer = save(&mut vault, &folder, "made up", "");
            assert_eq!(answer, (Err(error), state), "{place}");
            let answer = list(&mut vault, &folder);
            assert_eq!(answer, (Err(list_error), state), "{place}");
        }
    }

    /// Saves a login in the open vault in `folder`, and damages a page in its file. Keeps the whole file too.
    fn damage(folder: &Path) {
        // The open has left every page in the memory of its connection, where no damage of the file
        // shows. A save of another connection makes SQLite drop these pages. That save also empties the
        // write-ahead log, so the next read of a page comes from the file. Two open vaults at once can
        // cost SQLite its locks, which only matter to another process, and none is here.
        let mut second = Vault::open(folder);
        assert!(save(&mut second, folder, "made up", "").0.is_ok());
        let file = folder.join(DATABASE);
        // A copy has the mode of the file too, so the vault is private again when it is copied back.
        fs::copy(&file, folder.with_file_name("whole")).unwrap();
        let mut damaged = fs::read(&file).unwrap();
        // A byte in the last page, which is the one of the logins.
        let place = damaged.len().checked_sub(2_000).unwrap();
        damaged[place] ^= 1;
        fs::write(&file, &damaged).unwrap();
    }

    /// The damage comes after the open, which checks every page, so the list has to find it.
    #[test]
    fn a_list_that_finds_damage_closes_the_vault() {
        let home = Home::new("list-damage");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        change_at("after the open", &folder, damage);
        let refused = (Err(ListError::VaultLocked), degraded(5, 0));
        assert_eq!(list(&mut vault, &folder), refused);
        // The next request opens the vault anew.
        fs::copy(folder.with_file_name("whole"), folder.join(DATABASE)).unwrap();
        assert_eq!(list(&mut vault, &folder).0.unwrap().len(), 1);
    }

    /// The same for a login to show.
    #[test]
    fn a_search_that_finds_damage_closes_the_vault() {
        let home = Home::new("reveal-damage");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        change_at("after the open", &folder, damage);
        let refused = (Err(ListError::VaultLocked), degraded(5, 0));
        assert_eq!(reveal(&mut vault, &folder, "made up", None), refused);
        fs::copy(folder.with_file_name("whole"), folder.join(DATABASE)).unwrap();
        let (found, _) = reveal(&mut vault, &folder, "made up", None);
        assert!(matches!(found.unwrap().0, Revealed::One { .. }));
    }

    /// The same for a login to change or delete.
    #[test]
    fn a_change_and_a_delete_that_find_damage_close_the_vault() {
        let home = Home::new("edit-damage");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        for deletes in [false, true] {
            // Each time it saves the login first.
            change_at("after the open", &folder, damage);
            let refused = (Err(ListError::VaultLocked), degraded(5, 0));
            let answer = edit(&mut vault, &folder, deletes, "made up", None);
            assert_eq!(answer, refused, "{deletes}");
            fs::copy(folder.with_file_name("whole"), folder.join(DATABASE)).unwrap();
            let (answer, _) = edit(&mut vault, &folder, true, "made up", None);
            assert_eq!(answer, Ok(Edited::Done), "{deletes}");
        }
    }

    /// The vault that comes instead has a login with the same name and the same master password.
    #[test]
    fn a_change_and_a_delete_in_a_replaced_vault_are_errors_and_leave_the_new_one_alone() {
        let home = Home::new("edit-replaced");
        let folder = place(&home);
        let other = folder.with_file_name("other");
        let names = ["made up".to_owned()];
        new_vault(&other);
        fill(&other, &names, "", b"made-up other");
        let mut vault = new_vault(&folder);
        fill(&folder, &names, "", b"made-up own");
        // The last round deletes the login of the vault that is moved away.
        for deletes in [false, true] {
            for point in ["before the open", "after the open", "after the call"] {
                change_at(point, &folder, exchange);
                let refused = (Err(ListError::StorageError), VaultState::Locked);
                let answer = edit(&mut vault, &folder, deletes, "made up", None);
                assert_eq!(answer, refused, "{deletes} {point}");
                let shown = reveal(&mut vault, &folder, "made up", None);
                let kept = (Ok(one(b"made-up other")), VaultState::Locked);
                assert_eq!(shown, kept, "{deletes} {point}");
                exchange(&folder);
            }
        }
    }

    #[test]
    fn a_login_is_changed_or_deleted_only_when_it_is_named_in_full() {
        let home = Home::new("edit");
        let folder = place(&home);
        let locked = VaultState::Locked;
        let none = (Err(ListError::VaultLocked), VaultState::Uninitialized);
        for deletes in [false, true] {
            let answer = edit(&mut Vault::open(&folder), &folder, deletes, "one", None);
            assert_eq!(answer, none);
        }
        let mut vault = new_vault(&folder);
        fill(
            &folder,
            &["one", "two"].map(str::to_owned),
            "",
            b"made-up old",
        );
        fill(
            &folder,
            &["two", "three"].map(str::to_owned),
            "me",
            b"made-up old",
        );
        for deletes in [false, true] {
            let (answer, state) = edit(&mut vault, &folder, deletes, "two", None);
            let Ok(Edited::NotInFull(mut usernames)) = answer else {
                panic!("not several logins");
            };
            usernames.sort_unstable();
            assert_eq!(
                (usernames, state),
                (vec![String::new(), "me".to_owned()], locked)
            );
            let only = Ok(Edited::NotInFull(vec!["me".to_owned()]));
            let answer = edit(&mut vault, &folder, deletes, "three", None);
            assert_eq!(answer, (only, locked));
            let only = Ok(Edited::NotInFull(vec![String::new()]));
            let answer = edit(&mut vault, &folder, deletes, "one", Some("me"));
            assert_eq!(answer, (only, locked));
            let answer = edit(&mut vault, &folder, deletes, "four", Some("me"));
            assert_eq!(answer, (Ok(Edited::NoLogin), locked));
        }
        assert_eq!(list(&mut vault, &folder).0.unwrap().len(), 4);
        let done = (Ok(Edited::Done), locked);
        // The one without a username is another one than the login of the same name.
        for (name, username) in [("one", None), ("two", Some(""))] {
            let old = (Ok(one(b"made-up old")), locked);
            assert_eq!(reveal(&mut vault, &folder, name, username), old);
            assert_eq!(edit(&mut vault, &folder, false, name, username), done);
            let new = (Ok(one(b"made up")), locked);
            assert_eq!(reveal(&mut vault, &folder, name, username), new);
            assert_eq!(edit(&mut vault, &folder, true, name, username), done);
            let gone = (Ok((Revealed::None, vec![])), locked);
            assert_eq!(reveal(&mut vault, &folder, name, username), gone);
        }
        let rest = [("three", "me"), ("two", "me")];
        let rest = rest.map(|(name, username)| (name.to_owned(), username.to_owned()));
        assert_eq!(list(&mut vault, &folder).0, Ok(rest.to_vec()));
        let (found, _) = reveal(&mut vault, &folder, "two", Some("me"));
        assert_eq!(found.unwrap().1, b"made-up old");
    }

    /// Of the store only the look runs. So nothing is opened, and a wrong master password does not show either.
    #[test]
    fn two_entries_of_a_new_password_that_differ_open_and_change_nothing() {
        let home = Home::new("edit-entries");
        let folder = place(&home);
        let change = |typed: &[u8], new: [&[u8]; 2]| {
            let mut vault = Vault::open(&folder);
            vault.steps = Steps {
                look: STORE.look,
                ..NO_STEP
            };
            let target = target("made up", None);
            let answer = vault.edit(&folder, &target, Some(&new.map(entry)), entry(typed));
            (answer, vault.state)
        };
        let none = (Err(ListError::VaultLocked), VaultState::Uninitialized);
        assert_eq!(change(MASTER, [b"made up", b"made uq"]), none);
        let mut vault = new_vault(&folder);
        assert!(save(&mut vault, &folder, "made up", "").0.is_ok());
        let files = || [KEY_FILE, DATABASE].map(|file| fs::read(folder.join(file)).unwrap());
        let before = files();
        let differ = (Ok(Edited::EntriesDiffer), VaultState::Locked);
        for new in [
            [&b"made up"[..], b"made uq"],
            [b"made up", b"Made up"],
            [b"made up", b"made u"],
            [b"made u", b"made up"],
        ] {
            assert_eq!(change(MASTER, new), differ);
            assert_eq!(change(WRONG, new), differ);
        }
        assert!(files() == before);
    }

    /// A save that finds damage closes the vault.
    #[test]
    fn a_save_that_finds_damage_closes_the_vault() {
        let home = Home::new("damage");
        let folder = place(&home);
        let mut vault = new_vault(&folder);
        change_at("after the open", &folder, damage);
        let refused = (Err(CreateError::VaultLocked), degraded(5, 0));
        assert_eq!(save(&mut vault, &folder, "other", ""), refused);
        // The next open finds the damage itself. A look does not.
        assert_eq!(save(&mut vault, &folder, "other", ""), refused);
        assert_eq!(setup(&mut vault, &folder), Err(SetupError::VaultExists));
        fs::copy(folder.with_file_name("whole"), folder.join(DATABASE)).unwrap();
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
        let setup = Job::Setup(entry(MASTER), entry(MASTER), answer);
        jobs.send(setup).unwrap();
        jobs.send(Job::End).unwrap();
        run(&folder, &inbox);
        assert_eq!(result.recv(), Ok((Ok(()), VaultState::Locked)));
        let empty = (Ok(vec![]), VaultState::Locked);
        assert_eq!(list(&mut Vault::open(&folder), &folder), empty);
    }
}
