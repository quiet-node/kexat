//! The connection to `kexatd`.

use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

use kexat_ipc::{
    BUILD, Call, Deadline, FRAME_TIME, FrameError, Kind, RUN_FOLDER, Refusal, Reply, Row, SOCKET,
    TimedStream, VAULT_FOLDER, VaultState, Version, read_reply, write_call,
};
use kexat_sys::{NotPrivate, PrivateKind, SecretBuf, open_private};
use kexat_types::{ItemId, VersionNumber};

use crate::problem::Problem;

/// The pause between two tries.
pub(crate) const PAUSE: Duration = Duration::from_millis(50);

/// Whether there is a vault in the trial folder, whole or damaged.
///
/// # Errors
///
/// [`Problem::OpenFolder`] if the folder cannot be searched. A vault is never called missing then.
pub(crate) fn has_vault(folder: &Path) -> Result<bool, Problem> {
    match fs::symlink_metadata(folder.join(VAULT_FOLDER)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Problem::OpenFolder),
    }
}

/// The problem of a command that needs an open vault, in this state of the vault.
const fn without_vault(state: VaultState) -> Problem {
    match state {
        VaultState::Degraded { reason, detail } => Problem::Degraded { reason, detail },
        VaultState::Uninitialized => Problem::NoVault,
        // It was open at the hello.
        VaultState::Unlocked => Problem::VaultMoved,
    }
}

/// A connection after its hello.
#[derive(Debug)]
pub(crate) struct Client {
    stream: UnixStream,
    op_id: u64,
    /// The state of the vault at the hello.
    state: VaultState,
}

impl Client {
    /// Connects to the `kexatd` of the trial folder and exchanges the hello. A `kexatd` that serves as
    /// many connections as it can, or that is ending, closes a new one without an answer. Nothing was
    /// carried out then, so this tries again for a while.
    ///
    /// # Errors
    ///
    /// [`Problem::NoFolder`] if the trial folder is missing, [`Problem::NotRunning`] if nobody listens,
    /// [`Problem::Busy`] if no try got an answer, and the problem of the folder or of the hello.
    pub(crate) fn connect(folder: &Path) -> Result<Self, Problem> {
        let deadline = Deadline::after(FRAME_TIME);
        loop {
            match Self::connect_once(folder) {
                Err(Problem::Busy) if deadline.left().is_ok() => thread::sleep(PAUSE),
                other => return other,
            }
        }
    }

    fn connect_once(folder: &Path) -> Result<Self, Problem> {
        let owner = open_private(folder, PrivateKind::Folder)
            .map_err(|refused| match refused {
                NotPrivate::Missing => Problem::NoFolder,
                _ => Problem::OpenFolder,
            })?
            .metadata()
            .map_err(|_| Problem::OpenFolder)?
            .uid();
        let path = folder.join(RUN_FOLDER).join(SOCKET);
        let stream = UnixStream::connect(path).map_err(|_| Problem::NotRunning)?;
        // The check comes before the first byte. It fails when the other side has closed already.
        if kexat_sys::peer_uid(&stream).map_err(|_| Problem::Busy)? != owner {
            return Err(Problem::NoAnswer);
        }
        let mut client = Self {
            stream,
            op_id: 0,
            state: VaultState::Uninitialized,
        };
        match client.exchange(Kind::Hello, &Call::Hello { build: BUILD }) {
            Ok(Reply::Hello {
                build: BUILD,
                state,
            }) => {
                client.state = state;
                Ok(client)
            }
            Ok(Reply::Hello { .. }) => Err(Problem::OtherBuild),
            Err(Problem::Closed) => Err(Problem::Busy),
            Err(problem) => Err(problem),
            Ok(_) => Err(Problem::NoAnswer),
        }
    }

    /// Connects, and requires that the vault is there.
    ///
    /// # Errors
    ///
    /// As [`Client::connect`] and [`Client::require_vault`]. Without a `kexatd` the folder tells whether
    /// there is a vault, since the next step of the owner is a setup then, not a start.
    pub(crate) fn with_vault(folder: &Path) -> Result<Self, Problem> {
        match Self::connect(folder) {
            Err(Problem::NotRunning) if !has_vault(folder)? => Err(Problem::NoVault),
            client => client?.require_vault(),
        }
    }

    /// Requires that the vault was open at the hello.
    ///
    /// # Errors
    ///
    /// [`Problem::NoVault`] or [`Problem::Degraded`].
    pub(crate) fn require_vault(self) -> Result<Self, Problem> {
        match self.state {
            VaultState::Unlocked => Ok(self),
            state => Err(without_vault(state)),
        }
    }

