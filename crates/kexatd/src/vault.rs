//! The one thread that owns the vault (ADR 0055, item 5). It never touches a socket.

use std::mem;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::time::Duration;

use kexat_core::{New, Value, Vault, VaultError};
use kexat_ipc::{MOST_ROWS, Refusal, Row, Text, VaultState, Version};
use kexat_sys::SecretBuf;
use kexat_types::{ItemId, VersionNumber};

use crate::run_folder::Place;

/// What a connection asks the vault for.
pub(crate) enum Task {
    /// The state alone.
    State,
    /// A new vault.
    Setup,
    /// A new login.
    AddLogin {
        /// Its name.
        name: Text,
        /// Its username.
        username: Text,
        /// The host name of its website.
        website: Text,
        /// Its password, or `None` for one that the vault makes.
        password: Option<SecretBuf>,
    },
    /// A new API key.
    AddApiKey {
        /// Its name.
        name: Text,
        /// The key.
        value: SecretBuf,
    },
    /// Another password for a login that has the expected version.
    SetValue {
        /// The login.
        id: ItemId,
        /// The version that it must have.
        expected: VersionNumber,
        /// The new password, or `None` for one that the vault makes.
        value: Option<SecretBuf>,
    },
    /// Another name, another username or both for a login that has the expected version.
    Edit {
        /// The login.
        id: ItemId,
        /// The version that it must have.
        expected: VersionNumber,
        /// The new name.
        name: Option<Text>,
        /// The new username.
        username: Option<Text>,
    },
    /// The deletion of a login that has the expected version.
    Delete {
        /// The login.
        id: ItemId,
        /// The version that it must have.
        expected: VersionNumber,
    },
    /// An earlier version back, for a login that has the expected version.
    Restore {
        /// The login.
        id: ItemId,
        /// The version that it must have.
        expected: VersionNumber,
        /// The version to bring back.
        number: VersionNumber,
    },
    /// The password of a login, of the current version or of the given one.
    Reveal(ItemId, Option<VersionNumber>),
    /// The logins after this id.
    List {
        /// The last id of the answer before.
        after: Option<ItemId>,
        /// Whether to list the deleted logins instead of the others.
        deleted: bool,
    },
    /// The versions of a login after this number.
    Versions(ItemId, Option<VersionNumber>),
    /// The end of `kexatd`.
    Stop,
}

/// What the vault gives back.
pub(crate) enum Outcome {
    /// It is done, and there is nothing to say.
    Done,
    /// The id of the new login.
    Added(ItemId),
    /// The current version of the changed login.
    Changed(VersionNumber),
    /// A password.
    Value(SecretBuf),
    /// At most [`MOST_ROWS`] logins, and whether there are more.
    Rows(Vec<Row>, bool),
    /// At most [`MOST_ROWS`] versions, and whether there are more.
    Versions(Vec<Version>, bool),
    /// It was not done.
    Refused(Refusal),
}

/// A task with the way back to the connection that waits for it.
pub(crate) struct Job {
    /// The task.
    pub(crate) task: Task,
    /// Where the state of the vault after the task and its outcome go.
    pub(crate) reply: SyncSender<(VaultState, Outcome)>,
}

/// What the thread of the vault holds.
pub(crate) enum Held {
    /// There is no vault yet.
    Missing,
    /// There is a vault that cannot be opened.
    Degraded(VaultError),
    /// The open vault.
    Open(Vault),
}

impl Held {
    /// Opens the vault of the folder. Only a folder that holds nothing of a vault counts as one
    /// without a vault, so that a damaged vault never looks like a new start.
    pub(crate) fn open(folder: &Path) -> Self {
        match Vault::open(folder) {
            Ok(vault) => Self::Open(vault),
            Err(VaultError::NotFound) => Self::Missing,
            Err(error) => Self::Degraded(error),
        }
    }

    /// Closes the vault, if it is open. The database refuses to close cleanly when it is damaged or the
    /// disk is full. The keys leave the memory all the same, and each save was complete before its answer.
    fn close(&mut self) {
        if let Self::Open(vault) = mem::replace(self, Self::Missing) {
            let _ = vault.close();
        }
    }

    fn state(&self) -> VaultState {
        match self {
            Self::Missing => VaultState::Uninitialized,
            Self::Degraded(error) => {
                let (reason, detail) = error.reason();
                VaultState::Degraded { reason, detail }
            }
            Self::Open(_) => VaultState::Unlocked,
        }
    }
}

/// The time without a job after which `kexatd` looks whether it can still be reached.
const LOOK: Duration = Duration::from_secs(1);

/// Why the vault was closed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    /// A job asked for it.
    Asked,
    /// Nobody can reach `kexatd` any more.
    Unreachable,
}

