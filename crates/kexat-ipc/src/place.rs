//! Where the socket of the vault is, as names only: nothing here opens or makes a file.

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

/// The path of the socket is longer than macOS takes. The path itself is not kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PathTooLong;

/// The path of the socket of the user with this home folder.
///
/// # Errors
///
/// [`PathTooLong`] if the path has more than 103 bytes.
pub fn socket_path(home: &Path) -> Result<PathBuf, PathTooLong> {
    let mut path = home.join(FOLDER);
    path.push(RUN_FOLDER);
    path.push(SOCKET);
    if path.as_os_str().as_bytes().len() > MAX_PATH {
        return Err(PathTooLong);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_the_named_one() {
        assert_eq!(
            socket_path(Path::new("/Users/a")).unwrap(),
            Path::new("/Users/a/Library/Application Support/kexat/run/agent.sock")
        );
    }

    /// The part after the home folder has 49 bytes, so a home folder may have 54.
    #[test]
    fn the_limit_counts_bytes_and_not_characters() {
        for (start, letter, times) in [("/U", "a", 52), ("/U", "\u{e9}", 26)] {
            let home = format!("{start}{}", letter.repeat(times));
            let path = socket_path(Path::new(&home)).unwrap();
            assert_eq!(path.as_os_str().as_bytes().len(), 103);
            let longer = format!("{home}a");
            assert_eq!(socket_path(Path::new(&longer)), Err(PathTooLong));
        }
    }
}
