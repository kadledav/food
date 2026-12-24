//! Which days may be averaged, counted and compared. Everything that does so
//! asks here, so that no page says anything else about the same days.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::store::DayValues;

/// One kind of meal in a day usually means that the rest was not written.
const KINDS_OF_WHOLE_DAY: u32 = 2;

/// Today is not over: it would look like too little, whatever is written.
pub fn last_finished(today: Date) -> Date {
    today.saturating_sub(1.day())
}

/// Not today, nor a later day with something written ahead.
pub fn is_finished(day: &DayValues, today: Date) -> bool {
    day.date < today
}

/// Is it over and was it written down as a whole?
pub fn is_complete(day: &DayValues, today: Date) -> bool {
    is_finished(day, today) && day.known && day.missing == 0 && day.kinds >= KINDS_OF_WHOLE_DAY
}

pub fn complete(days: &[DayValues], today: Date) -> Vec<&DayValues> {
    days.iter().filter(|day| is_complete(day, today)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nutrition::Values;

    #[test]
    fn only_whole_days_that_are_over_are_complete() {
        let today = Date::constant(2026, 3, 5);
        let day = |day, missing, kinds| DayValues {
            date: Date::constant(2026, 3, day),
            values: Values::default(),
            missing,
            known: true,
            kinds,
        };
        let days = [
            day(1, 0, 2),
            day(2, 1, 3),
            day(3, 0, 1),
            day(4, 0, 4),
            day(5, 0, 4),
            day(6, 0, 4),
        ];
        let whole = |today| {
            let whole = complete(&days, today).into_iter();
            whole.map(|day| day.date.day()).collect::<Vec<_>>()
        };
        assert_eq!(whole(today), [1, 4]);
        assert_eq!(whole(Date::constant(2026, 4, 1)), [1, 4, 5, 6]);
        assert_eq!(last_finished(today), days[3].date);
        assert!(is_finished(&days[3], today) && !is_finished(&days[4], today));
    }
}
