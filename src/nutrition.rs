//! What food contains, and which numbers are possible at all.

use std::collections::BTreeSet;
use std::iter::Sum;
use std::ops::Add;

use serde::{Deserialize, Serialize};

use crate::text::{fits, tidy};

pub const MAX_ITEMS: usize = 30;
pub const MAX_NAME_CHARS: usize = 100;
const MAX_GRAMS: f64 = 5000.0;
/// Pure fat has 9 kcal/g; a little more allows for rounding.
const MAX_KCAL_PER_GRAM: f64 = 9.5;
/// Rounding of values on a label.
const ROUNDING_GRAMS: f64 = 1.0;

/// Energy in kcal, the rest in grams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Values {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// The upper estimate of fat, never less than `fat`.
    pub fat_high: f64,
    pub fiber: f64,
}

/// Values as they come from outside.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct RawValues {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    /// Without it the fat is known exactly.
    pub fat_high: Option<f64>,
    #[serde(default)]
    pub fiber: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub grams: f64,
    #[serde(flatten)]
    pub values: Values,
}

/// What matters to a sensitive gallbladder besides the amount of fat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    Fried,
    FattyMeat,
    Cream,
    Alcohol,
    Spicy,
    Bloating,
}

/// Where it is optional, `None` means that nobody knows which apply.
pub type Flags = BTreeSet<Flag>;

/// Flags of food made of `parts`. When nothing is known about a part, the
/// whole has either the flags of the others or unknown ones, never none.
pub fn flags_of_all(parts: &[Option<Flags>]) -> Option<Flags> {
    let all: Flags = parts.iter().flatten().flatten().copied().collect();
    let known = !parts.is_empty() && parts.iter().all(Option::is_some);
    (known || !all.is_empty()).then_some(all)
}

impl Values {
    /// Checks the values of `grams` of a food and rounds them. The error is
    /// a Czech sentence.
    pub fn checked(raw: &RawValues, grams: f64) -> Result<Self, String> {
        if !(grams.is_finite() && grams > 0.0 && grams <= MAX_GRAMS) {
            return Err(format!(
                "Hmotnost musí být větší než 0 a nejvýš {MAX_GRAMS} g."
            ));
        }
        let fat_high = raw.fat_high.unwrap_or(raw.fat);
        let parts = [raw.protein, raw.carbs, raw.fat, fat_high, raw.fiber];
        // NaN is in no range.
        if !parts
            .iter()
            .all(|part| (0.0..=grams + ROUNDING_GRAMS).contains(part))
        {
            return Err("Živiny nesmí být záporné ani vážit víc než samo jídlo.".to_owned());
        }
        if raw.protein + raw.carbs + raw.fat > grams * 1.05 + ROUNDING_GRAMS {
            return Err("Bílkoviny, sacharidy a tuky dohromady váží víc než jídlo.".to_owned());
        }
        if !(0.0..=grams * MAX_KCAL_PER_GRAM + ROUNDING_GRAMS).contains(&raw.kcal) {
            return Err("Tolik energie se do takové hmotnosti nevejde.".to_owned());
        }
        Ok(Self {
            kcal: raw.kcal.round(),
            protein: tenths(raw.protein),
            carbs: tenths(raw.carbs),
            fat: tenths(raw.fat),
            fat_high: tenths(fat_high.max(raw.fat)),
            fiber: tenths(raw.fiber),
        })
    }

    /// Values of `grams`, when these are of 100 g.
    pub fn of_grams(&self, grams: f64) -> RawValues {
        let part = |per_100: f64| per_100 * grams / 100.0;
        RawValues {
            kcal: part(self.kcal),
            protein: part(self.protein),
            carbs: part(self.carbs),
            fat: part(self.fat),
            fat_high: Some(part(self.fat_high)),
            fiber: part(self.fiber),
        }
    }

    /// What remains without `part` of it, never below zero.
    pub fn without(&self, part: &Self) -> Self {
        Self {
            kcal: (self.kcal - part.kcal).max(0.0),
            protein: (self.protein - part.protein).max(0.0),
            carbs: (self.carbs - part.carbs).max(0.0),
            fat: (self.fat - part.fat).max(0.0),
            fat_high: (self.fat_high - part.fat_high).max(0.0),
            fiber: (self.fiber - part.fiber).max(0.0),
        }
    }

    /// For showing: sums of tenths are not exact tenths.
    pub fn rounded(&self) -> Self {
        Self {
            kcal: self.kcal.round(),
            protein: tenths(self.protein),
            carbs: tenths(self.carbs),
            fat: tenths(self.fat),
            fat_high: tenths(self.fat_high),
            fiber: tenths(self.fiber),
        }
    }
}

