//! The balance of the last days: a richer day is seen among the others.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{ENOUGH, complete, last_finished};
use crate::error::AppError;
use crate::nutrition::{Values, tenths};
use crate::store::{DayValues, Store};

const DAYS: i32 = 7;
/// Fewer days with far too little energy may be a busy weekend.
const LOW_DAYS: usize = 3;

#[derive(Debug, Serialize)]
pub struct Week {
    from: Date,
    to: Date,
    /// How many days count.
    days: usize,
    /// Both only when enough of them do: one or two say nothing about a week.
    energy: Option<Balance>,
    fat: Option<Balance>,
    /// How many of the last days in a row had far too little energy, whether
    /// they are complete or not.
    low_days: usize,
    /// Less energy than this is far too little for a day.
    low_under: f64,
}

#[derive(Debug, PartialEq, Serialize)]
struct Balance {
    eaten: f64,
    /// Of as many days as count.
    target: f64,
    /// Above the target; negative below it.
    difference: f64,
}

impl Balance {
    fn new(eaten: f64, target: f64) -> Self {
        let (eaten, target) = (tenths(eaten), tenths(target));
        Self {
            eaten,
            target,
            difference: tenths(eaten - target),
        }
    }
}

/// The 7 days up to `date`. Today is not over, so it is never one of them.
pub fn week(store: &Store, user: i64, date: Date, today: Date) -> Result<Week, AppError> {
    let to = date.min(last_finished(today));
    let from = first_day(to);
    let allowance = Allowance::new(store, user, to)?;
    let days = store.days(user, from, to)?;
    let complete = complete(&days, today);
    let count = complete.len();
    let of_all = |a_day: f64| a_day * count as f64;
    let sum: Values = complete.iter().map(|day| day.values).sum();
    let low_under = allowance.low_energy();
    Ok(Week {
        from,
        to,
        days: count,
        energy: allowance
            .target
            .filter(|_| count >= ENOUGH)
            .map(|target| Balance::new(sum.kcal, of_all(target.kcal))),
        fat: allowance
            .fat_goal()
            .filter(|_| count >= ENOUGH)
            .map(|a_day| Balance::new(allowance.fat_of(&sum), of_all(a_day))),
        low_days: low_days(&days, low_under),
        low_under,
    })
}

/// Does the notice about too little food hold in the last days?
pub fn is_low_now(store: &Store, user: i64, today: Date) -> Result<bool, AppError> {
    Ok(week(store, user, today, today)?.low_days > 0)
}

fn first_day(to: Date) -> Date {
    to.saturating_sub((DAYS - 1).days())
}

/// Are so many days with far too little energy in a week more than chance?
pub fn are_many(low_days: usize) -> bool {
    low_days >= LOW_DAYS
}

/// Did the notice about too little food, `low_days`, hold on any of `days`
/// from `since` on? `days` are in their order.
pub fn was_low(days: &[DayValues], since: Date, little: f64) -> bool {
    days.iter().enumerate().any(|(last, day)| {
        let first = days.partition_point(|other| other.date < first_day(day.date));
        day.date >= since && low_days(&days[first..=last], little) > 0
    })
}

/// Goes back from the last day. A day with nothing written is not among
/// `days` and says nothing.
fn low_days(days: &[DayValues], little: f64) -> usize {
    let mut low = 0;
    for day in days.iter().rev() {
        if day.values.kcal >= little {
            break;
        }
        // With something unknown it may have been enough.
        if day.missing == 0 {
            low += 1;
        }
    }
    if are_many(low) { low } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: i8, kcal: f64) -> DayValues {
        DayValues {
            date: Date::constant(2026, 3, day),
            values: Values {
                kcal,
                ..Values::default()
            },
            missing: 0,
            known: true,
            main_meals: 3,
        }
    }

    #[test]
    fn a_row_of_low_days_up_to_the_last_one_is_told() {
        let row = [
            day(4, 1900.0),
            day(5, 1000.0),
            day(6, 900.0),
            day(7, 1199.0),
        ];
        assert_eq!(low_days(&row, 1200.0), 3);
        assert_eq!(low_days(&row, 1199.0), 0, "the last day is enough");
        assert_eq!(low_days(&row[2..], 1200.0), 0, "only two");
        let enough = [day(3, 900.0), day(4, 900.0), day(5, 1300.0), day(6, 900.0)];
        assert_eq!(low_days(&enough, 1200.0), 0);
    }

    #[test]
    fn a_row_of_low_days_is_remembered() {
        let low = [2, 3, 4].map(|n| day(n, 900.0));
        let days: Vec<_> = low
            .into_iter()
            .chain((5..20).map(|n| day(n, 1900.0)))
            .collect();
        let since = |n| was_low(&days, Date::constant(2026, 3, n), 1200.0);
        assert!(since(1) && since(4) && !since(5));
        // Two and one, with more than a week between them, are no row.
        let apart = [1, 2, 12].map(|n| day(n, 900.0));
        assert!(!was_low(&apart, apart[0].date, 1200.0));
        assert!(!was_low(&[], days[0].date, 1200.0));
    }

    #[test]
    fn neither_empty_nor_unknown_nor_short_days_hide_a_row() {
        let unknown = |date, kcal| DayValues {
            missing: 1,
            ..day(date, kcal)
        };
        // Nothing on the 5th, one meal on the 4th.
        let one_meal = DayValues {
            main_meals: 1,
            ..day(4, 400.0)
        };
        let row = [day(2, 900.0), one_meal, unknown(6, 300.0), day(7, 900.0)];
        assert_eq!(low_days(&row, 1200.0), 3);
        // What is known of it is enough already.
        let row = [
            day(4, 900.0),
            day(5, 900.0),
            unknown(6, 1300.0),
            day(7, 900.0),
        ];
        assert_eq!(low_days(&row, 1200.0), 0);
    }
}
