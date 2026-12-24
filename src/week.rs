//! The balance of the last days: a richer day is seen among the others.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::{Values, tenths};
use crate::store::{DayValues, Store};

const DAYS: i32 = 7;
/// One kind of meal in a day usually means that the rest was not written.
const KINDS_OF_WHOLE_DAY: u32 = 2;
/// Less than this part of the target is far too little.
const LOW_SHARE: f64 = 2.0 / 3.0;
/// Under this it is far too little whatever the target is: diets with less
/// energy are only for people whom a doctor watches.
const LOW_KCAL: f64 = 800.0;
/// Fewer low days in a row may be a busy weekend.
const LOW_DAYS: usize = 3;

#[derive(Debug, Serialize)]
pub struct Week {
    from: Date,
    to: Date,
    /// How many days count.
    days: usize,
    energy: Option<Balance>,
    fat: Option<Balance>,
    /// How many of the last days in a row had far too little energy.
    low_days: usize,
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
    let to = date.min(today.saturating_sub(1.day()));
    let from = to.saturating_sub((DAYS - 1).days());
    let (_, profile) = store.profile(user)?;
    let target = profile.target(store.weight_on(user, to)?, to);
    let days = store.days(user, from, to)?;
    let complete: Vec<_> = days.iter().filter(|day| is_complete(day)).collect();
    let count = complete.len();
    let of_all = |a_day: f64| a_day * count as f64;
    let sum: Values = complete.iter().map(|day| day.values).sum();
    let kcal = target.map(|target| target.kcal);
    let fat = match profile.limits() {
        Some(limits) => Some((sum.fat_high, limits.day)),
        None => target.map(|target| (sum.fat, target.fat)),
    };
    Ok(Week {
        from,
        to,
        days: count,
        energy: kcal
            .filter(|_| count > 0)
            .map(|kcal| Balance::new(sum.kcal, of_all(kcal))),
        fat: fat
            .filter(|_| count > 0)
            .map(|(eaten, a_day)| Balance::new(eaten, of_all(a_day))),
        low_days: low_days(&complete, to, kcal),
    })
}

fn is_complete(day: &DayValues) -> bool {
    day.known && day.missing == 0 && day.kinds >= KINDS_OF_WHOLE_DAY
}

/// `days` are the complete ones, in their order.
fn low_days(days: &[&DayValues], to: Date, target: Option<f64>) -> usize {
    let little = target.map_or(LOW_KCAL, |kcal| (kcal * LOW_SHARE).max(LOW_KCAL));
    let expected = std::iter::successors(Some(to), |day| day.yesterday().ok());
    let count = days
        .iter()
        .rev()
        .zip(expected)
        .take_while(|(day, expected)| day.date == *expected && day.values.kcal < little)
        .count();
    if count >= LOW_DAYS { count } else { 0 }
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
            kinds: 3,
        }
    }

    fn low(days: &[DayValues], target: Option<f64>) -> usize {
        let days: Vec<_> = days.iter().collect();
        low_days(&days, Date::constant(2026, 3, 7), target)
    }

    #[test]
    fn only_a_row_of_low_days_up_to_the_last_one_is_told() {
        let row = [
            day(4, 1900.0),
            day(5, 1000.0),
            day(6, 900.0),
            day(7, 1199.0),
        ];
        assert_eq!(low(&row, Some(1800.0)), 3);
        assert_eq!(low(&row, Some(1500.0)), 0, "1199 is not under 1000");
        assert_eq!(low(&row[..3], Some(1800.0)), 0, "the last day is missing");
        assert_eq!(low(&row[2..], Some(1800.0)), 0, "only two");
        let gap = [day(3, 900.0), day(4, 900.0), day(6, 900.0), day(7, 900.0)];
        assert_eq!(low(&gap, Some(1800.0)), 0);
    }

    #[test]
    fn under_800_kcal_is_low_with_any_target() {
        let row = [day(5, 790.0), day(6, 700.0), day(7, 799.0)];
        assert_eq!(low(&row, None), 3);
        assert_eq!(low(&row, Some(900.0)), 3);
        assert_eq!(low(&[day(5, 801.0), day(6, 700.0), day(7, 700.0)], None), 0);
    }
}
