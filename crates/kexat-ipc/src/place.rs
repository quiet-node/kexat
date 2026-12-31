use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The folder of the trial in the home folder. Nothing is written outside it.
pub const FOLDER: &str = "kexat-demo";

/// The folder in [`FOLDER`] that holds the vault. `kexatd` moves it into place as the last step of a
/// setup, so there is a vault, whole or damaged, exactly when there is something with this name.
pub const VAULT_FOLDER: &str = "data";

/// The folder in [`FOLDER`] that holds the socket of `kexatd`.
pub const RUN_FOLDER: &str = "run";

/// The socket in [`RUN_FOLDER`].
pub const SOCKET: &str = "agent.sock";

/// Checks that the path is a folder, no link, that only its owner can enter, and returns the user id
/// of the owner.
///
/// # Errors
///
/// The error of the system, such as [`io::ErrorKind::NotFound`], and
/// [`io::ErrorKind::PermissionDenied`] for a folder that is open to others or is no folder.
pub fn private_folder(path: &Path) -> io::Result<u32> {
    let found = fs::symlink_metadata(path)?;
    if found.is_dir() && found.mode() & 0o077 == 0 {
        Ok(found.uid())
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}
