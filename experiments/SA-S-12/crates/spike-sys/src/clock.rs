//! The one clock of the experiment (AGENTS.md section 7.1).

/// Milliseconds since an unspecified start, on a clock that also counts while the machine sleeps.
///
/// Two processes on one machine read the same clock, so their times can be compared. If the clock
/// cannot be read, the result is `u64::MAX`: every deadline then counts as passed.
pub fn now_ms() -> u64 {
    read()
        .and_then(|ms| u64::try_from(ms).ok())
        .unwrap_or(u64::MAX)
}

#[cfg(target_os = "macos")]
fn read() -> Option<u128> {
    unsafe extern "C" {
        fn mach_continuous_time() -> u64;
        fn mach_timebase_info(info: *mut Timebase) -> libc::c_int;
    }
    #[repr(C)]
    struct Timebase {
        numer: u32,
        denom: u32,
    }
    let mut base = Timebase { numer: 0, denom: 0 };
    // SAFETY: `base` is a valid, writable value with the layout of `mach_timebase_info_data_t`.
    if unsafe { mach_timebase_info(&mut base) } != 0 {
        return None;
    }
    // SAFETY: the call takes no argument and has no precondition.
    let ticks = unsafe { mach_continuous_time() };
    u128::from(ticks)
        .checked_mul(u128::from(base.numer))?
        .checked_div(u128::from(base.denom))?
        .checked_div(1_000_000)
}

#[cfg(target_os = "linux")]
fn read() -> Option<u128> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid, writable `timespec`.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) } != 0 {
        return None;
    }
    let seconds = u128::try_from(time.tv_sec).ok()?;
    let nanoseconds = u128::try_from(time.tv_nsec).ok()?;
    seconds
        .checked_mul(1_000)?
        .checked_add(nanoseconds.checked_div(1_000_000)?)
}
