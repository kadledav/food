//! Whether so much of the food says its saturated fat, sugars and salt that a
//! sum of them means something. Older entries say none of them, and a sum of
//! the few others would only look low.

use serde::Serialize;

use crate::days::ENOUGH;
use crate::details::{Details, Part};
use crate::nutrition::Values;
use crate::store::DayValues;

/// Of a day, by the food that says them: there may be a little more, but no
/// longer several times as much.
const MOST: f64 = 0.8;

/// How much of a day is in the food that says each of them. The fat and the
/// carbohydrates tell how much the food without them may hide; salt is in
/// neither, so there it is the energy.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Told {
    /// Grams of fat in the food that says its saturated fat.
    pub fat: f64,
    /// Grams of carbohydrates in the food that says its sugars.
    pub carbs: f64,
    /// Energy of the food that says its salt.
    pub kcal: f64,
}

/// One of them.
struct Detail {
    name: &'static str,
    part: fn(&Details) -> Part,
    /// What it hides in, all of it and what is in the food that says it.
    all: fn(&Values) -> f64,
    told: fn(&Told) -> f64,
}

const SATURATED_FAT: Detail = Detail {
    name: "saturated_fat",
    part: |details| details.saturated_fat,
    all: |values| values.fat,
    told: |told| told.fat,
};
const SUGARS: Detail = Detail {
    name: "sugars",
    part: |details| details.sugars,
    all: |values| values.carbs,
    told: |told| told.carbs,
};
const SALT: Detail = Detail {
    name: "salt",
    part: |details| details.salt,
    all: |values| values.kcal,
    told: |told| told.kcal,
};

impl Detail {
    fn is_told(&self, day: &DayValues) -> bool {
        let all = (self.all)(&day.values);
        if all > 0.0 {
            (self.told)(&day.told) >= all * MOST
        } else {
            // Nothing is most of nothing, so all of the food has to say it.
            (self.part)(&day.values.details).exactly().is_some()
        }
    }
}

/// Those that most of the food of the day says nothing about.
pub fn untold(day: &DayValues) -> Vec<&'static str> {
    [SATURATED_FAT, SUGARS, SALT]
        .iter()
        .filter(|detail| !detail.is_told(day))
        .map(|detail| detail.name)
        .collect()
}

/// Averages of a day, each only of the days that say it.
#[derive(Debug, Serialize)]
pub struct Averages {
    /// Unknown when fewer than `ENOUGH` days say it.
    #[serde(flatten)]
    average: Details,
    days: Days,
}

/// On how many days each of them stands.
#[derive(Debug, Serialize)]
struct Days {
    saturated_fat: usize,
    sugars: usize,
    salt: usize,
}

