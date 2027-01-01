//! The limit for core dumps, which are copies of the memory of a process on the disk.

use std::io;

/// Sets the soft and the hard limit for the size of a core dump of this process to 0.
///
/// Every program of Kexat that can hold a secret calls this before it holds one, and ends after an
/// error (ADR 0045, amendment of 2026-12-30, row "No core dump"). With the hard limit at 0 the process
/// cannot raise the soft one again. A crash report and a debugger are not affected.
///
/// # Errors
///
/// The error of the system when it refuses the call. The limits are then as they were.
pub fn forbid_core_dumps() -> io::Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    #[expect(
        unsafe_code,
        reason = "the limit can only be set through the system call"
    )]
    // SAFETY: `none` is a valid `rlimit` that lives until the call returns. The call only reads it.
    let result = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const none) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
