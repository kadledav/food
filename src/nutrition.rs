//! What food contains, and which numbers are possible at all.

use std::collections::BTreeSet;
use std::iter::Sum;
use std::ops::Add;

use serde::de::IntoDeserializer;
use serde::de::value::Error as WordError;
use serde::{Deserialize, Serialize};

use crate::barcode::Barcode;
use crate::details::{Details, Said};
use crate::text::{fits, share_a_word, tidy};

pub const MAX_ITEMS: usize = 30;
pub const MAX_NAME_CHARS: usize = 100;
/// Of one item, in its unit.
pub const MAX_GRAMS: f64 = 5000.0;
/// Pure fat has 9 kcal/g; a little more allows for rounding.
const MAX_KCAL_PER_GRAM: f64 = 9.5;
/// Values of less than this are rounded too much to tell what food it was.
const TELLING_GRAMS: f64 = 20.0;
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
    #[serde(flatten)]
    pub details: Details,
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
    #[serde(flatten)]
    pub details: Said,
}

/// What an amount of food is measured in. Nothing converts one to the other:
/// nobody knows how much a millilitre weighs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    G,
    Ml,
}

impl Unit {
    fn is_gram(&self) -> bool {
        *self == Self::G
    }
}

/// Where values come from, when it is neither an estimate nor the user's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    OwnFood,
    OpenFoodFacts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    /// Or millilitres, by `unit`.
    pub grams: f64,
    #[serde(flatten)]
    pub values: Values,
    #[serde(default, skip_serializing_if = "Unit::is_gram")]
    pub unit: Unit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Origin>,
    /// Which it was written by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Barcode>,
    /// Is it the fat used to prepare the meal? See `AddedFat`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub added: bool,
}

