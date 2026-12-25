//! What a hostile courier tries on another process (SA/S-12 items (1) and (11)).

use std::io;
use std::num::NonZeroU32;

/// Sends the end signal to the process `pid`.
///
/// # Errors
///
/// Returns the system error of a refused signal.
pub fn send_signal(pid: NonZeroU32) -> io::Result<()> {
    let pid = libc::pid_t::try_from(pid.get()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the call takes plain integers. `pid` is above zero, so it names no process group.
    match unsafe { libc::kill(pid, libc::SIGTERM) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Attaches to the process `pid` as a debugger does.
///
/// # Errors
///
/// Returns the system error of a refused attach.
#[cfg(target_os = "macos")]
pub fn attach(pid: NonZeroU32) -> io::Result<()> {
    let pid = libc::pid_t::try_from(pid.get()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: this request reads neither the address nor the data argument.
    match unsafe { libc::ptrace(libc::PT_ATTACHEXC, pid, std::ptr::null_mut(), 0) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Asks for the task port of the process `pid`, which gives its whole memory.
///
/// # Errors
///
/// Returns the number of the kernel, which is a Mach one and no `errno`.
#[cfg(target_os = "macos")]
pub fn task_port(pid: NonZeroU32) -> io::Result<()> {
    let pid = libc::pid_t::try_from(pid.get()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut port = 0;
    // The other crate that this notice names is not on the allowlist (ADR 0044).
    #[expect(deprecated)]
    // SAFETY: the first call only reads the port of this process, and `port` is valid and writable.
    let status = unsafe { libc::task_for_pid(libc::mach_task_self(), pid, &mut port) };
    match status {
        libc::KERN_SUCCESS => Ok(()),
        status => Err(io::Error::from_raw_os_error(status)),
    }
}