impl Averages {
    pub fn of(days: &[&DayValues]) -> Self {
        let average = |detail: &Detail| {
            let told = days.iter().filter(|day| detail.is_told(day));
            let (count, sum) = told.fold((0_usize, Details::default()), |(count, sum), day| {
                (count + 1, sum + day.values.details)
            });
            if count < ENOUGH {
                return (Part::UNKNOWN, count);
            }
            let average = (detail.part)(&sum.times(1.0 / count as f64).rounded());
            // "At least 0" says nothing, so it stands on no days either.
            (average, if average.is_said() { count } else { 0 })
        };
        let (saturated_fat, of_fat) = average(&SATURATED_FAT);
        let (sugars, of_sugars) = average(&SUGARS);
        let (salt, of_salt) = average(&SALT);
        Self {
            average: Details {
                saturated_fat,
                sugars,
                salt,
            },
            days: Days {
                saturated_fat: of_fat,
                sugars: of_sugars,
                salt: of_salt,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::Date;
    use serde_json::json;

    use super::*;

    /// 40 g of fat, all details said for `share` of the food, 10 g of saturated fat in it.
    fn day(share: f64) -> DayValues {
        let part = |grams| Part::of_sum(grams, share == 1.0);
        let details = Details {
            saturated_fat: part(10.0),
            sugars: part(30.0),
            salt: part(4.0),
        };
        let values = Values {
            kcal: 2000.0,
            carbs: 200.0,
            fat: 40.0,
            fat_high: 50.0,
            details,
            ..Values::default()
        };
        DayValues {
            date: Date::constant(2026, 3, 1),
            values,
            told: Told {
                fat: 40.0 * share,
                carbs: 200.0 * share,
                kcal: 2000.0 * share,
            },
            missing: 0,
            known: true,
            main_meals: 3,
        }
    }

    fn averages(shares: &[f64]) -> serde_json::Value {
        let days: Vec<_> = shares.iter().map(|share| day(*share)).collect();
        json!(Averages::of(&days.iter().collect::<Vec<_>>()))
    }

    #[test]
    fn days_that_say_little_make_no_average_lower() {
        let shown = averages(&[1.0, 1.0, 0.1, 1.0, 0.0]);
        assert_eq!(
            shown,
            json!({ "saturated_fat": 10.0, "sugars": 30.0, "salt": 4.0,
                    "days": { "saturated_fat": 3, "sugars": 3, "salt": 3 } })
        );
        assert_eq!(untold(&day(0.1)), ["saturated_fat", "sugars", "salt"]);
        assert!(untold(&day(1.0)).is_empty());
    }

    #[test]
    fn with_a_little_unsaid_it_is_at_least_so_much() {
        let shown = averages(&[1.0, 0.8, 1.0]);
        assert_eq!(shown["saturated_fat"], 10.0);
        assert_eq!(
            shown["at_least"],
            json!(["saturated_fat", "sugars", "salt"])
        );
        assert!(untold(&day(0.8)).is_empty());
    }

    #[test]
    fn of_two_days_nothing_is_said() {
        let shown = averages(&[1.0, 1.0, 0.5]);
        assert_eq!(shown["salt"], json!(null));
        assert_eq!(shown["days"]["salt"], 2);
    }

    /// Without fat and carbohydrates, in food that says its details or not.
    fn lean_day(said: bool) -> DayValues {
        let mut lean = day(if said { 1.0 } else { 0.0 });
        (lean.values.fat, lean.values.fat_high, lean.values.carbs) = (0.0, 0.0, 0.0);
        (lean.told.fat, lean.told.carbs) = (0.0, 0.0);
        let part = |grams| Part::of_sum(grams, said);
        lean.values.details = Details {
            saturated_fat: part(0.0),
            sugars: part(0.0),
            salt: part(if said { 4.0 } else { 0.0 }),
        };
        lean
    }

    #[test]
    fn without_any_fat_it_is_known_only_when_the_food_says_it() {
        let of = |said| {
            let days = [lean_day(said), lean_day(said), lean_day(said)];
            json!(Averages::of(&days.iter().collect::<Vec<_>>()))
        };
        let silent = of(false);
        assert_eq!(silent["saturated_fat"], json!(null));
        assert_eq!(silent["sugars"], json!(null));
        assert_eq!(
            silent["days"],
            json!({ "saturated_fat": 0, "sugars": 0, "salt": 0 })
        );
        assert_eq!(
            untold(&lean_day(false)),
            ["saturated_fat", "sugars", "salt"]
        );
        let stated = of(true);
        assert_eq!(stated["saturated_fat"], 0.0);
        assert_eq!(stated["sugars"], 0.0);
        assert_eq!(
            stated["days"],
            json!({ "saturated_fat": 3, "sugars": 3, "salt": 3 })
        );
        assert!(untold(&lean_day(true)).is_empty());
    }

    #[test]
    fn at_least_nothing_stands_on_no_days() {
        // Nearly all of the food says it has no sugars, something does not say.
        let mut bread = day(0.9);
        bread.values.details.sugars = Part::of_sum(0.0, false);
        let shown = json!(Averages::of(&[&bread, &bread, &bread]));
        assert_eq!(shown["sugars"], json!(null));
        assert_eq!(shown["days"]["sugars"], 0);
        assert_eq!(shown["days"]["salt"], 3);
    }
}
