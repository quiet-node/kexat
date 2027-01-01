//! The folder of Kexat, the lock on it, and the socket in its folder `run` (ADR 0059, amendment of
//! 2026-12-31, items 2 and 3).

use std::fs::{self, DirBuilder, File, TryLockError};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt};
use std::os::unix::net::UnixListener;
use std::path::Path;

use kexat_ipc::place::{EXIT_FOLDER, EXIT_RUNNING, RUN_FOLDER, SOCKET};
use kexat_sys::{NotPrivate, PrivateKind, open_private};

use crate::EXIT_OTHER;

/// Makes `folder`, the one of Kexat, if it is missing, takes the lock on it and makes the socket. Gives
/// back both: the lock ends when the file is closed, so the caller keeps it as long as the process lives.
///
/// The lock is on the folder itself and not on a file in it, which somebody could delete. It is taken on
/// the same open folder that was checked. Nothing in the folder is looked at or changed without it, so
/// it also keeps two setups of two processes apart, which `kexat_store::create` asks of its caller.
///
/// # Errors
///
/// The exit code: [`EXIT_RUNNING`] when another process holds the lock, [`EXIT_FOLDER`] when one of the
/// folders or the entry in the place of the socket is refused, and [`EXIT_OTHER`] when the system fails a
/// call, also because the path of the socket is too long.
pub(crate) fn open(folder: &Path) -> Result<(UnixListener, File), u8> {
    let lock = private_folder(folder)?;
    lock.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => EXIT_RUNNING,
        TryLockError::Error(_) => EXIT_OTHER,
    })?;
    // A power cut can take the name of a new folder away, with the vault in it, until the folder around
    // it is flushed. ADR 0016 (amendment of 2027-01-01, point 2) asks the same for the name of the vault.
    // It happens at each start, because an earlier one can have been killed before it.
    let around = folder.parent().ok_or(EXIT_OTHER)?;
    File::open(around)
        .and_then(|around| around.sync_all())
        .map_err(|_| EXIT_OTHER)?;
    let run = folder.join(RUN_FOLDER);
    private_folder(&run)?;
    Ok((listen(&run.join(SOCKET))?, lock))
}

/// Makes the folder with mode 0700 if nothing is there, and opens it if it is private. A folder that
/// fails the check stays as it is, also a new one. The folder around it is never made.
///
/// # Errors
///
/// [`EXIT_FOLDER`] for a folder that fails the check, and [`EXIT_OTHER`] when there is none to judge.
fn private_folder(path: &Path) -> Result<File, u8> {
    // The check after it tells whether a private folder is there, whatever this call says.
    let _ = DirBuilder::new().mode(0o700).create(path);
    open_private(path, PrivateKind::Folder).map_err(|error| match error {
        // The system did not make the folder, for example on a full disk, or did not let it be read.
        NotPrivate::Missing | NotPrivate::Unreadable => EXIT_OTHER,
        _ => EXIT_FOLDER,
    })
}

