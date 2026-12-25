//! The connection that launchd gives to a socket-activated program.

use std::io;
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;

/// Takes the accepted connection that launchd leaves on the standard descriptors of a job with
/// `inetdCompatibility` and `Wait` false (SA 3.2).
///
/// The three descriptors then lead to a closed connection, so that a stray message of this process
/// never reaches the peer and no later descriptor gets the number of standard error. This opens no
/// file, which item (1) of SA/S-12 counts. Call it once, before anything else uses them.
///
/// # Errors
///
/// Returns the system error. The caller must then end.
pub fn take_launch_socket() -> io::Result<UnixStream> {
    let socket = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    let (dead, _) = UnixStream::pair()?;
    for standard in 0..=2 {
        // SAFETY: both numbers are plain integers. `dead` is open, and only the standard streams
        // of `std`, which stay valid, refer to the descriptor that is replaced.
        if unsafe { libc::dup2(dead.as_raw_fd(), standard) } < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(socket)
}
