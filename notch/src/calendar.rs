//! Days, months and what the user wrote down for them. A day is its number since 1970-01-01 and a
//! month its number since the year 0, both in local time.

use serde::{Deserialize, Serialize};

pub const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Minutes of a day.
pub const DAY: i64 = 24 * 60;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Reminder {
    pub id: u32,
    pub day: i64,
    /// Minutes after midnight. Without one it is a note that never rings.
    pub minute: Option<i64>,
    pub text: String,
    /// When it rang, or 0.
    pub rang: f64,
}

impl Reminder {
    /// Milliseconds since 1970, for a zone so many minutes ahead.
    pub fn at(&self, zone: f64) -> Option<f64> {
        let minute = (self.day * DAY + self.minute?) as f64;
        Some((minute - zone) * super::MINUTE)
    }
}

/// Year, month from 0 to 11, and day of the month.
pub fn date(day: i64) -> (i64, usize, i64) {
    // Counting years from March, so leap days come last.
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let month = (5 * doy + 2) / 153;
    let year = yoe + z.div_euclid(146_097) * 400 + month / 10;
    let date = doy - (153 * month + 2) / 5 + 1;
    (year, ((month + 2) % 12) as usize, date)
}

pub fn month_of(day: i64) -> i64 {
    let (year, month, _) = date(day);
    year * 12 + month as i64
}

pub fn first_of(month: i64) -> i64 {
    // The same count from March.
    let (year, month) = ((month - 2).div_euclid(12), (month - 2).rem_euclid(12));
    let leaps = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leaps + (153 * month + 2) / 5 - 719_468
}

/// 0 is Sunday.
pub fn weekday(day: i64) -> usize {
    (day + 4).rem_euclid(7) as usize
}

/// Takes the time out of "3pm dentist", "dentist at 3:30 pm" or "15:30 dentist".
pub fn read(text: &str, half_day: bool) -> (Option<i64>, String) {
    let words: Vec<_> = text.split_whitespace().collect();
    for (i, _) in words.iter().enumerate() {
        let half = |w: &&str| w.eq_ignore_ascii_case("am") || w.eq_ignore_ascii_case("pm");
        let end = i + if words.get(i + 1).is_some_and(half) {
            2
        } else {
            1
        };
        if let Some(minute) = time(&words[i..end].concat(), half_day) {
            let at = i > 0 && words[i - 1].eq_ignore_ascii_case("at");
            let start = if at { i - 1 } else { i };
            return (
                Some(minute),
                [&words[..start], &words[end..]].concat().join(" "),
            );
        }
    }
    (None, words.join(" "))
}

fn time(word: &str, half_day: bool) -> Option<i64> {
    let word = word.trim_end_matches([',', '.', ';']).to_ascii_lowercase();
    let (clock, half) = if let Some(clock) = word.strip_suffix("am") {
        (clock, Some(0))
    } else if let Some(clock) = word.strip_suffix("pm") {
        (clock, Some(12))
    } else {
        (word.as_str(), None)
    };
    // A number alone can be anything.
    let (hour, minute) = match clock.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour, minute.parse::<u8>().ok()?),
        None if half.is_some() => (clock, 0),
        _ => return None,
    };
    let hour = match (hour.parse::<u8>().ok()?, half) {
        (hour @ 1..=12, Some(half)) => hour % 12 + half,
        (_, Some(_)) => return None,
        // Who reads AM and PM and writes only "3:30" hardly means the night.
        (hour @ 1..=6, None) if half_day => hour + 12,
        (hour, None) => hour,
    };
    (hour < 24 && minute < 60).then_some(i64::from(hour) * 60 + i64::from(minute))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_months_fit_together() {
        for (day, expected) in [
            (-1, (1969, 11, 31)),
            (0, (1970, 0, 1)),
            (11_016, (2000, 1, 29)),
            (20_818, (2026, 11, 31)),
        ] {
            assert_eq!(date(day), expected);
        }
        assert_eq!(DAYS[weekday(20_818)], "Thursday");
        // Every day of 400 years belongs to the month that starts before it.
        for day in -73_000..73_000 {
            assert_eq!(first_of(month_of(day)) + date(day).2 - 1, day);
        }
    }

    #[test]
    fn a_time_is_found_where_people_write_it() {
        for (text, minute, rest) in [
            ("3pm dentist", Some(900), "dentist"),
            ("Dentist at 3:30 PM", Some(930), "Dentist"),
            ("15:30 call", Some(930), "call"),
            ("3:30 call", Some(930), "call"),
            ("bus 9:15, platform 4", Some(555), "bus platform 4"),
            ("12am", Some(0), ""),
            ("12 pm lunch", Some(720), "lunch"),
            (
                "I am at platform 4 with the team",
                None,
                "I am at platform 4 with the team",
            ),
            ("13pm 25:00 7:5", None, "13pm 25:00 7:5"),
        ] {
            assert_eq!(read(text, true), (minute, rest.into()), "{text}");
        }
        assert_eq!(read("3:30 call", false).0, Some(210));
    }
}
