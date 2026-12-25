//! Limits and the end of the calling process.

use std::io;

/// Sets the core-dump size limit of this process to zero, soft and hard (AGENTS.md section 7.2).
///
/// # Errors
///
/// Returns the system error when the limit cannot be set. The caller must then hold no secret.
pub fn disable_core_dumps() -> io::Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `none` is a valid `rlimit` that lives for the whole call.
    match unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Ends the process at once with status 0, without exit handlers and without dropping any value.
///
/// Wipe every secret buffer before the call. The status is always 0, so that launchd never sees a
/// failing service.
pub fn exit_now() -> ! {
    // SAFETY: `_exit` has no precondition and does not return.
    unsafe { libc::_exit(0) }
}
