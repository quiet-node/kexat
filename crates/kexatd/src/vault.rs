//! The vault, which belongs to one thread (ADR 0055, item 5). That thread never touches a socket.

use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender};

use kexat_ipc::message::{Fault, SetupError, VaultState};
use kexat_store::{OpenVault, StoreError};

/// The folder of the vault in the folder of Kexat. Only `kexat_store::create` makes it.
pub(crate) const VAULT_FOLDER: &str = "vault";

/// The fault for any cause without a reason of its own (ADR 0060, amendment of 2026-12-31, point 4).
const OTHER: Fault = Fault::new(12, 0).unwrap();

/// What a connection asks the vault for, with the way back for the answer.
pub(crate) enum Job {
    /// The state of the vault.
    State(SyncSender<VaultState>),
    /// A new vault. The answer is the outcome, and the state after it.
    Setup(SyncSender<(Result<(), SetupError>, VaultState)>),
}

/// What this process knows of the vault.
struct Vault {
    state: VaultState,
    /// The open vault, which is there exactly in the state unlocked.
    _open: Option<OpenVault>,
}

impl Vault {
    /// Opens the vault in `folder`. This repairs and deletes nothing.
    fn open(folder: &Path) -> Self {
        match kexat_store::open(folder) {
            Ok(vault) => Self {
                state: VaultState::Unlocked,
                _open: Some(vault),
            },
            Err(error) => Self::refused(error),
        }
    }

    /// No open vault, for this reason.
    const fn refused(error: StoreError) -> Self {
        Self {
            state: state_after(error),
            _open: None,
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
        // An open never ends with the first two.
        StoreError::Exists
        | StoreError::Leftover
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

/// Opens the vault in `folder` and does the jobs one after the other, so two setups never run at once.
/// It returns when no connection can come any more.
///
/// The caller runs this on the first thread of the process, whose stack has just under 8 MiB on a Mac. A
/// database needs a thread with at least 256 KiB, because a crafted file can use up a smaller stack and
/// end the process (ADR 0013, amendment of 2026-12-31 on the limits of SQLite, point 5).
pub(crate) fn run(folder: &Path, jobs: &Receiver<Job>) {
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
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;
    use std::path::PathBuf;
    use std::sync::mpsc::sync_channel;

    use super::*;
    use crate::run_folder::tests::Home;

    /// The state degraded with these numbers.
    fn degraded(reason: u16, detail: u32) -> VaultState {
        VaultState::Degraded(Fault::new(reason, detail).unwrap())
    }

    /// The place of a vault in a private folder, where nothing is yet.
    fn place(home: &Home) -> PathBuf {
        let folder = home.folder();
        fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
        folder.join(VAULT_FOLDER)
    }

    /// What a setup gives: its outcome and the state after it.
    type Answer = (Result<(), SetupError>, VaultState);

    /// What a new start with these jobs answers: the state at the start, then that of each setup.
    fn answers(folder: &Path, setups: usize) -> (VaultState, Vec<Answer>) {
        let (jobs, inbox) = sync_channel(8);
        let (state, found) = sync_channel(1);
        let (outcome, outcomes) = sync_channel(8);
        jobs.send(Job::State(state)).unwrap();
        for _ in 0..setups {
            jobs.send(Job::Setup(outcome.clone())).unwrap();
        }
        drop((jobs, outcome));
        run(folder, &inbox);
        (found.recv().unwrap(), outcomes.iter().collect())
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

    #[test]
    fn the_answer_of_setup_follows_from_the_state_after_it() {
        let errors = [
            StoreError::Exists,
            StoreError::NotFound,
            StoreError::NotPrivate,
            StoreError::Leftover,
            StoreError::DataMissing(0),
            StoreError::Damaged,
            StoreError::UnknownFormat,
            StoreError::Guard,
            StoreError::NotStarted,
            StoreError::Storage,
        ];
        for made in errors.map(Err).into_iter().chain([Ok(())]) {
            let none = outcome(made, VaultState::Uninitialized);
            assert_eq!(none, Err(SetupError::StorageError), "{made:?}");
            let refused = match made {
                Err(StoreError::Exists | StoreError::Guard | StoreError::NotStarted) => {
                    SetupError::VaultLocked
                }
                _ => SetupError::StorageError,
            };
            assert_eq!(outcome(made, degraded(5, 0)), Err(refused), "{made:?}");
            let open = match made {
                Err(StoreError::Exists) => Err(SetupError::VaultExists),
                _ => Ok(()),
            };
            assert_eq!(outcome(made, VaultState::Unlocked), open, "{made:?}");
        }
    }

    #[test]
    fn a_setup_leaves_a_vault_that_opens_at_the_next_start() {
        let home = Home::new("setup");
        let folder = place(&home);
        let unlocked = VaultState::Unlocked;
        let exists = (Err(SetupError::VaultExists), unlocked);
        let first = answers(&folder, 2);
        assert_eq!(
            first,
            (VaultState::Uninitialized, vec![(Ok(()), unlocked), exists])
        );
        assert_eq!(answers(&folder, 1), (unlocked, vec![exists]));
    }

    #[test]
    fn a_vault_that_does_not_open_is_reported_and_left_alone() {
        let home = Home::new("damaged");
        let folder = place(&home);
        answers(&folder, 1);
        let key_file = folder.join("vault.key");
        fs::write(&key_file, "made-up").unwrap();
        let state = degraded(4, 7);
        let refused = (Err(SetupError::VaultLocked), state);
        assert_eq!(answers(&folder, 2), (state, vec![refused; 2]));
        assert_eq!(fs::read(&key_file).unwrap(), b"made-up");
    }

    /// The same process serves the next setup once the cause is gone.
    #[test]
    fn a_foreign_entry_in_the_way_of_a_setup_stays_there() {
        let home = Home::new("leftover");
        let folder = place(&home);
        let foreign = folder.with_extension("new");
        fs::write(&foreign, "made-up").unwrap();
        let mut vault = Vault::open(&folder);
        assert_eq!(vault.setup(&folder), Err(SetupError::StorageError));
        assert_eq!(vault.state, VaultState::Uninitialized);
        assert_eq!(fs::read(&foreign).unwrap(), b"made-up");

        fs::remove_file(&foreign).unwrap();
        assert_eq!(vault.setup(&folder), Ok(()));
        assert_eq!(vault.state, VaultState::Unlocked);
    }
}