    /// Sends one request and reads its answer. Each has its own time limit. A refusal is a problem.
    pub(crate) fn exchange(&mut self, kind: Kind, call: &Call<'_>) -> Result<Reply, Problem> {
        self.op_id = self.op_id.checked_add(1).ok_or(Problem::NoAnswer)?;
        // A `kexatd` that refuses and closes can end the writing early. Its answer says why.
        let _ = write_call(&mut self.limited(), self.op_id, call);
        let reply = read_reply(&mut self.limited(), self.op_id, kind);
        let reply = reply.map_err(|error| match error {
            FrameError::Stream(
                io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::BrokenPipe,
            ) => Problem::Closed,
            _ => Problem::NoAnswer,
        });
        match reply? {
            Reply::Refused(refusal) => Err(match refusal {
                Refusal::ClientOutdated => Problem::OtherBuild,
                Refusal::InvalidRequest => Problem::Rejected,
                Refusal::VaultLocked => without_vault(self.state),
                Refusal::NothingAvailable => Problem::NotFound,
                Refusal::StorageError => Problem::Storage,
                Refusal::BadHost => Problem::BadHost,
                Refusal::VersionConflict => Problem::Changed,
                Refusal::RandomError => Problem::NoRandom,
            }),
            reply => Ok(reply),
        }
    }

    /// The socket with the time for one frame.
    fn limited(&self) -> TimedStream<'_> {
        TimedStream::new(&self.stream, Deadline::after(FRAME_TIME))
    }

    /// Sends a request that changes a login, and returns the version that it has then.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn change(&mut self, kind: Kind, call: &Call<'_>) -> Result<VersionNumber, Problem> {
        match self.exchange(kind, call)? {
            Reply::Changed { version } => Ok(version),
            _ => Err(Problem::NoAnswer),
        }
    }

    /// Reads all logins or all deleted ones, page by page, without their passwords.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn logins(&mut self, deleted: bool) -> Result<Vec<Row>, Problem> {
        pages(|last: Option<&Row>| {
            let after = last.map(|row| row.id);
            match self.exchange(Kind::List, &Call::List { after, deleted })? {
                Reply::Rows { rows, more } => Ok((rows, more)),
                _ => Err(Problem::NoAnswer),
            }
        })
    }

    /// Reads all versions of a login, page by page, without their passwords.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn versions(&mut self, id: ItemId) -> Result<Vec<Version>, Problem> {
        pages(|last: Option<&Version>| {
            let after = last.map(|version| version.number);
            match self.exchange(Kind::Versions, &Call::Versions { id, after })? {
                Reply::Versions { versions, more } => Ok((versions, more)),
                _ => Err(Problem::NoAnswer),
            }
        })
    }

    /// Reads the current password, or the one of this version, straight into locked memory.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn password(
        &mut self,
        id: ItemId,
        version: Option<VersionNumber>,
    ) -> Result<SecretBuf, Problem> {
        let call = Call::Reveal { id, version };
        let Reply::Value { length } = self.exchange(Kind::Reveal, &call)? else {
            return Err(Problem::NoAnswer);
        };
        let length = usize::try_from(length).map_err(|_| Problem::NoAnswer)?;
        let mut value = SecretBuf::new(length).map_err(|_| Problem::System)?;
        let read = self.limited().read_exact(value.expose_mut());
        read.map_err(|_| Problem::NoAnswer)?;
        Ok(value)
    }

    /// Asks for the end of `kexatd` and waits until its process is gone, so that a new one can start.
    ///
    /// # Errors
    ///
    /// The problem of the exchange. After [`Problem::Storage`] the process ends as well.
    pub(crate) fn stop(mut self) -> Result<(), Problem> {
        let stopped = self.exchange(Kind::Stop, &Call::Stop);
        if matches!(stopped, Ok(_) | Err(Problem::Storage)) {
            // The process holds its end of the connection until it is gone.
            match self.limited().read(&mut [0]) {
                Ok(0) => {}
                _ => return Err(Problem::NoAnswer),
            }
        }
        stopped.map(|_| ())
    }
}

/// Collects the rows of all pages. `page` gets the last row so far, and says whether more follow.
fn pages<T>(
    mut page: impl FnMut(Option<&T>) -> Result<(Vec<T>, bool), Problem>,
) -> Result<Vec<T>, Problem> {
    let mut all = Vec::new();
    loop {
        let (rows, more) = page(all.last())?;
        // Without this the loop would never end.
        if more && rows.is_empty() {
            return Err(Problem::NoAnswer);
        }
        all.extend(rows);
        if !more {
            return Ok(all);
        }
    }
}
