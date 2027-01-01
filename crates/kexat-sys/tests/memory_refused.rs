//! What happens when the system gives no memory. This is a program of its own, because the limit
//! holds for the whole process, and Linux is the system that keeps to it.
#![cfg(target_os = "linux")]

use kexat_sys::{SecretBuf, SecretBufError};

/// The usual limit is back before the check, because a failed check needs memory for its message.
#[test]
#[expect(
    unsafe_code,
    reason = "the limit can only be set through the system call"
)]
fn no_memory_means_no_buffer() {
    let mut usual = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `usual` is a valid `rlimit` that the call may write to.
    let result = unsafe { libc::getrlimit(libc::RLIMIT_AS, &raw mut usual) };
    assert_eq!(result, 0);
    let set = |rlim_cur| {
        let limit = libc::rlimit { rlim_cur, ..usual };
        // SAFETY: `limit` is a valid `rlimit`, and the call only reads it.
        unsafe { libc::setrlimit(libc::RLIMIT_AS, &raw const limit) }
    };
    assert_eq!(set(0), 0);
    let error = SecretBuf::new(1 << 20).err();
    assert_eq!(set(usual.rlim_cur), 0);
    assert_eq!(error, Some(SecretBufError::Memory));
}
