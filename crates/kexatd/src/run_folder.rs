//! The lock on the trial folder, the folder `run/` with the socket, and the thread that accepts connections.

use std::fs::{self, DirBuilder, File, Metadata, TryLockError};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::time::Duration;
use std::{process, thread};

use kexat_ipc::{RUN_FOLDER, SOCKET, lock_folder, private_folder};

use crate::connection::{End, serve};
use crate::vault::Job;

/// The largest number of connections at one time. One more is closed at once.
pub(crate) const MOST_CONNECTIONS: usize = 8;

/// The pause after a failed `accept`, for example when the process has no file descriptor left.
const PAUSE: Duration = Duration::from_millis(100);

/// Why `kexatd` does not start.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StartError {
    /// Another `kexatd` holds the lock.
    Running,
    /// A folder is missing or open to others, or the system refused a call.
    Other,
}

impl From<io::Error> for StartError {
    fn from(_: io::Error) -> Self {
        Self::Other
    }
}

/// The folder `run/`, and the lock on the trial folder, which lasts as long as the process.
pub(crate) struct RunFolder {
    path: PathBuf,
    /// The user id of the trial folder's owner.
    owner: u32,
    _lock: File,
}

impl RunFolder {
    /// Checks and locks the trial folder, and makes `run/` if it is missing.
    ///
    /// # Errors
    ///
    /// The reason not to start.
    pub(crate) fn open(folder: &Path) -> Result<Self, StartError> {
        let owner = private_folder(folder)?;
        let lock = lock_folder(folder).map_err(|error| match error {
            TryLockError::WouldBlock => StartError::Running,
            TryLockError::Error(_) => StartError::Other,
        })?;
        let path = folder.join(RUN_FOLDER);
        match DirBuilder::new().mode(0o700).create(&path) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error.into()),
            _ => {}
        }
        if private_folder(&path)? != owner {
            return Err(StartError::Other);
        }
        Ok(Self {
            path,
            owner,
            _lock: lock,
        })
    }

    /// Makes the socket. One that an earlier `kexatd` left behind goes first: the lock proves that
    /// nobody uses it any more.
    ///
    /// # Errors
    ///
    /// The error of the system, and [`io::ErrorKind::PermissionDenied`] if the folder does not belong
    /// to the user of this process.
    pub(crate) fn listen(&self) -> io::Result<(Listener, Place)> {
        let path = self.path.join(SOCKET);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let socket = UnixListener::bind(&path)?;
        // The system gives the new socket the user id of this process, which the peers have to share.
        let place = Place::of(path)?;
        let user = place.found.uid();
        if user != self.owner {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok((Listener { socket, user }, place))
    }
}

/// The path of the socket, and what was found there after the start.
pub(crate) struct Place {
    path: PathBuf,
    found: Metadata,
}

impl Place {
    fn of(path: PathBuf) -> io::Result<Self> {
        let found = fs::symlink_metadata(&path)?;
        Ok(Self { path, found })
    }

    /// Whether a new connection still gets to this process. It does not once the socket or a folder
    /// above it was deleted, moved or replaced.
    pub(crate) fn is_ours(&self) -> bool {
        let same = |now: Metadata| (now.dev(), now.ino()) == (self.found.dev(), self.found.ino());
        fs::symlink_metadata(&self.path).is_ok_and(same)
    }

    /// Removes the socket, unless the path leads to another one by now. This process still holds the
    /// lock on its folder, so another `kexatd` can have a socket there only when the folder was replaced.
    pub(crate) fn remove(&self) {
        if self.is_ours() {
            // The next start replaces a socket that stays.
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// The socket, and the user id that every peer must have.
pub(crate) struct Listener {
    socket: UnixListener,
    user: u32,
}

impl Listener {
    /// Accepts connections until the process ends, and gives each its own thread.
    pub(crate) fn accept_all(&self, jobs: &SyncSender<Job>) {
        // Each connection holds a copy, so the number of copies counts the connections.
        let place = Arc::new(());
        loop {
            let Ok((stream, _)) = self.socket.accept() else {
                thread::sleep(PAUSE);
                continue;
            };
            if Arc::strong_count(&place) > MOST_CONNECTIONS {
                continue;
            }
            let (place, jobs, user) = (Arc::clone(&place), jobs.clone(), self.user);
            // Without a thread the connection is closed, and the peer reports that.
            let _ = thread::Builder::new().spawn(move || {
                let _place = place;
                // The check comes before the first byte. An error counts as a stranger.
                let known = kexat_sys::peer_uid(&stream).is_ok_and(|peer| peer == user);
                if known && serve(&stream, &jobs) == End::Stopped {
                    process::exit(0);
                }
            });
        }
    }
}
