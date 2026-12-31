//! The one thread that owns the vault (ADR 0055, item 5). It never touches a socket.

use std::mem;
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender};

use kexat_core::{New, Value, Vault, VaultError};
use kexat_ipc::{MOST_ROWS, Refusal, Row, Text, VaultState};
use kexat_sys::SecretBuf;
use kexat_types::ItemId;

/// What a connection asks the vault for.
pub(crate) enum Task {
    /// The state alone.
    State,
    /// A new vault.
    Setup,
    /// A new login.
    Add {
        /// Its name.
        name: Text,
        /// Its username.
        username: Text,
        /// Its password.
        value: SecretBuf,
    },
    /// The password of a login.
    Reveal(ItemId),
    /// The logins after this id.
    List(Option<ItemId>),
    /// The end of `kexatd`.
    Stop,
}

/// What the vault gives back.
pub(crate) enum Outcome {
    /// It is done, and there is nothing to say.
    Done,
    /// The id of the new login.
    Added(ItemId),
    /// A password.
    Value(SecretBuf),
    /// At most [`MOST_ROWS`] logins, and whether there are more.
    Rows(Vec<Row>, bool),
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

/// Does the jobs one after the other, and returns when one asked for the end. The vault is closed by
/// then.
pub(crate) fn run(folder: &Path, mut held: Held, jobs: &Receiver<Job>) {
    for Job { task, reply } in jobs {
        let stop = matches!(task, Task::Stop);
        let outcome = work(folder, &mut held, task);
        let outcome = outcome.unwrap_or_else(|error| Outcome::Refused(refusal(error)));
        // A connection that is gone has no use for its answer.
        let _ = reply.send((held.state(), outcome));
        if stop {
            return;
        }
    }
}

/// Does one task. Without an open vault it only makes a new one, where there is none, and ends.
fn work(folder: &Path, held: &mut Held, task: Task) -> Result<Outcome, VaultError> {
    match (task, held) {
        (Task::State, _) => Ok(Outcome::Done),
        (Task::Stop, held) => match mem::replace(held, Held::Missing) {
            Held::Open(vault) => vault.close().map(|()| Outcome::Done),
            _ => Ok(Outcome::Done),
        },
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
            Task::Add {
                name,
                username,
                value,
            },
            Held::Open(vault),
        ) => vault
            .add(&New::Login {
                name: name.as_str(),
                username: username.as_str(),
                website: "",
                password: Value::Given(&value),
            })
            .map(Outcome::Added),
        (Task::Reveal(id), Held::Open(vault)) => vault.value(id, None).map(Outcome::Value),
        (Task::List(after), Held::Open(vault)) => {
            let most = u32::try_from(MOST_ROWS).unwrap_or(u32::MAX);
            let (rows, more) = vault.list(after, most, false)?;
            let rows = rows.into_iter().map(row).collect::<Result<_, _>>()?;
            Ok(Outcome::Rows(rows, more))
        }
        _ => Ok(Outcome::Refused(Refusal::VaultLocked)),
    }
}

/// A login as a message carries it. A name or a username that no message can carry was not saved by
/// `kexatd`, so the record counts as damaged.
fn row(login: kexat_core::Row) -> Result<Row, VaultError> {
    let text = |stored: String| Text::new(stored.into_bytes()).map_err(|_| VaultError::Damaged);
    Ok(Row {
        id: login.id,
        name: text(login.name)?,
        username: text(login.username)?,
    })
}

/// The code that `kexat` gets for an error of the vault.
const fn refusal(error: VaultError) -> Refusal {
    match error {
        VaultError::Exists | VaultError::Invalid => Refusal::InvalidRequest,
        VaultError::NotFound => Refusal::NothingAvailable,
        _ => Refusal::StorageError,
    }
}
