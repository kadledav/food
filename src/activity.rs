//! How much somebody writes down and what the model costs because of them, by
//! weeks and months. Only numbers: this is what an administrator sees of
//! others, so nothing about any single meal belongs here.

use jiff::civil::{Date, Weekday};
use jiff::{Span, ToSpan};
use serde::Serialize;

use crate::error::AppError;
use crate::store::{Calls, Store, kept_from};

/// Half a year of weeks. Months go as far back as the calls of the model are kept.
const WEEKS: usize = 26;

/// One week, from Monday to Sunday, or one month. The present one is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stretch {
    from: Date,
    to: Date,
    /// With something in the diary.
    days: u32,
    meals: u32,
    #[serde(flatten)]
    calls: Calls,
}

/// The latest first, the present one always, and nothing before the first one
/// with something in it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct History {
    weeks: Vec<Stretch>,
    months: Vec<Stretch>,
}

/// What there is of a single day.
struct Day {
    date: Date,
    meals: u32,
    calls: Calls,
}

fn monday(day: Date) -> Date {
    day.saturating_sub(i64::from(day.weekday().since(Weekday::Monday)).days())
}

fn week_of(day: Date) -> (Date, Date) {
    let from = monday(day);
    (from, from.saturating_add(6.days()))
}

fn month_of(day: Date) -> (Date, Date) {
    (day.first_of_month(), day.last_of_month())
}

/// Meals planned for tomorrow are not written down yet.
fn days(store: &Store, user: i64, from: Date, today: Date) -> Result<Vec<Day>, AppError> {
    let meals = store.count_entries(user, from, today)?;
    let calls = store.model_calls(user, from, today)?;
    let meals = meals.into_iter().map(|(date, meals)| Day {
        date,
        meals,
        calls: Calls::default(),
    });
    let calls = calls.into_iter().map(|(date, calls)| Day {
        date,
        meals: 0,
        calls,
    });
    Ok(meals.chain(calls).collect())
}

fn sum((from, to): (Date, Date), days: &[Day]) -> Stretch {
    let mut sum = Stretch {
        from,
        to,
        days: 0,
        meals: 0,
        calls: Calls::default(),
    };
    for day in days.iter().filter(|day| (from..=to).contains(&day.date)) {
        sum.days += u32::from(day.meals > 0);
        sum.meals += day.meals;
        sum.calls += day.calls;
    }
    sum
}

/// The present stretch and those before it, not longer ago than `first`.
fn back(
    today: Date,
    first: Date,
    stretch_of: fn(Date) -> (Date, Date),
    length: Span,
    days: &[Day],
) -> Vec<Stretch> {
    let mut from = stretch_of(today).0;
    let mut all = Vec::new();
    loop {
        all.push(sum(stretch_of(from), days));
        let before = from.saturating_sub(length);
        if before < first || before == from {
            break;
        }
        from = before;
    }
    let is_empty = |one: &Stretch| one.meals == 0 && one.calls == Calls::default();
    while all.len() > 1 && all.last().is_some_and(is_empty) {
        all.pop();
    }
    all
}

pub fn history(store: &Store, user: i64, today: Date) -> Result<History, AppError> {
    let first_month = kept_from(today);
    let weeks = i64::try_from(WEEKS - 1).map_err(AppError::internal)?;
    let first_week = monday(today).saturating_sub(weeks.weeks());
    let days = days(store, user, first_month.min(first_week), today)?;
    Ok(History {
        weeks: back(today, first_week, week_of, 1.week(), &days),
        months: back(today, first_month, month_of, 1.month(), &days),
    })
}

pub fn this_week(store: &Store, user: i64, today: Date) -> Result<Stretch, AppError> {
    let week = week_of(today);
    Ok(sum(week, &days(store, user, week.0, today)?))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn day(date: Date, meals: u32, cost: i64) -> Day {
        Day {
            date,
            meals,
            calls: Calls {
                requests: u32::from(cost > 0),
                cost,
                ..Calls::default()
            },
        }
    }

    fn weeks(today: Date, first: Date, days: &[Day]) -> Vec<Stretch> {
        back(today, first, week_of, 1.week(), days)
    }

    #[test]
    fn a_week_goes_from_monday_to_sunday() {
        let whole = (date(2026, 12, 28), date(2027, 1, 3));
        for day in ["2026-12-28", "2026-12-31", "2027-01-01", "2027-01-03"] {
            assert_eq!(week_of(day.parse().expect("a day")), whole, "{day}");
        }
        assert_eq!(week_of(date(2027, 1, 4)).0, date(2027, 1, 4));
        assert_eq!(
            month_of(date(2028, 2, 10)),
            (date(2028, 2, 1), date(2028, 2, 29))
        );
    }

    #[test]
    fn days_fall_into_their_week_and_month() {
        let days = [
            day(date(2026, 12, 31), 3, 0),
            day(date(2026, 12, 31), 0, 500),
            day(date(2027, 1, 3), 1, 0),
            day(date(2027, 1, 4), 2, 700),
        ];
        let found = weeks(date(2027, 1, 4), date(2026, 12, 1), &days);
        let of_week =
            |week: &Stretch| (week.days, week.meals, week.calls.requests, week.calls.cost);
        assert_eq!(
            found.iter().map(of_week).collect::<Vec<_>>(),
            [(1, 2, 1, 700), (2, 4, 1, 500)]
        );
        let found = back(
            date(2027, 1, 4),
            date(2025, 1, 1),
            month_of,
            1.month(),
            &days,
        );
        assert_eq!(
            found.iter().map(of_week).collect::<Vec<_>>(),
            [(2, 3, 1, 700), (1, 3, 1, 500)]
        );
    }

    #[test]
    fn the_present_one_is_there_even_when_empty_and_a_gap_stays() {
        let today = date(2027, 3, 31);
        let empty = weeks(today, date(2026, 1, 5), &[]);
        assert_eq!(empty.len(), 1);
        assert_eq!((empty[0].from, empty[0].meals), (date(2027, 3, 29), 0));
        let old = [day(date(2027, 3, 10), 1, 0)];
        let found = weeks(today, date(2026, 1, 5), &old);
        let meals: Vec<_> = found.iter().map(|week| week.meals).collect();
        assert_eq!(meals, [0, 0, 0, 1]);
        // From the 31st too every month comes once.
        let months = back(
            today,
            date(2026, 12, 1),
            month_of,
            1.month(),
            &[day(date(2026, 12, 1), 1, 0)],
        );
        let from: Vec<_> = months.iter().map(|month| month.from.month()).collect();
        assert_eq!(from, [3, 2, 1, 12]);
    }
}
