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
    is_told: fn(&Told, &Values) -> bool,
}

const SATURATED_FAT: Detail = Detail {
    name: "saturated_fat",
    is_told: |told, values| told.fat >= values.fat * MOST,
};
const SUGARS: Detail = Detail {
    name: "sugars",
    is_told: |told, values| told.carbs >= values.carbs * MOST,
};
const SALT: Detail = Detail {
    name: "salt",
    is_told: |told, values| told.kcal >= values.kcal * MOST,
};

/// Those that most of the food of the day says nothing about.
pub fn untold(day: &DayValues) -> Vec<&'static str> {
    [SATURATED_FAT, SUGARS, SALT]
        .iter()
        .filter(|detail| !(detail.is_told)(&day.told, &day.values))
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
        let average = |detail: &Detail, of: fn(Details) -> Part| {
            let told = days
                .iter()
                .filter(|day| (detail.is_told)(&day.told, &day.values));
            let (count, sum) = told.fold((0_usize, Details::default()), |(count, sum), day| {
                (count + 1, sum + day.values.details)
            });
            let average = if count >= ENOUGH {
                of(sum.times(1.0 / count as f64).rounded())
            } else {
                Part::UNKNOWN
            };
            (average, count)
        };
        let (saturated_fat, of_fat) = average(&SATURATED_FAT, |details| details.saturated_fat);
        let (sugars, of_sugars) = average(&SUGARS, |details| details.sugars);
        let (salt, of_salt) = average(&SALT, |details| details.salt);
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
}
