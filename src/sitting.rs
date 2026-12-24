//! What was eaten as one meal: the limit of a meal and the search for what was
//! before troubles count all of it together.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::DateTime;

use crate::diet::MealSoFar;
use crate::meal::Meal;
use crate::nutrition::Values;
use crate::store::When;

/// After a longer pause it is another meal, though of the same kind: a snack
/// after midnight and one before the next midnight.
const PAUSE_HOURS: i64 = 4;

/// Numbers the meals of entries that come in the order they were eaten.
#[derive(Default)]
pub struct Sittings {
    /// Of each kind when it was eaten last and the number of that meal.
    last: BTreeMap<Meal, (DateTime, usize)>,
    count: usize,
}

impl Sittings {
    /// The meal that an entry belongs to, from 0: entries of the same kind on
    /// the same day are one, without a long pause.
    pub fn number(&mut self, when: &When) -> usize {
        let at = when.at();
        let goes_on = |(last, _): &&mut (DateTime, usize)| {
            last.date() == at.date() && at <= last.saturating_add(PAUSE_HOURS.hours())
        };
        if let Some((last, number)) = self.last.get_mut(&when.meal()).filter(goes_on) {
            *last = at;
            return *number;
        }
        let number = self.count;
        self.last.insert(when.meal(), (at, number));
        self.count += 1;
        number
    }
}

/// What belongs to the meal that is eaten `now`, of `entries` in their order.
pub fn so_far(now: &When, entries: &[(When, Option<Values>)]) -> MealSoFar {
    let mut sittings = Sittings::default();
    let earlier = entries.partition_point(|(when, _)| when.at() <= now.at());
    let (earlier, later) = entries.split_at(earlier);
    let mut number = |(when, _): &(When, Option<Values>)| sittings.number(when);
    let mut numbers: Vec<_> = earlier.iter().map(&mut number).collect();
    let own = number(&(*now, None));
    numbers.extend(later.iter().map(number));
    let mut so_far = MealSoFar::nothing(now.meal());
    for (_, (_, values)) in numbers.iter().zip(entries).filter(|(n, _)| **n == own) {
        so_far.add(values.as_ref());
    }
    so_far
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::Date;

    fn at(day: i8, time: &str, meal: Meal) -> When {
        let date = Date::constant(2026, 3, day);
        When::new(date, time.parse().expect("a time"), meal, date).expect("a moment")
    }

    #[test]
    fn a_long_pause_makes_another_meal() {
        let mut sittings = Sittings::default();
        let mut number = |day, time, meal| sittings.number(&at(day, time, meal));
        assert_eq!(number(1, "00:20", Meal::LateSnack), 0);
        assert_eq!(number(1, "11:30", Meal::Lunch), 1);
        assert_eq!(number(1, "12:10", Meal::AfternoonSnack), 2);
        assert_eq!(number(1, "15:30", Meal::Lunch), 1);
        assert_eq!(number(1, "19:00", Meal::Lunch), 1);
        assert_eq!(number(1, "23:01", Meal::Lunch), 3);
        assert_eq!(number(1, "23:50", Meal::LateSnack), 4);
        assert_eq!(number(2, "00:20", Meal::LateSnack), 5);
    }

    #[test]
    fn only_the_present_meal_counts() {
        let fat = |fat| {
            Some(Values {
                fat_high: fat,
                ..Values::default()
            })
        };
        let entries = [
            (at(1, "00:20", Meal::LateSnack), fat(1.0)),
            (at(1, "12:00", Meal::Lunch), fat(2.0)),
            (at(1, "23:00", Meal::LateSnack), fat(4.0)),
            (at(1, "23:55", Meal::LateSnack), fat(8.0)),
        ];
        let of = |time, meal| {
            let mut expected = MealSoFar::nothing(meal);
            let found = so_far(&at(1, time, meal), &entries);
            move |fats: &[f64]| {
                for one in fats {
                    expected.add(fat(*one).as_ref());
                }
                assert_eq!(found, expected, "{time}");
            }
        };
        of("23:30", Meal::LateSnack)(&[4.0, 8.0]);
        of("01:00", Meal::LateSnack)(&[1.0]);
        of("12:30", Meal::Lunch)(&[2.0]);
        of("18:00", Meal::Dinner)(&[]);
    }
}
