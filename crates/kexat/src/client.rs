//! The connection to `kexatd`.

use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::path::Path;

use kexat_ipc::{
    BUILD, Call, Deadline, FRAME_TIME, FrameError, Kind, RUN_FOLDER, Refusal, Reply, Row, SOCKET,
    TimedStream, VaultState, private_folder, read_reply, write_call,
};
use kexat_sys::SecretBuf;
use kexat_types::ItemId;

use crate::problem::Problem;

/// A connection after its hello.
#[derive(Debug)]
pub(crate) struct Client {
    stream: UnixStream,
    op_id: u64,
    /// The state of the vault at the hello.
    state: VaultState,
}

impl Client {
    /// Connects to the `kexatd` of the trial folder and exchanges the hello.
    ///
    /// # Errors
    ///
    /// [`Problem::NoVault`] if the trial folder is missing, [`Problem::NotRunning`] if nobody listens,
    /// and the problem of the folder or of the hello.
    pub(crate) fn connect(folder: &Path) -> Result<Self, Problem> {
        let owner = private_folder(folder).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Problem::NoVault,
            _ => Problem::OpenFolder,
        })?;
        let path = folder.join(RUN_FOLDER).join(SOCKET);
        let stream = UnixStream::connect(path).map_err(|_| Problem::NotRunning)?;
        // The check comes before the first byte. An error counts as a stranger.
        if !kexat_sys::peer_uid(&stream).is_ok_and(|peer| peer == owner) {
            return Err(Problem::NoAnswer);
        }
        let mut client = Self {
            stream,
            op_id: 0,
            state: VaultState::Uninitialized,
        };
        match client.exchange(Kind::Hello, &Call::Hello { build: BUILD })? {
            Reply::Hello {
                build: BUILD,
                state,
            } => {
                client.state = state;
                Ok(client)
            }
            Reply::Hello { .. } => Err(Problem::OtherBuild),
            _ => Err(Problem::NoAnswer),
        }
    }

    /// Connects, and requires that the vault is there.
    ///
    /// # Errors
    ///
    /// As [`Client::connect`] and [`Client::require_vault`].
    pub(crate) fn with_vault(folder: &Path) -> Result<Self, Problem> {
        Self::connect(folder)?.require_vault()
    }

    /// Requires that the vault was open at the hello.
    ///
    /// # Errors
    ///
    /// [`Problem::NoVault`] or [`Problem::Degraded`].
    pub(crate) fn require_vault(self) -> Result<Self, Problem> {
        match self.state {
            VaultState::Unlocked => Ok(self),
            VaultState::Uninitialized => Err(Problem::NoVault),
            VaultState::Degraded { reason, detail } => Err(Problem::Degraded { reason, detail }),
        }
    }

    /// Sends one request and reads its answer. Each has its own time limit. A refusal is a problem.
    pub(crate) fn exchange(&mut self, kind: Kind, call: &Call<'_>) -> Result<Reply, Problem> {
        self.op_id = self.op_id.checked_add(1).ok_or(Problem::NoAnswer)?;
        // A `kexatd` that refuses and closes can end the writing early. Its answer says why.
        let _ = write_call(&mut self.limited(), self.op_id, call);
        let reply = read_reply(&mut self.limited(), self.op_id, kind);
        match reply.map_err(|_: FrameError| Problem::NoAnswer)? {
            Reply::Refused(refusal) => Err(match refusal {
                Refusal::ClientOutdated => Problem::OtherBuild,
                Refusal::InvalidRequest => Problem::Rejected,
                Refusal::VaultLocked => Problem::NoVault,
                Refusal::NothingAvailable => Problem::NotFound,
                Refusal::StorageError => Problem::Storage,
            }),
            reply => Ok(reply),
        }
    }

    /// The socket with the time for one frame.
    fn limited(&self) -> TimedStream<'_> {
        TimedStream::new(&self.stream, Deadline::after(FRAME_TIME))
    }

    /// Reads all logins, page by page, without their passwords.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn logins(&mut self) -> Result<Vec<Row>, Problem> {
        let mut all: Vec<Row> = Vec::new();
        loop {
            let after = all.last().map(|row| row.id);
            let Reply::Rows { rows, more } = self.exchange(Kind::List, &Call::List { after })?
            else {
                return Err(Problem::NoAnswer);
            };
            let is_empty = rows.is_empty();
            all.extend(rows);
            match (more, is_empty) {
                (false, _) => return Ok(all),
                // Without this the loop would never end.
                (true, true) => return Err(Problem::NoAnswer),
                (true, false) => {}
            }
        }
    }

    /// Reads a password straight into locked memory.
    ///
    /// # Errors
    ///
    /// The problem of the exchange.
    pub(crate) fn password(&mut self, id: ItemId) -> Result<SecretBuf, Problem> {
        let Reply::Value { length } = self.exchange(Kind::Reveal, &Call::Reveal { id })? else {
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
