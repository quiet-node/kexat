//! The time of a version in words.

/// The last year that is shown. It also ends the search for the year of a senseless time.
const LAST_YEAR: u64 = 9_999;

/// The date and the time in UTC of a number of seconds since 1970.
pub(crate) fn utc(seconds: u64) -> String {
    let minutes = seconds / 60;
    let (hour, minute) = (minutes / 60 % 24, minutes % 60);
    let mut days = seconds / 86_400;
    for year in 1970..=LAST_YEAR {
        for (month, length) in (1_u8..).zip(months(year)) {
            match days.checked_sub(length) {
                Some(rest) => days = rest,
                None => {
                    let day = days.saturating_add(1);
                    return format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC");
                }
            }
        }
    }
    "at an unknown time".to_owned()
}

/// The number of days of each month of a year.
const fn months(year: u64) -> [u64; 12] {
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let february = if is_leap { 29 } else { 28 };
    [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_shown_in_utc() {
        // Taken from `date -u -d @SECONDS`.
        for (seconds, shown) in [
            (0, "1970-01-01 00:00 UTC"),
            (951_782_399, "2000-02-28 23:59 UTC"),
            (951_782_400, "2000-02-29 00:00 UTC"),
            (1_798_761_599, "2026-12-31 23:59 UTC"),
            (4_107_542_400, "2100-03-01 00:00 UTC"),
            (253_402_300_799, "9999-12-31 23:59 UTC"),
            (253_402_300_800, "at an unknown time"),
            (u64::MAX, "at an unknown time"),
        ] {
            assert_eq!(utc(seconds), shown, "{seconds}");
        }
    }
}
