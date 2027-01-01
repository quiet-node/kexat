//! The clock for time limits.

use std::io;
use std::time::Duration;

/// Returns the time since a fixed moment in the past. Only the difference of two readings means
/// anything: it is the time that has passed, and no date.
///
/// Nobody can set this clock, and it is the one that goes on while the computer sleeps, so neither
/// a sleep nor another date is meant to stretch a time limit. On macOS it reads
/// `mach_continuous_time` (AGENTS.md section 7.1) according to Apple's published source. How it
/// goes on during sleep is not tested on a Mac yet (ADR 0045, amendment of 2026-12-31 on the clock,
/// which also says why [`std::time::Instant`] does not serve).
///
/// # Errors
///
/// The error of the system when it gives no time, and [`io::ErrorKind::InvalidData`] when the
/// answer is no valid time. The caller then ends its wait, as if the time were over.
pub fn monotonic_now() -> io::Result<Duration> {
    #[cfg(target_os = "linux")]
    use libc::CLOCK_BOOTTIME as CLOCK;
    #[cfg(target_os = "macos")]
    use libc::CLOCK_MONOTONIC_RAW as CLOCK;

    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    #[expect(
        unsafe_code,
        reason = "the standard library has no clock that goes on during sleep on macOS"
    )]
    // SAFETY: `time` is a valid `timespec` of this function, which the call may write.
    let result = unsafe { libc::clock_gettime(CLOCK, &raw mut time) };
    if result == 0 {
        duration(time.tv_sec, time.tv_nsec).ok_or_else(|| io::ErrorKind::InvalidData.into())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Refuses a negative part, and nanoseconds that make up a second or more.
fn duration(seconds: i64, nanoseconds: i64) -> Option<Duration> {
    let nanoseconds = u32::try_from(nanoseconds)
        .ok()
        .filter(|n| *n < 1_000_000_000)?;
    Some(Duration::new(u64::try_from(seconds).ok()?, nanoseconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_valid_time_is_converted() {
        assert_eq!(duration(0, 0), Some(Duration::ZERO));
        assert_eq!(
            duration(7, 999_999_999),
            Some(Duration::new(7, 999_999_999))
        );
        assert_eq!(
            duration(i64::MAX, 0),
            Some(Duration::from_secs(i64::MAX.unsigned_abs()))
        );
        for (seconds, nanoseconds) in [
            (-1, 0),
            (0, -1),
            (0, 1_000_000_000),
            (0, i64::MAX),
            (i64::MIN, i64::MIN),
        ] {
            assert_eq!(
                duration(seconds, nanoseconds),
                None,
                "{seconds} {nanoseconds}"
            );
        }
    }

    #[test]
    fn the_clock_counts_the_time_that_passes() {
        let (pause, tolerance) = (Duration::from_millis(50), Duration::from_millis(5));
        let around = std::time::Instant::now();
        let before = monotonic_now().unwrap();
        std::thread::sleep(pause);
        let passed = monotonic_now().unwrap().checked_sub(before).unwrap();
        assert!(passed.saturating_add(tolerance) >= pause, "{passed:?}");
        assert!(
            passed <= around.elapsed().saturating_add(tolerance),
            "{passed:?}"
        );
    }
}
