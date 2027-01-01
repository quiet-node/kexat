//! What happens when the system refuses to lock memory. This is a program of its own, because the
//! limit holds for the whole process. It holds for every user but root.
#![cfg(test)]

use kexat_sys::{SecretBuf, SecretBufError};

/// The error is `Lock`, and on Linux the address space shows that no mapping stays. macOS has no
/// such file, so there the test checks the error only.
#[test]
#[expect(
    unsafe_code,
    reason = "the limit can only be set through the system call"
)]
fn no_lock_means_no_buffer_and_no_memory_kept() {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `none` is a valid `rlimit`, and the call only reads it.
    let result = unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &raw const none) };
    assert_eq!(result, 0);

    let length = 1 << 20;
    // The first call may load what later calls use again.
    assert_eq!(SecretBuf::new(length).err(), Some(SecretBufError::Lock));
    let before = mapped_pages();
    for _ in 0..100 {
        assert_eq!(SecretBuf::new(length).err(), Some(SecretBufError::Lock));
    }
    // 100 buffers that stay would be 25,600 pages of 4 KiB, or 1,600 of 64 KiB.
    assert!(mapped_pages().saturating_sub(before) < 1_000);
}

/// The size of the address space in pages, or 0 where the system has no file that says it.
fn mapped_pages() -> u64 {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    text.split(' ')
        .next()
        .and_then(|pages| pages.parse().ok())
        .unwrap_or(0)
}