// Serde passes a reference.
fn is_false(value: &bool) -> bool {
    !value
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

/// Reads names separated by commas; an empty text is no flags.
pub fn flags_of_names(names: &str) -> Result<Flags, String> {
    let names = names.split(',').filter(|_| !names.is_empty());
    let flags = names.map(|name| {
        let flag: Result<Flag, WordError> = Flag::deserialize(name.into_deserializer());
        flag.map_err(|_| "Tohle označení jídla neznám.".to_owned())
    });
    flags.collect()
}

/// Flags of food made of `parts`. When nothing is known about a part, the
/// whole has either the flags of the others or unknown ones, never none.
pub fn flags_of_all(parts: &[Option<Flags>]) -> Option<Flags> {
    let all: Flags = parts.iter().flatten().flatten().copied().collect();
    let known = !parts.is_empty() && parts.iter().all(Option::is_some);
    (known || !all.is_empty()).then_some(all)
}

impl RawValues {
    /// Can so much food have these values? The error is a Czech sentence.
    fn check_weight(&self, grams: f64) -> Result<(), String> {
        let fat_high = self.fat_high.unwrap_or(self.fat);
        let parts = [self.protein, self.carbs, self.fat, fat_high, self.fiber];
        // NaN is in no range.
        if !parts
            .iter()
            .all(|part| (0.0..=grams + ROUNDING_GRAMS).contains(part))
        {
            return Err("Živiny nesmí být záporné ani vážit víc než samo jídlo.".to_owned());
        }
        if self.protein + self.carbs + self.fat > grams * 1.05 + ROUNDING_GRAMS {
            return Err("Bílkoviny, sacharidy a tuky dohromady váží víc než jídlo.".to_owned());
        }
        if !(0.0..=grams * MAX_KCAL_PER_GRAM + ROUNDING_GRAMS).contains(&self.kcal) {
            return Err("Tolik energie se do takové hmotnosti nevejde.".to_owned());
        }
        Ok(())
    }

    /// Without the details that `grams` of such food cannot have, for values
    /// that nobody can put right.
    pub fn with_possible_details(self, grams: f64) -> Self {
        Self {
            details: self
                .details
                .details()
                .possible(self.carbs, self.fat, grams)
                .into(),
            ..self
        }
    }
}

impl From<&RawValues> for Values {
    fn from(raw: &RawValues) -> Self {
        Self {
            kcal: raw.kcal,
            protein: raw.protein,
            carbs: raw.carbs,
            fat: raw.fat,
            fat_high: raw.fat_high.unwrap_or(raw.fat).max(raw.fat),
            fiber: raw.fiber,
            details: raw.details.details(),
        }
    }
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
        raw.check_weight(grams)?;
        let details = raw.details.details().checked(raw.carbs, raw.fat, grams)?;
        Ok(Self {
            details,
            ..Self::from(raw)
        }
        .rounded())
    }

    /// Could food with these values weigh so little?
    pub fn fit_in(&self, grams: f64) -> bool {
        self.of_grams(100.0).check_weight(grams).is_ok()
    }

    /// Values of so many times as much food.
    pub fn times(&self, portion: f64) -> Self {
        // `of_grams` multiplies by a hundredth of what it gets.
        Self::from(&self.of_grams(portion * 100.0)).rounded()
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
            details: self.details.times(grams / 100.0).into(),
        }
    }

    fn grams(&self) -> [f64; 5] {
        [
            self.protein,
            self.carbs,
            self.fat,
            self.fat_high,
            self.fiber,
        ]
    }

    /// Is it worth telling the user? Not for a crumb nor for a tenth, nor for
    /// the details, about which there is nothing to say.
    pub fn differ_noticeably(&self, other: &Self) -> bool {
        let differ = |a: f64, b: f64, least: f64| (a - b).abs() > least.max(a.max(b) * 0.1);
        let grams = self.grams().into_iter().zip(other.grams());
        differ(self.kcal, other.kcal, 5.0) || grams.into_iter().any(|(a, b)| differ(a, b, 1.0))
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
            details: self.details.rounded(),
        }
    }

    /// Are they the same, as far as both are known? Old ones have no details.
    pub fn agree_with(&self, other: &Self) -> bool {
        self.kcal == other.kcal
            && self.grams() == other.grams()
            && self.details.agree_with(other.details, |a, b, _| a == b)
    }
}

impl Item {
    pub fn checked(name: &str, grams: f64, raw: &RawValues) -> Result<Self, String> {
        Ok(Self {
            name: checked_name(name)?,
            values: Values::checked(raw, grams)?,
            grams: tenths(grams).max(0.1),
            unit: Unit::G,
            source: None,
            code: None,
            added: false,
        })
    }

    /// Which unit each of `new` items had when it was one of `old` ones, for
    /// those that come without a unit. `None` for one that was not there.
    /// Renamed items count as well.
    pub fn units_among(old: &[Self], new: &[(&Self, Option<Unit>)]) -> Vec<Option<Unit>> {
        type Rule = fn(&Item, &Item, bool) -> bool;
        // From the surest one; every old item is one new item at most.
        let rules: [Rule; 6] = [
            |new, old, _| new.code.is_some() && new.code == old.code,
            |new, old, same_place| same_place && new.name == old.name,
            |new, old, _| new.name == old.name && new.is_same_food_as(old),
            |new, old, _| new.name == old.name,
            |new, old, _| new.is_same_food_as(old),
            |new, old, same_place| {
                same_place && new.grams == old.grams && share_a_word(&new.name, &old.name)
            },
        ];
        let mut units = vec![None; new.len()];
        let mut left: Vec<_> = old.iter().enumerate().collect();
        for rule in rules {
            for (at, (item, said)) in new.iter().enumerate() {
                if units[at].is_some() {
                    continue;
                }
                let found = left.iter().position(|(place, old)| {
                    said.is_none_or(|unit| unit == old.unit) && rule(item, old, *place == at)
                });
                units[at] = found.map(|found| left.remove(found).1.unit);
            }
        }
        // One of two that were one before.
        for (unit, (item, _)) in units.iter_mut().zip(new) {
            let named = || old.iter().find(|old| old.name == item.name);
            *unit = unit.or_else(|| named().map(|old| old.unit));
        }
        units
    }

