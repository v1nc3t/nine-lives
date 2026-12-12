//! Date and time arithmetic. Times are seconds since 1970; the clock keeps UTC and the time zone is added when showing it.

const DAY: i64 = 86_400;

/// Minutes since local midnight.
pub fn minutes_of_day(utc: i64, timezone_minutes: i32) -> i32 {
    ((utc + timezone_minutes as i64 * 60).rem_euclid(DAY) / 60) as i32
}

/// The local time as "HH:MM".
pub fn text(utc: i64, timezone_minutes: i32) -> String {
    let minutes = minutes_of_day(utc, timezone_minutes);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The moment on the same local day with another time of day (the UTC day may be another one).
pub fn with_time_of_day(utc: i64, timezone_minutes: i32, hours: u8, minutes: u8) -> i64 {
    let offset = timezone_minutes as i64 * 60;
    let local = utc + offset;
    local - local.rem_euclid(DAY) + hours as i64 * 3600 + minutes as i64 * 60 - offset
}

/// Reads the value of Bluetooth's Current Time characteristic: the phone's local date and time, as seconds since 1970 as if it were UTC.
/// None if the phone does not know it.
pub fn from_phone(value: &[u8]) -> Option<i64> {
    let &[year_low, year_high, month, day, hours, minutes, seconds, ..] = value else { return None };
    let year = u16::from_le_bytes([year_low, year_high]);
    if year < 2020 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let time = hours as i64 * 3600 + minutes as i64 * 60 + seconds as i64;
    Some(days_since_1970(year.into(), month.into(), day.into()) * DAY + time)
}

/// Howard Hinnant's "days from civil": counts years from March, so the leap day comes last.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_local_time() {
        assert_eq!(text(0, 0), "00:00");
        assert_eq!(text(0, -30), "23:30");
        assert_eq!(text(1_700_000_000, 330), "03:43"); // 22:13:20 UTC
    }

    #[test]
    fn setting_the_time_keeps_the_local_day() {
        let utc = 1_700_000_000; // 2023-11-14 22:13:20 UTC, already the 15th at UTC+5:30
        let set = with_time_of_day(utc, 330, 23, 59);
        assert_eq!(text(set, 330), "23:59");
        assert_eq!((set + 330 * 60) / DAY, (utc + 330 * 60) / DAY);
    }

    #[test]
    fn reads_the_phones_time() {
        let at = |year: u16, rest: [u8; 5]| from_phone(&[&year.to_le_bytes()[..], &rest, &[0, 0, 0]].concat());
        assert_eq!(at(2024, [2, 29, 12, 0, 1]), Some(1_709_208_001));
        assert_eq!(at(2026, [12, 31, 23, 59, 59]), Some(1_798_761_599));
        assert_eq!(at(0, [1, 1, 0, 0, 0]), None);
        assert_eq!(at(2026, [0, 1, 0, 0, 0]), None);
        assert_eq!(from_phone(&[1, 2]), None);
    }
}
