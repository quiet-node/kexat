//! Where the folder of Kexat and the socket of the vault are. The links on the way are looked up, and
//! nothing here opens or makes a file.

use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The one folder of 0.0.1, in the home folder (ADR 0059, amendment of 2026-12-31, item 2).
pub const FOLDER: &str = "Library/Application Support/kexat";

/// The folder of the socket in [`FOLDER`]. The vault has a folder of its own beside it, which appears
/// only as the last step of a setup, while the socket is needed before.
pub const RUN_FOLDER: &str = "run";

/// The name of the socket in [`RUN_FOLDER`].
pub const SOCKET: &str = "agent.sock";

/// The exit code of a `kexatd` that did not start because another one holds the lock on [`FOLDER`].
/// `kexat` then goes on waiting for that other one.
pub const EXIT_RUNNING: u8 = 3;

/// The exit code of a `kexatd` that refused a folder or what lies in the place of its socket.
pub const EXIT_FOLDER: u8 = 4;

/// The exit code of a `kexatd` that had started, and ended because it could not accept a connection.
pub const EXIT_ACCEPT: u8 = 5;

/// The most bytes that the path of a socket may have: `sun_path` of macOS has 104, and the last one
/// is the closing zero (`bsd/sys/un.h` of Apple's XNU, IMPLEMENTATION_PLAN section 2.1).
const MAX_PATH: usize = 103;

/// Why there is no path for the socket. The path itself is not kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoSocketPath {
    /// What is around the folder of Kexat is missing, is no folder or cannot be searched.
    NoFolder,
    /// The path is longer than macOS takes.
    TooLong,
}

/// The folder of Kexat in the folder `home`, an absolute path. It may be missing.
///
/// The links in the path of the folder around it are followed. `kexat` and `kexatd` both ask here, so
/// they name the same folder. A link in the place of the folder itself stays, for `kexatd` to refuse.
///
/// # Errors
///
/// The error of the system when what is around it is missing, is no folder or cannot be searched.
pub fn folder(home: &Path) -> io::Result<PathBuf> {
    let folder = home.join(FOLDER);
    let folder = match (folder.parent(), folder.file_name()) {
        (Some(around), Some(name)) => around.canonicalize()?.join(name),
        _ => return Err(ErrorKind::NotFound.into()),
    };
    // Only a folder that this user may search can answer whether it holds the name.
    match folder.symlink_metadata() {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(folder),
    }
}

/// The path of the socket of the user with this home folder, in the folder that [`folder`] gives.
///
/// # Errors
///
/// [`NoSocketPath::NoFolder`] if [`folder`] fails, and [`NoSocketPath::TooLong`] if the path has more
/// than 103 bytes.
pub fn socket_path(home: &Path) -> Result<PathBuf, NoSocketPath> {
    socket_in(&folder(home).map_err(|_| NoSocketPath::NoFolder)?)
}

/// The path of the socket in `folder`, the one of Kexat. It fails only with [`NoSocketPath::TooLong`].
fn socket_in(folder: &Path) -> Result<PathBuf, NoSocketPath> {
    let path = folder.join(RUN_FOLDER).join(SOCKET);
    if path.as_os_str().as_bytes().len() > MAX_PATH {
        return Err(NoSocketPath::TooLong);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process;

    use super::*;

    #[test]
    fn the_path_is_the_named_one() {
        assert_eq!(
            socket_in(&Path::new("/Users/a").join(FOLDER)).unwrap(),
            Path::new("/Users/a/Library/Application Support/kexat/run/agent.sock")
        );
    }

    /// The part after the home folder has 49 bytes, so a home folder may have 54.
    #[test]
    fn the_limit_counts_bytes_and_not_characters() {
        for (start, letter, times) in [("/U", "a", 52), ("/U", "\u{e9}", 26)] {
            let home = format!("{start}{}", letter.repeat(times));
            let path = socket_in(&Path::new(&home).join(FOLDER)).unwrap();
            assert_eq!(path.as_os_str().as_bytes().len(), 103);
            let longer = format!("{home}a");
            let longer = socket_in(&Path::new(&longer).join(FOLDER));
            assert_eq!(longer, Err(NoSocketPath::TooLong));
        }
    }

    /// Makes a home folder in `/tmp`, whose path is short also on a Mac. `Application Support` is a link
    /// in it to the folder `target`. Gives back the path that `ask` has for it, and removes the folder.
    fn linked<T>(test: &str, target: &str, ask: impl FnOnce(&Path) -> T) -> (PathBuf, T) {
        let tmp = Path::new("/tmp").canonicalize().unwrap();
        let home = tmp.join(format!("kexat-place-{}-{test}", process::id()));
        let target = home.join(target);
        fs::create_dir_all(&target).unwrap();
        fs::create_dir(home.join("Library")).unwrap();
        symlink(&target, home.join("Library/Application Support")).unwrap();
        let answer = ask(&home);
        fs::remove_dir_all(&home).unwrap();
        (target, answer)
    }

    #[test]
    fn a_link_to_a_short_path_is_followed() {
        let (target, path) = linked("short", "elsewhere", socket_path);
        assert_eq!(path.unwrap(), target.join("kexat/run/agent.sock"));
    }

    #[test]
    fn a_link_to_a_long_path_is_too_long() {
        let (_, path) = linked("long", &"a".repeat(100), socket_path);
        assert_eq!(path, Err(NoSocketPath::TooLong));
    }

    /// Read permission is not needed. Mode 0 stops nobody who runs the tests as root.
    #[test]
    fn what_is_around_has_to_be_a_folder_that_can_be_searched() {
        let (_, (root, closed, searched, file)) = linked("closed", "elsewhere", |home| {
            let around = home.join("Library/Application Support");
            let set = |mode| fs::set_permissions(&around, Permissions::from_mode(mode)).unwrap();
            set(0);
            let (root, closed) = (fs::read_dir(&around).is_ok(), socket_path(home));
            set(0o300);
            let searched = socket_path(home);
            set(0o700);
            fs::remove_file(&around).unwrap();
            fs::write(&around, "made up").unwrap();
            (root, closed, searched, socket_path(home))
        });
        assert!(searched.is_ok(), "{searched:?}");
        assert_eq!(file, Err(NoSocketPath::NoFolder));
        assert!(root || closed == Err(NoSocketPath::NoFolder), "{closed:?}");
    }

    #[test]
    fn a_missing_folder_around_is_told_apart() {
        let home = Path::new("/nonexistent");
        assert_eq!(socket_path(home), Err(NoSocketPath::NoFolder));
    }
}