/// Does the jobs one after the other, until one asks for the end or the socket is gone. The vault is
/// closed by then: no command could close it later.
pub(crate) fn run(folder: &Path, mut held: Held, jobs: &Receiver<Job>, place: &Place) -> Ended {
    loop {
        let Job { task, reply } = match jobs.recv_timeout(LOOK) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) if place.is_ours() => continue,
            Err(_) => {
                held.close();
                return Ended::Unreachable;
            }
        };
        let stop = matches!(task, Task::Stop);
        let outcome = work(folder, &mut held, task);
        let outcome = outcome.unwrap_or_else(|error| Outcome::Refused(refusal(error)));
        if stop {
            // Before the answer, since the process can end right after it.
            place.remove();
        }
        // A connection that is gone has no use for its answer.
        let _ = reply.send((held.state(), outcome));
        if stop {
            return Ended::Asked;
        }
    }
}

/// Does one task. Without an open vault it only makes a new one, where there is none, and ends.
fn work(folder: &Path, held: &mut Held, task: Task) -> Result<Outcome, VaultError> {
    match (task, held) {
        (Task::State, _) => Ok(Outcome::Done),
        (Task::Stop, held) => {
            held.close();
            Ok(Outcome::Done)
        }
        (Task::Setup, Held::Open(_)) => Err(VaultError::Exists),
        (Task::Setup, held) if matches!(held, Held::Missing) => {
            let made = Vault::create(folder);
            let failed = match made {
                Ok(vault) => {
                    *held = Held::Open(vault);
                    return Ok(Outcome::Done);
                }
                Err(error) => error,
            };
            // The last step can fail with the vault in its place already, so the folder has to tell.
            *held = Held::open(folder);
            Err(failed)
        }
        (
            Task::AddLogin {
                name,
                username,
                website,
                password,
            },
            Held::Open(vault),
        ) => vault
            .add(&New::Login {
                name: name.as_str(),
                username: username.as_str(),
                website: website.as_str(),
                password: new_value(password.as_ref()),
            })
            .map(Outcome::Added),
        (Task::AddApiKey { name, value }, Held::Open(vault)) => vault
            .add(&New::ApiKey {
                name: name.as_str(),
                value: &value,
            })
            .map(Outcome::Added),
        (
            Task::SetValue {
                id,
                expected,
                value,
            },
            Held::Open(vault),
        ) => vault
            .set_value(id, expected, &new_value(value.as_ref()))
            .map(Outcome::Changed),
        (
            Task::Edit {
                id,
                expected,
                name,
                username,
            },
            Held::Open(vault),
        ) => {
            let (name, username) = (name.as_ref(), username.as_ref());
            let version = vault.edit(
                id,
                expected,
                name.map(Text::as_str),
                username.map(Text::as_str),
            );
            version.map(Outcome::Changed)
        }
        // A deletion makes no version, so the login keeps the one that it had.
        (Task::Delete { id, expected }, Held::Open(vault)) => vault
            .delete(id, expected)
            .map(|()| Outcome::Changed(expected)),
        (
            Task::Restore {
                id,
                expected,
                number,
            },
            Held::Open(vault),
        ) => vault.restore(id, expected, number).map(Outcome::Changed),
        (Task::Reveal(id, version), Held::Open(vault)) => {
            vault.value(id, version).map(Outcome::Value)
        }
        (Task::List { after, deleted }, Held::Open(vault)) => {
            let (rows, more) = vault.list(after, most(), deleted)?;
            let rows = rows.into_iter().map(row).collect::<Result<_, _>>()?;
            Ok(Outcome::Rows(rows, more))
        }
        (Task::Versions(id, after), Held::Open(vault)) => {
            let (versions, more) = vault.versions(id, after, most())?;
            let version = |(number, saved_at)| Version { number, saved_at };
            Ok(Outcome::Versions(
                versions.into_iter().map(version).collect(),
                more,
            ))
        }
        _ => Ok(Outcome::Refused(Refusal::VaultLocked)),
    }
}

/// The largest number of rows in one answer, as the vault takes it.
fn most() -> u32 {
    u32::try_from(MOST_ROWS).unwrap_or(u32::MAX)
}

/// A login as a message carries it. A name or a username that no message can carry was not saved by
/// `kexatd`, so the record counts as damaged.
fn row(record: kexat_core::Row) -> Result<Row, VaultError> {
    let text = |stored: String| Text::new(stored.into_bytes()).map_err(|_| VaultError::Damaged);
    Ok(Row {
        id: record.id,
        kind: record.kind,
        name: text(record.name)?,
        username: text(record.username)?,
        website: text(record.website)?,
        version: record.version,
    })
}

/// Where the core takes a new password from.
fn new_value(given: Option<&SecretBuf>) -> Value<'_> {
    given.map_or(Value::Generated, Value::Given)
}

/// The code that `kexat` gets for an error of the vault.
const fn refusal(error: VaultError) -> Refusal {
    match error {
        VaultError::Exists | VaultError::Invalid => Refusal::InvalidRequest,
        VaultError::NotFound => Refusal::NothingAvailable,
        VaultError::BadHost => Refusal::BadHost,
        VaultError::Conflict => Refusal::VersionConflict,
        VaultError::Random => Refusal::RandomError,
        _ => Refusal::StorageError,
    }
}
