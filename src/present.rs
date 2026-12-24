//! Has it happened already? The only place that judges what the phone says
//! about time by the clock of the server, which may be another one: behind, or
//! in another time zone. It is there for slips, so in doubt the phone is right.

use jiff::civil::{Date, DateTime};
use jiff::{ToSpan, Zoned};

/// By so many days the clock of the server may be behind and nobody notices.
/// The pages themselves let nobody write into the future of the phone.
const BEHIND_DAYS: i32 = 7;

/// Is the day further ahead than two clocks may differ?
pub fn is_far_ahead(day: Date, today: Date) -> bool {
    day > today.saturating_add(BEHIND_DAYS.days())
}

/// How many minutes have really passed since a time in the time zone of the
/// server, also over the night when the clock is moved. Of an hour that was
/// twice it is the first one: nobody has said which. `None` when it is yet to
/// come here: then this clock cannot tell.
pub fn minutes_since(at: DateTime, now: &Zoned) -> Option<i64> {
    let since = at.to_zoned(now.time_zone().clone()).ok()?;
    let passed = now.timestamp().duration_since(since.timestamp());
    (!passed.is_negative()).then(|| passed.as_mins())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(text: &str) -> Zoned {
        format!("{text}[Europe/Prague]").parse().expect("a time")
    }

    fn at(text: &str) -> DateTime {
        text.parse().expect("a time")
    }

    #[test]
    fn a_clock_a_week_behind_is_believed_less_than_the_phone() {
        let today = Date::constant(2027, 10, 31);
        for (day, is_far) in [
            (Date::constant(2027, 10, 31), false),
            (Date::constant(2027, 11, 7), false),
            (Date::constant(2027, 11, 8), true),
            (Date::MAX, true),
        ] {
            assert_eq!(is_far_ahead(day, today), is_far, "{day}");
        }
        assert!(!is_far_ahead(Date::MAX, Date::MAX));
    }

    #[test]
    fn the_hour_that_is_twice_really_passes() {
        let meal = at("2027-10-31T02:30:00");
        // The clock shows the same time again, and then even less.
        let passed = |text| minutes_since(meal, &now(text));
        assert_eq!(passed("2027-10-31T02:30:00+01:00"), Some(60));
        assert_eq!(passed("2027-10-31T02:10:00+01:00"), Some(40));
        assert_eq!(passed("2027-10-31T03:30:00+01:00"), Some(120));
        let before = minutes_since(at("2027-10-31T01:30:00"), &now("2027-10-31T02:30:00+01:00"));
        assert_eq!(before, Some(120));
    }

    #[test]
    fn the_hour_that_is_left_out_does_not_pass() {
        let night = now("2027-03-28T03:30:00+02:00");
        assert_eq!(minutes_since(at("2027-03-28T01:30:00"), &night), Some(60));
        assert_eq!(minutes_since(at("2027-03-28T03:31:00"), &night), None);
    }
}