    /// The same food among `old` ones, whatever its amount. Of more such the one
    /// in the same `place`.
    fn as_it_was<'a>(&self, old: &'a [Self], place: usize) -> Option<&'a Self> {
        old.get(place)
            .into_iter()
            .chain(old)
            .find(|old| old.name == self.name && old.unit == self.unit && self.is_surely_as(old))
    }

    /// Without a source takes over the one of the same food in `old`; `place` is
    /// that of this one among the new.
    pub fn inherit_source(&mut self, old: &[Self], place: usize) {
        let same = self.as_it_was(old, place).filter(|_| self.source.is_none());
        if let Some(same) = same {
            (self.source, self.code) = (same.source, same.code.clone());
        }
    }

    /// Takes over details that are unknown here and known of the same food in
    /// `old`: for the one who was not asked about them.
    pub fn inherit_details(&mut self, old: &[Self], place: usize) {
        if let Some(known) = self.known_details(old, place) {
            self.values.details = self.values.details.or(known);
        }
    }

    /// The same, but only what the page that `said` them left out.
    pub fn inherit_unsaid(&mut self, said: Said, old: &[Self], place: usize) {
        if let Some(known) = self.known_details(old, place) {
            self.values.details = said.with_unsaid(self.values.details, known);
        }
    }

    /// What this much of the same food in `old` has of them.
    fn known_details(&self, old: &[Self], place: usize) -> Option<Details> {
        let same = self.as_it_was(old, place).filter(|same| same.grams > 0.0)?;
        let known = same.values.details.times(self.grams / same.grams);
        let known = known.possible(self.values.carbs, self.values.fat, self.grams);
        Some(known.rounded())
    }

    pub fn per_100(&self) -> Result<Values, String> {
        Values::checked(&self.in_100(), 100.0)
    }

    /// Not rounded, so that this much of them is the same again.
    pub fn per_100_exactly(&self) -> Values {
        Values::from(&self.in_100())
    }

    fn in_100(&self) -> RawValues {
        // `of_grams` divides by a hundred.
        self.values.of_grams(10_000.0 / self.grams)
    }

    /// `better` values in 100 g, offered for this when it was `old`: what
    /// somebody has changed since besides fat and energy stays as it is here.
    pub fn with_changes_since(&self, old: &Self, better: &Values) -> Values {
        let (near, now) = (self.near(old), self.per_100_exactly());
        let pick = |of: fn(&Values) -> f64| {
            let is_same = near(of(&self.values), of(&old.values), 0.1);
            of(if is_same { better } else { &now })
        };
        let (carbs, fat) = (pick(|values| values.carbs), better.fat);
        let details = self.values.details;
        let details = details.changes_in(old.values.details, now.details, better.details, &near);
        Values {
            protein: pick(|values| values.protein),
            carbs,
            fiber: pick(|values| values.fiber),
            details: details.possible(carbs, fat, 100.0),
            ..*better
        }
    }

    /// Is `a` in this as much in a gram as `b` in `other`? Either may have been
    /// multiplied and rounded, to `unit`.
    fn near(&self, other: &Self) -> impl Fn(f64, f64, f64) -> bool + use<> {
        let times = self.grams / other.grams;
        move |a, b, unit| {
            // The last digit of both, and a little for that of the weight.
            let rounding = unit * (times + 1.0) + b * times * 0.02;
            (a - b * times).abs() <= rounding + 1e-9
        }
    }

    /// Do both have as much fat in a gram, whatever else is in them?
    pub fn is_as_fat_as(&self, other: &Self) -> bool {
        let near = self.near(other);
        near(self.values.fat, other.values.fat, 0.1)
            && near(self.values.fat_high, other.values.fat_high, 0.1)
    }

    /// Do both have as much energy in a gram?
    pub fn is_as_rich_as(&self, other: &Self) -> bool {
        self.near(other)(self.values.kcal, other.values.kcal, 1.0)
    }

    /// Do both have the same values in a gram?
    pub fn is_same_food_as(&self, other: &Self) -> bool {
        let near = self.near(other);
        let grams = self.values.grams().into_iter().zip(other.values.grams());
        self.is_as_rich_as(other)
            && grams.into_iter().all(|(a, b)| near(a, b, 0.1))
            && self.values.details.agree_with(other.values.details, &near)
    }

    /// Is it only another amount of `other`, as anybody counts it from the
    /// rounded values? Much closer than `is_same_food_as`: only what was counted
    /// is rounded, so that values written by hand are not taken for it.
    pub fn is_multiple_of(&self, other: &Self) -> bool {
        if self.grams == 0.0 || other.grams == 0.0 {
            return false;
        }
        let times = self.grams / other.grams;
        let weighed = 0.05 / self.grams.min(other.grams);
        let near = |a: f64, b: f64, unit: f64| {
            let rounding = unit / 2.0 + b * times * weighed;
            (a - b * times).abs() <= rounding + 1e-9
        };
        let grams = self.values.grams().into_iter().zip(other.values.grams());
        near(self.values.kcal, other.values.kcal, 1.0)
            && grams.into_iter().all(|(a, b)| near(a, b, 0.1))
            && self.values.details.agree_with(other.values.details, near)
    }

    /// The same when `other` is what the values must be from: a crumb of it
    /// has no fat either way.
    pub fn is_surely_as(&self, other: &Self) -> bool {
        let tells = other.grams >= TELLING_GRAMS || self.grams <= other.grams;
        tells && self.is_same_food_as(other)
    }

    /// The same food, `portion` times as much of it.
    pub fn times(&self, portion: f64) -> Result<Self, String> {
        // Not a gram of rounding is lost when nothing changes.
        if portion == 1.0 {
            return Ok(self.clone());
        }
        let values = self.values.times(portion).of_grams(100.0);
        let more = Self::checked(&self.name, self.grams * portion, &values)?;
        Ok(Self {
            unit: self.unit,
            source: self.source,
            code: self.code.clone(),
            added: self.added,
            ..more
        })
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
            details: self.details + other.details,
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
            details: Details::UNKNOWN.into(),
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
    fn a_portion_is_the_same_food_and_a_correction_is_not() {
        let item = |grams: f64, values: &RawValues| {
            Item::checked("rohlík", grams, values).expect("an item")
        };
        let bun = item(43.0, &raw(125.0, 3.9, 24.6, 1.0));
        for times in [0.1, 0.33, 0.5, 1.5, 7.0] {
            let portion = bun.times(times).expect("a portion");
            assert!(portion.is_same_food_as(&bun), "{portion:?}");
            assert!(bun.is_same_food_as(&portion), "{portion:?}");
        }
        let fatter = item(43.0, &raw(125.0, 3.9, 24.6, 2.0));
        assert!(!fatter.is_same_food_as(&bun));
        assert!(!item(86.0, &raw(125.0, 3.9, 24.6, 1.0)).is_same_food_as(&bun));
        assert_eq!(bun.per_100().expect("values").kcal, 291.0);
    }

    #[test]
    fn small_differences_are_not_told() {
        let values = |kcal, fat| Values::checked(&raw(kcal, 0.0, 0.0, fat), 100.0).expect("values");
        let base = values(200.0, 10.0);
        assert!(!base.differ_noticeably(&values(215.0, 10.9)));
        assert!(base.differ_noticeably(&values(230.0, 10.0)));
        assert!(base.differ_noticeably(&values(200.0, 11.5)));
        assert!(!values(3.0, 0.0).differ_noticeably(&values(7.0, 0.9)));
    }

    #[test]
    fn scales_from_a_hundred_grams() {
        let per_100 = Values::checked(&raw(200.0, 10.0, 20.0, 5.0), 100.0).expect("values");
        let portion = Values::checked(&per_100.of_grams(250.0), 250.0).expect("values");
        assert_eq!((portion.kcal, portion.fat), (500.0, 12.5));
    }

    #[test]
    fn a_crumb_does_not_tell_what_food_it_was() {
        let item = |grams: f64, fat: f64| {
            let values = raw(grams * 3.3, grams * 0.15, 0.0, fat);
            Item::checked("klobása", grams, &values).expect("an item")
        };
        let (crumb, sausage) = (item(0.5, 0.2), item(200.0, 60.0));
        assert!(!sausage.is_surely_as(&crumb));
        assert!(!item(200.0, 0.0).is_surely_as(&crumb));
        assert!(crumb.is_surely_as(&sausage), "a crumb of it");
        assert!(item(100.0, 30.0).is_surely_as(&item(20.0, 6.0)));
        assert!(!item(5000.0, 1400.0).is_surely_as(&item(20.0, 6.0)));
    }

    #[test]
    fn units_stay_with_their_items() {
        let item = |name: &str, grams: f64, kcal: f64| {
            Item::checked(name, grams, &raw(kcal, 0.0, 0.0, 0.0)).expect("an item")
        };
        let ml = |item: Item| Item {
            unit: Unit::Ml,
            ..item
        };
        let old = [
            item("mléko", 200.0, 100.0),
            ml(item("mléko", 200.0, 90.0)),
            ml(item("smetana", 50.0, 103.0)),
        ];
        let units = |new: &[Item]| {
            let new: Vec<_> = new.iter().map(|item| (item, None)).collect();
            Item::units_among(&old, &new)
        };
        let [milk, drink, cream] = old.clone().map(|item| Item {
            unit: Unit::G,
            ..item
        });
        let (g, millilitres) = (Some(Unit::G), Some(Unit::Ml));
        let as_it_was = [milk.clone(), drink.clone(), cream.clone()];
        assert_eq!(units(&as_it_was), [g, millilitres, millilitres]);
        // In another order, the values tell which milk it is.
        let turned = [cream.clone(), drink.clone(), milk.clone()];
        assert_eq!(units(&turned), [millilitres, millilitres, g]);
        // Renamed, also with another amount or other values.
        let renamed = [
            milk.clone(),
            drink.clone(),
            item("smetana do kávy", 100.0, 206.0),
        ];
        assert_eq!(units(&renamed)[2], millilitres);
        let sweet = item("sladká smetana", 50.0, 170.0);
        let renamed = [milk.clone(), drink.clone(), sweet];
        assert_eq!(units(&renamed)[2], millilitres);
        // Another food of the same weight in its place.
        let other = [milk.clone(), drink.clone(), item("rohlík", 50.0, 145.0)];
        assert_eq!(units(&other)[2], None);
        // By its code wherever it is.
        let code: Option<Barcode> = "4006381333931".parse().ok();
        let with_code = |item: Item| Item {
            code: code.clone(),
            ..item
        };
        let coded = [milk.clone(), with_code(old[2].clone())];
        let new = with_code(item("něco", 70.0, 1.0));
        assert_eq!(Item::units_among(&coded, &[(&new, None)]), [millilitres]);
        // Something new.
        let new = [milk, drink, item("rohlík", 43.0, 125.0)];
        assert_eq!(units(&new)[2], None);
        // The place counts more than what the page says of another one.
        let new = item("mléko", 200.0, 90.0);
        let said = Item::units_among(&old, &[(&new, Some(Unit::Ml)), (&new, None)]);
        assert_eq!(said[1], millilitres);
    }
}