impl Item {
    pub fn checked(name: &str, grams: f64, raw: &RawValues) -> Result<Self, String> {
        Ok(Self {
            name: checked_name(name)?,
            values: Values::checked(raw, grams)?,
            grams: tenths(grams).max(0.1),
        })
    }

    /// The same food, `portion` times as much of it.
    pub fn times(&self, portion: f64) -> Result<Self, String> {
        // Not a gram of rounding is lost when nothing changes.
        if portion == 1.0 {
            return Ok(self.clone());
        }
        // `of_grams` multiplies by a hundredth of what it gets.
        let values = self.values.of_grams(portion * 100.0);
        Self::checked(&self.name, self.grams * portion, &values)
    }
}

/// A name of a food.
pub fn checked_name(name: &str) -> Result<String, String> {
    let name = tidy(name);
    if name.is_empty() || !fits(&name, MAX_NAME_CHARS) {
        return Err(format!("Název musí mít 1 až {MAX_NAME_CHARS} znaků."));
    }
    Ok(name)
}

pub fn total(items: &[Item]) -> Values {
    items
        .iter()
        .map(|item| item.values)
        .sum::<Values>()
        .rounded()
}

pub fn tenths(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

impl Add for Values {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            kcal: self.kcal + other.kcal,
            protein: self.protein + other.protein,
            carbs: self.carbs + other.carbs,
            fat: self.fat + other.fat,
            fat_high: self.fat_high + other.fat_high,
            fiber: self.fiber + other.fiber,
        }
    }
}

impl Sum for Values {
    fn sum<I: Iterator<Item = Self>>(values: I) -> Self {
        values.fold(Self::default(), Add::add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(kcal: f64, protein: f64, carbs: f64, fat: f64) -> RawValues {
        RawValues {
            kcal,
            protein,
            carbs,
            fat,
            fat_high: None,
            fiber: 0.0,
        }
    }

    #[test]
    fn possible_values_pass_and_are_rounded() {
        let item = Item::checked(" máslo ", 10.0, &raw(74.6, 0.06, 0.1, 8.24)).expect("butter");
        assert_eq!(item.name, "máslo");
        assert_eq!(item.values.kcal, 75.0);
        assert_eq!(item.values.fat, 8.2);
        assert_eq!(item.values.fat_high, 8.2);
    }

    #[test]
    fn upper_fat_is_never_below_the_fat() {
        let low = RawValues {
            fat_high: Some(2.0),
            ..raw(100.0, 1.0, 1.0, 10.0)
        };
        assert_eq!(Values::checked(&low, 50.0).expect("values").fat_high, 10.0);
    }

    #[test]
    fn impossible_values_are_refused() {
        for (grams, values) in [
            (0.0, raw(0.0, 0.0, 0.0, 0.0)),
            (f64::NAN, raw(0.0, 0.0, 0.0, 0.0)),
            (5001.0, raw(0.0, 0.0, 0.0, 0.0)),
            (100.0, raw(-1.0, 0.0, 0.0, 0.0)),
            (100.0, raw(100.0, -0.1, 0.0, 0.0)),
            (100.0, raw(100.0, f64::NAN, 0.0, 0.0)),
            (100.0, raw(100.0, 0.0, 0.0, 102.0)),
            (100.0, raw(400.0, 50.0, 50.0, 50.0)),
            (100.0, raw(2000.0, 0.0, 0.0, 0.0)),
            (100.0, raw(f64::INFINITY, 0.0, 0.0, 0.0)),
        ] {
            assert!(
                Values::checked(&values, grams).is_err(),
                "{grams} {values:?}"
            );
        }
        assert!(checked_name(" \n ").is_err());
        assert!(checked_name(&"ř".repeat(101)).is_err());
    }

    #[test]
    fn unknown_flags_of_a_part_do_not_get_lost() {
        let none = || Some(Flags::new());
        let spicy = || Some(Flags::from([Flag::Spicy]));
        assert_eq!(flags_of_all(&[none(), none()]), none());
        assert_eq!(flags_of_all(&[none(), None]), None);
        assert_eq!(flags_of_all(&[spicy(), None]), spicy());
        assert_eq!(flags_of_all(&[none(), spicy()]), spicy());
        assert_eq!(flags_of_all(&[]), None);
    }

    #[test]
    fn scales_from_a_hundred_grams() {
        let per_100 = Values::checked(&raw(200.0, 10.0, 20.0, 5.0), 100.0).expect("values");
        let portion = Values::checked(&per_100.of_grams(250.0), 250.0).expect("values");
        assert_eq!((portion.kcal, portion.fat), (500.0, 12.5));
    }
}
