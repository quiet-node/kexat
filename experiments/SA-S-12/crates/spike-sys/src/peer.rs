//! What the kernel says about the other end of a Unix socket (macOS only).

use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

/// The kernel's own record of a process (`audit_token_t` in `mach/message.h`), read only through
/// the calls of `libbsm`.
#[repr(C)]
#[derive(Clone, Copy)]
struct AuditToken {
    val: [libc::c_uint; 8],
}

unsafe extern "C" {
    fn getpeereid(
        socket: libc::c_int,
        euid: *mut libc::uid_t,
        egid: *mut libc::gid_t,
    ) -> libc::c_int;
}

#[link(name = "bsm")]
unsafe extern "C" {
    fn audit_token_to_euid(token: AuditToken) -> libc::uid_t;
    fn audit_token_to_pid(token: AuditToken) -> libc::pid_t;
}

/// The process that the audit token of a connection names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PeerToken {
    /// Effective user id.
    pub euid: libc::uid_t,
    /// Process id. For the record only: a process id is reused, so no check may rest on it.
    pub pid: libc::pid_t,
}

/// The effective user id that `getpeereid` returns for the other end.
///
/// For a client this is the user of the process that called `listen`, which is launchd for a socket
/// that launchd made. SA/S-12 item (10) records what it is.
///
/// # Errors
///
/// Returns the system error of the call.
pub fn peer_uid(stream: &UnixStream) -> io::Result<libc::uid_t> {
    let mut euid = libc::uid_t::MAX;
    let mut egid = libc::gid_t::MAX;
    // SAFETY: the descriptor is open for the whole call, and both pointers are valid and writable.
    match unsafe { getpeereid(stream.as_raw_fd(), &mut euid, &mut egid) } {
        0 => Ok(euid),
        _ => Err(io::Error::last_os_error()),
    }
}

/// The audit token of the other end, read with the socket option `LOCAL_PEERTOKEN`.
///
/// Which process it names while the other end has not used the socket yet is not known. SA/S-12
/// item (10) records it.
///
/// # Errors
///
/// Returns the system error of the call, or `InvalidData` when the kernel returns another size.
pub fn peer_token(stream: &UnixStream) -> io::Result<PeerToken> {
    let mut token = AuditToken { val: [0; 8] };
    let size = libc::socklen_t::try_from(size_of::<AuditToken>())
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let mut returned = size;
    // SAFETY: the descriptor is open for the whole call, `token` is writable for `returned` bytes,
    // and every bit pattern is a valid `AuditToken`.
    let status = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERTOKEN,
            (&raw mut token).cast(),
            &mut returned,
        )
    };
    if status != 0 {
        return Err(io::Error::last_os_error());
    }
    if returned != size {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: both calls take the token by value and only read its fields.
    let (euid, pid) = unsafe { (audit_token_to_euid(token), audit_token_to_pid(token)) };
    Ok(PeerToken { euid, pid })
}
