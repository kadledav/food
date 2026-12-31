//! Which days may be averaged, counted and compared. Everything that does so
//! asks here, so that no page says anything else about the same days.

use jiff::ToSpan;
use jiff::civil::Date;

use crate::allowance::Allowance;
use crate::nutrition::{Values, tenths};
use crate::store::DayValues;

/// Of breakfast, lunch and dinner: with only one of them the rest was most
/// likely not written, whatever snacks there are. Many people leave one out.
const MAIN_MEALS_OF_WHOLE_DAY: u32 = 2;
/// With fewer complete days a period says little.
pub const ENOUGH: usize = 3;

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
    is_finished(day, today)
        && day.known
        && day.missing == 0
        && day.main_meals >= MAIN_MEALS_OF_WHOLE_DAY
}

pub fn complete(days: &[DayValues], today: Date) -> Vec<&DayValues> {
    days.iter().filter(|day| is_complete(day, today)).collect()
}

/// Of all of them together, `None` without any.
pub fn total(days: &[&DayValues]) -> Option<Values> {
    let sum: Values = days.iter().map(|day| day.values).sum();
    (!days.is_empty()).then(|| sum.rounded())
}

/// Of one day, `None` without any.
pub fn average(days: &[&DayValues]) -> Option<Values> {
    let count = days.len() as f64;
    let sum: Values = days.iter().map(|day| day.values).sum();
    (!days.is_empty()).then(|| Values {
        kcal: (sum.kcal / count).round(),
        protein: tenths(sum.protein / count),
        carbs: tenths(sum.carbs / count),
        fat: tenths(sum.fat / count),
        fat_high: tenths(sum.fat_high / count),
        fiber: tenths(sum.fiber / count),
        details: sum.details.times(1.0 / count).rounded(),
    })
}

/// Those that are over, but were not written down as a whole: there was more in
/// them than their values say.
pub fn partly(days: &[DayValues], today: Date) -> impl Iterator<Item = &DayValues> {
    days.iter()
        .filter(move |day| is_finished(day, today) && !is_complete(day, today))
}

/// How many of them had more fat than the most for a day, `None` without one.
pub fn over<'a>(
    days: impl IntoIterator<Item = &'a DayValues>,
    allowance: &Allowance,
) -> Option<usize> {
    let most = allowance.fat_goal()?;
    let is_over = |day: &&DayValues| allowance.fat_of(&day.values) > most;
    Some(days.into_iter().filter(is_over).count())
}

/// Over the limit of the diet? Without it nothing is: more than a target is no fault.
pub fn is_over_limit(day: &DayValues, allowance: &Allowance) -> bool {
    let limit = allowance.limits.map(|limits| limits.day);
    limit.is_some_and(|limit| allowance.fat_of(&day.values) > limit)
}

/// How many are not complete, but `over` already by what is written.
pub fn partly_over(days: &[DayValues], today: Date, allowance: &Allowance) -> Option<usize> {
    over(partly(days, today), allowance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::told::Told;

    #[test]
    fn only_whole_days_that_are_over_are_complete() {
        let today = Date::constant(2026, 3, 5);
        let day = |day, missing, main_meals| DayValues {
            date: Date::constant(2026, 3, day),
            values: Values::default(),
            missing,
            known: true,
            told: Told::default(),
            main_meals,
        };
        let days = [
            day(1, 0, 2),
            day(2, 1, 3),
            day(3, 0, 1),
            day(4, 0, 3),
            day(5, 0, 3),
            day(6, 0, 3),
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
