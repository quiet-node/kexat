//! The limit for core dumps. This is a program of its own, because the limit holds for the whole
//! process and cannot be raised again.
#![cfg(test)]

/// The soft and the hard limit of this process.
fn limits() -> (u64, u64) {
    let mut limit = libc::rlimit {
        rlim_cur: u64::MAX,
        rlim_max: u64::MAX,
    };
    #[expect(
        unsafe_code,
        reason = "the limit can only be read through the system call"
    )]
    // SAFETY: `limit` is a valid `rlimit` of this function, which the call may write.
    let result = unsafe { libc::getrlimit(libc::RLIMIT_CORE, &raw mut limit) };
    assert_eq!(result, 0);
    (limit.rlim_cur, limit.rlim_max)
}

#[test]
fn both_limits_are_zero_after_the_call() {
    assert_ne!(limits().1, 0, "with no limit to lower this shows nothing");
    kexat_sys::forbid_core_dumps().unwrap();
    assert_eq!(limits(), (0, 0));
}
