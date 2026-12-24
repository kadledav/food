//! What was eaten as one meal: the limit of a meal and the search for what was
//! before troubles count all of it together.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::DateTime;

use crate::diet::{Before, MealSoFar};
use crate::error::AppError;
use crate::meal::Meal;
use crate::nutrition::{Values, total};
use crate::store::{MAX_ENTRIES_A_DAY, Store, When};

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

/// Is it still the meal of which something was eaten at `last`?
fn goes_on(last: DateTime, at: DateTime) -> bool {
    last.date() == at.date() && at <= last.saturating_add(PAUSE_HOURS.hours())
}

impl Sittings {
    /// The meal that an entry belongs to, from 0: entries of the same kind on
    /// the same day are one, without a long pause.
    pub fn number(&mut self, when: &When) -> usize {
        self.place(when.at(), when.meal())
    }

    fn place(&mut self, at: DateTime, kind: Meal) -> usize {
        let present = self.last.get_mut(&kind);
        if let Some((last, number)) = present.filter(|(last, _)| goes_on(*last, at)) {
            *last = at;
            return *number;
        }
        let number = self.count;
        self.last.insert(kind, (at, number));
        self.count += 1;
        number
    }
}

/// What a day has already had when something is to be eaten now. Everything
/// that judges food before it is eaten asks here.
pub struct Today {
    now: When,
    entries: Vec<Known>,
}

struct Known {
    id: i64,
    when: When,
    /// `None` when nobody knows them.
    values: Option<Values>,
    /// Is there more in it than the values say?
    incomplete: bool,
}

impl Today {
    /// The day of `now`, for food at its kind of meal.
    pub fn new(store: &Store, user: i64, now: When) -> Result<Self, AppError> {
        let day = now.date();
        let entries = store.entries(user, day, day, None, MAX_ENTRIES_A_DAY)?;
        let entries = entries.into_iter().map(|entry| Known {
            id: entry.id,
            when: entry.when,
            values: (!entry.items.is_empty()).then(|| total(&entry.items)),
            incomplete: !entry.unknown.is_empty(),
        });
        Ok(Self {
            now,
            entries: entries.collect(),
        })
    }

    pub fn eaten(&self) -> Values {
        self.entries.iter().filter_map(|entry| entry.values).sum()
    }

    /// Entries without values or without a part of them.
    pub fn missing(&self) -> usize {
        let entries = self.entries.iter();
        let unknown = entries.filter(|entry| entry.values.is_none() || entry.incomplete);
        unknown.count()
    }

    /// What counts before the food, without some of the entries.
    pub fn before(&self, without: &[i64]) -> Before {
        let entries = self.entries.iter();
        let entries: Vec<_> = entries
            .filter(|entry| !without.contains(&entry.id))
            .collect();
        let known = entries.iter().filter_map(|entry| entry.values);
        Before {
            day: known.map(|values| values.fat_high).sum(),
            meal: self.meal(&entries),
        }
    }

    /// The meal that goes on now. When none does, the next one of its kind
    /// that is already written for later: the food will be a part of it.
    fn meal(&self, entries: &[&Known]) -> MealSoFar {
        let (kind, now) = (self.now.meal(), self.now.at());
        let of_kind = entries.iter().filter(|entry| entry.when.meal() == kind);
        let of_kind: Vec<_> = of_kind.map(|entry| (entry.when.at(), *entry)).collect();
        let (earlier, later) = of_kind.split_at(of_kind.partition_point(|(at, _)| *at <= now));
        let is_begun = earlier.last().is_some_and(|(last, _)| goes_on(*last, now));
        let planned = later.first().filter(|_| !is_begun);

        let mut sittings = Sittings::default();
        let mut number = |at: DateTime| sittings.place(at, kind);
        let mut numbers: Vec<_> = earlier.iter().map(|(at, _)| number(*at)).collect();
        let own = number(planned.map_or(now, |(at, _)| *at));
        numbers.extend(later.iter().map(|(at, _)| number(*at)));
        let mut so_far = MealSoFar::nothing(kind);
        for (_, (_, entry)) in numbers.iter().zip(&of_kind).filter(|(n, _)| **n == own) {
            so_far.add(entry.values.as_ref());
            if entry.incomplete {
                so_far.miss_a_part();
            }
        }
        so_far
    }
}

#[cfg(test)]
mod agreement;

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

    /// Fat that counts at `time`, and the entries without values.
    fn counted(entries: &[(&str, Meal, Option<f64>)], time: &str, meal: Meal) -> (f64, usize) {
        let entries = entries.iter().map(|(time, meal, fat)| Known {
            id: 0,
            when: at(1, time, *meal),
            values: fat.map(|fat_high| Values {
                fat_high,
                ..Values::default()
            }),
            incomplete: false,
        });
        let today = Today {
            now: at(1, time, meal),
            entries: entries.collect(),
        };
        let before = today.before(&[]).meal;
        (before.fat_high, before.missing)
    }

    #[test]
    fn what_is_not_whole_is_missing() {
        let entry = |fat: Option<f64>, incomplete| Known {
            id: 0,
            when: at(1, "12:00", Meal::Lunch),
            values: fat.map(|fat_high| Values {
                fat_high,
                ..Values::default()
            }),
            incomplete,
        };
        let today = Today {
            now: at(1, "12:00", Meal::Lunch),
            entries: vec![
                entry(Some(1.0), false),
                entry(Some(2.0), true),
                entry(None, false),
            ],
        };
        assert_eq!((today.eaten().fat_high, today.missing()), (3.0, 2));
    }

    #[test]
    fn only_the_present_meal_counts() {
        use Meal::{Dinner, LateSnack, Lunch};
        let entries = [
            ("00:20", LateSnack, Some(1.0)),
            ("12:00", Lunch, Some(2.0)),
            ("23:00", LateSnack, Some(4.0)),
            ("23:55", LateSnack, Some(8.0)),
        ];
        for (time, meal, fat) in [
            ("23:30", LateSnack, 12.0),
            ("01:00", LateSnack, 1.0),
            ("12:30", Lunch, 2.0),
            // Nothing goes on, but something is planned.
            ("05:00", LateSnack, 12.0),
            ("06:00", Lunch, 2.0),
            ("16:30", Lunch, 0.0),
            ("18:00", Dinner, 0.0),
        ] {
            assert_eq!(counted(&entries, time, meal), (fat, 0), "{time}");
        }
        // The meal has begun: what is written for later moves nothing away.
        let dinner = [("17:05", Dinner, Some(14.0)), ("21:30", Dinner, Some(1.0))];
        assert_eq!(counted(&dinner, "20:12", Dinner), (15.0, 0));
        assert_eq!(counted(&dinner, "17:10", Dinner), (14.0, 0));
        assert_eq!(counted(&dinner, "15:00", Dinner), (14.0, 0));
        assert_eq!(counted(&dinner, "21:05", Dinner), (15.0, 0));
        assert_eq!(counted(&dinner, "21:06", Dinner), (1.0, 0));
        // An unknown one holds a meal together too.
        let unknown = [
            ("14:00", Dinner, Some(14.0)),
            ("17:00", Dinner, None),
            ("20:30", Dinner, Some(1.0)),
        ];
        assert_eq!(counted(&unknown, "20:40", Dinner), (15.0, 1));
    }
}