/// Makes the socket. One that is there already is from a `kexatd` that has ended, because the caller
/// holds the lock, so it is removed. Anything else is not from Kexat: it could be worth something to the
/// person who put it there, and macOS would follow a link to make the socket elsewhere.
///
/// # Errors
///
/// [`EXIT_FOLDER`] for such an entry, which stays, and [`EXIT_OTHER`] when the system fails a call.
fn listen(path: &Path) -> Result<UnixListener, u8> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.file_type().is_socket() => {
            fs::remove_file(path).map_err(|_| EXIT_OTHER)?;
        }
        Ok(_) => return Err(EXIT_FOLDER),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(EXIT_OTHER),
    }
    UnixListener::bind(path).map_err(|_| EXIT_OTHER)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::process;

    use kexat_ipc::place::{FOLDER, socket_path};

    use super::*;

    /// A home folder of one test, which goes when the test ends. It is in `/tmp` and not in the folder
    /// for temporary files, whose path on a Mac is too long for a socket.
    pub(crate) struct Home(pub(crate) PathBuf);

    impl Home {
        pub(crate) fn new(test: &str) -> Self {
            let name = format!("kexatd-{}-{test}", process::id());
            let home = Self(Path::new("/tmp").canonicalize().unwrap().join(name));
            fs::create_dir_all(home.folder().parent().unwrap()).unwrap();
            home
        }

        /// The folder of Kexat, which is not there yet.
        pub(crate) fn folder(&self) -> PathBuf {
            self.0.join(FOLDER)
        }

        /// The folder of the socket, made like the one of Kexat around it.
        fn run(&self) -> PathBuf {
            let run = self.folder().join(RUN_FOLDER);
            private_folder(&self.folder()).unwrap();
            private_folder(&run).unwrap();
            run
        }

        fn refusal(&self) -> Option<u8> {
            open(&self.folder()).err()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o7777
    }

    #[test]
    fn a_first_start_makes_both_folders_and_the_socket() {
        let home = Home::new("first");
        let (_listener, _lock) = open(&home.folder()).unwrap();
        assert_eq!(mode(&home.folder()), 0o700);
        assert_eq!(mode(&home.folder().join(RUN_FOLDER)), 0o700);
        UnixStream::connect(socket_path(&home.0).unwrap()).unwrap();
    }

    #[test]
    fn the_second_start_changes_nothing_until_the_first_has_ended() {
        let home = Home::new("second");
        let socket = socket_path(&home.0).unwrap();
        let first = open(&home.folder()).unwrap();
        assert_eq!(home.refusal(), Some(EXIT_RUNNING));
        UnixStream::connect(&socket).unwrap();

        // The socket stays behind, as after a kill, and nobody listens there.
        drop(first);
        assert!(UnixStream::connect(&socket).is_err());
        let _next = open(&home.folder()).unwrap();
        UnixStream::connect(&socket).unwrap();
    }

    #[test]
    fn a_folder_that_others_can_open_is_refused_and_not_repaired() {
        let home = Home::new("mode");
        for folder in [home.run(), home.folder()] {
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(home.refusal(), Some(EXIT_FOLDER));
            assert_eq!(mode(&folder), 0o755);
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        }
        assert_eq!(home.refusal(), None);
    }

    #[test]
    fn a_link_in_the_place_of_a_folder_is_refused() {
        let home = Home::new("link");
        let target = home.0.join("target");
        private_folder(&target).unwrap();
        symlink(&target, home.folder()).unwrap();
        assert_eq!(home.refusal(), Some(EXIT_FOLDER));

        fs::remove_file(home.folder()).unwrap();
        let run = home.run();
        fs::remove_dir(&run).unwrap();
        symlink(&target, &run).unwrap();
        assert_eq!(home.refusal(), Some(EXIT_FOLDER));
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }

    #[test]
    fn what_is_no_socket_stays_in_its_place() {
        let home = Home::new("foreign");
        home.run();
        let socket = socket_path(&home.0).unwrap();
        fs::write(&socket, "made-up").unwrap();
        assert_eq!(home.refusal(), Some(EXIT_FOLDER));
        assert_eq!(fs::read(&socket).unwrap(), b"made-up");

        fs::remove_file(&socket).unwrap();
        let target = home.0.join("target");
        symlink(&target, &socket).unwrap();
        assert_eq!(home.refusal(), Some(EXIT_FOLDER));
        assert!(fs::symlink_metadata(&target).is_err());
    }

    #[test]
    fn a_missing_folder_around_it_and_a_path_that_is_too_long_are_no_refusal() {
        let home = Home::new("around");
        let around = home.folder().parent().unwrap().to_path_buf();
        fs::remove_dir(&around).unwrap();
        assert_eq!(home.refusal(), Some(EXIT_OTHER));
        assert!(!around.exists());

        let long = Home::new(&"a".repeat(60));
        assert_eq!(long.refusal(), Some(EXIT_OTHER));
    }
}
