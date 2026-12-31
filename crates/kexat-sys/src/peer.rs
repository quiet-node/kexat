use std::io;
use std::os::unix::net::UnixStream;

/// Returns the effective user id of the other side of a connected local socket.
///
/// The side that accepted gets the user id of the process that connected, at that moment. The side
/// that connected gets the one of the process that called `listen` on the socket last, at that
/// moment, which is not always the program that answers. Neither changes afterwards, also when
/// another process takes over an end of the connection. The id names the account only: every program of that account has the same one
/// (ADR 0044, ADR 0059 item 12).
///
/// # Errors
///
/// The error of the system when it gives no answer, and [`io::ErrorKind::Unsupported`] on every
/// system other than macOS. The caller refuses the peer then.
#[cfg(target_os = "macos")]
pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;

    let (mut uid, mut gid) = (u32::MAX, u32::MAX);
    #[expect(
        unsafe_code,
        reason = "the standard library has no stable call for the user id of a peer"
    )]
    // SAFETY: the descriptor is open while `stream` is borrowed, and both pointers lead to a `u32`
    // of this function, which the call may write.
    let result = unsafe { libc::getpeereid(stream.as_raw_fd(), &raw mut uid, &raw mut gid) };
    if result == 0 {
        Ok(uid)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Kexat runs on macOS only, so there is no answer here: the caller refuses the peer.
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
#[cfg(not(target_os = "macos"))]
pub fn peer_uid(_stream: &UnixStream) -> io::Result<u32> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Returns the effective user id of this process, to compare it with the id of a peer.
#[must_use]
pub fn own_uid() -> u32 {
    #[expect(
        unsafe_code,
        reason = "the standard library has no call for the own user id"
    )]
    // SAFETY: the call takes nothing, changes nothing and cannot fail.
    unsafe {
        libc::geteuid()
    }
}
