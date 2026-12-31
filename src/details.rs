//! What a label says besides the values that are counted with: saturated fat,
//! sugars and salt. They are only shown. Often nobody knows them, and that is
//! never zero: a sum in which some are missing says how much there is at least.

use std::collections::BTreeSet;
use std::ops::Add;

use serde::{Deserialize, Deserializer, Serialize};

/// Labels round what is in 100 g so much that a part may be over its whole.
pub const ROUNDING: f64 = 0.5;

/// Grams of one of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// How much is known of.
    grams: f64,
    /// Is that all of it?
    whole: bool,
}

/// In grams.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written", into = "Written")]
pub struct Details {
    /// A part of the fat.
    pub saturated_fat: Part,
    /// A part of the carbohydrates.
    pub sugars: Part,
    pub salt: Part,
}

/// As somebody outside says them. Who says nothing about one may be a page from
/// before it was there; who says `null` knows that nobody knows it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(from = "Written")]
pub struct Said {
    saturated_fat: Option<Part>,
    sugars: Option<Part>,
    salt: Option<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Which {
    SaturatedFat,
    Sugars,
    Salt,
}

/// For JSON: `null` when nothing is known, missing when somebody older wrote it.
#[derive(Serialize, Deserialize)]
struct Written {
    #[serde(default, deserialize_with = "sent")]
    saturated_fat: Option<Option<f64>>,
    #[serde(default, deserialize_with = "sent")]
    sugars: Option<Option<f64>>,
    #[serde(default, deserialize_with = "sent")]
    salt: Option<Option<f64>>,
    /// Those of which there may be more.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    at_least: BTreeSet<Which>,
}

/// Also a `null` is there; without this it would be as if it were missing.
fn sent<'de, D: Deserializer<'de>>(value: D) -> Result<Option<Option<f64>>, D::Error> {
    Option::deserialize(value).map(Some)
}

impl Part {
    pub const UNKNOWN: Self = Self {
        grams: 0.0,
        whole: false,
    };
    const NONE: Self = Self {
        grams: 0.0,
        whole: true,
    };

    /// Of a sum: how much is known of it, and whether that is all.
    pub fn of_sum(grams: f64, whole: bool) -> Self {
        Self { grams, whole }
    }

    /// `None` also when only some of it is known.
    pub fn exactly(self) -> Option<f64> {
        self.whole.then_some(self.grams)
    }

    /// Does somebody know anything about it? "At least 0" says nothing.
    pub fn is_said(self) -> bool {
        self.at_least().is_some()
    }

    /// `None` when that would say nothing.
    fn at_least(self) -> Option<f64> {
        Some(self.grams).filter(|grams| self.whole || *grams > 0.0)
    }

    fn times(self, factor: f64) -> Self {
        Self {
            grams: self.grams * factor,
            ..self
        }
    }

    fn at_most(self, grams: f64) -> Self {
        Self {
            grams: self.grams.min(grams),
            ..self
        }
    }

    /// Is it more than food of so many grams can have, in `within`?
    fn is_over(self, within: f64, grams: f64) -> bool {
        let rounding = ROUNDING * f64::max(1.0, grams / 100.0);
        // NaN is in no range.
        !(0.0..=within.min(grams) + rounding).contains(&self.grams)
    }

    /// Does somebody know as much of it as `other` says, by `near`?
    fn is_still(self, other: Self, near: impl Fn(f64, f64) -> bool) -> bool {
        self.whole == other.whole && self.agrees_with(other, near)
    }

    fn agrees_with(self, other: Self, near: impl Fn(f64, f64) -> bool) -> bool {
        let both = self.exactly().zip(other.exactly());
        both.is_none_or(|(a, b)| near(a, b))
    }
}

impl From<Option<f64>> for Part {
    fn from(grams: Option<f64>) -> Self {
        grams.map_or(Self::UNKNOWN, |grams| Self::of_sum(grams, true))
    }
}

impl Add for Part {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            grams: self.grams + other.grams,
            whole: self.whole && other.whole,
        }
    }
}

/// Of no food: there is nothing that would be unknown.
impl Default for Details {
    fn default() -> Self {
        Self {
            saturated_fat: Part::NONE,
            sugars: Part::NONE,
            salt: Part::NONE,
        }
    }
}

impl Details {
    pub const UNKNOWN: Self = Self {
        saturated_fat: Part::UNKNOWN,
        sugars: Part::UNKNOWN,
        salt: Part::UNKNOWN,
    };

    /// Can `grams` of food with so many carbohydrates and so much fat have
    /// them? What is over only by rounding is put right. The error is a Czech
    /// sentence.
    pub fn checked(self, carbs: f64, fat: f64, grams: f64) -> Result<Self, String> {
        if [self.saturated_fat, self.sugars, self.salt]
            .iter()
            .any(|part| part.is_over(grams, grams))
        {
            return Err(
                "Nasycené tuky, cukry a sůl nesmí být záporné ani vážit víc než samo jídlo."
                    .to_owned(),
            );
        }
        if self.saturated_fat.is_over(fat, grams) {
            return Err("Nasycených tuků nemůže být víc než všech tuků.".to_owned());
        }
        if self.sugars.is_over(carbs, grams) {
            return Err("Cukrů nemůže být víc než všech sacharidů.".to_owned());
        }
        Ok(Self {
            saturated_fat: self.saturated_fat.at_most(fat),
            sugars: self.sugars.at_most(carbs),
            salt: self.salt.at_most(grams),
        })
    }

    /// The same for values that nobody can put right: what cannot be is
    /// unknown.
    pub fn possible(self, carbs: f64, fat: f64, grams: f64) -> Self {
        let possible = |part: Part, within: f64| {
            if part.is_over(within, grams) {
                Part::UNKNOWN
            } else {
                part.at_most(within)
            }
        };
        Self {
            saturated_fat: possible(self.saturated_fat, fat),
            sugars: possible(self.sugars, carbs),
            salt: possible(self.salt, grams),
        }
    }

    pub fn times(self, factor: f64) -> Self {
        Self {
            saturated_fat: self.saturated_fat.times(factor),
            sugars: self.sugars.times(factor),
            salt: self.salt.times(factor),
        }
    }

    /// Salt more finely than the rest, as on a label.
    pub fn rounded(self) -> Self {
        let to = |part: Part, parts: f64| Part {
            grams: (part.grams * parts).round() / parts,
            ..part
        };
        Self {
            saturated_fat: to(self.saturated_fat, 10.0),
            sugars: to(self.sugars, 10.0),
            salt: to(self.salt, 100.0),
        }
    }

    /// Is each that both know the same by `near`, which gets the two and the
    /// last digit they are rounded to?
    pub fn agree_with(self, other: Self, near: impl Fn(f64, f64, f64) -> bool) -> bool {
        let tenths = |a, b| near(a, b, 0.1);
        self.saturated_fat.agrees_with(other.saturated_fat, tenths)
            && self.sugars.agrees_with(other.sugars, tenths)
            && self.salt.agrees_with(other.salt, |a, b| near(a, b, 0.01))
    }

    /// `better` ones of what had `old` and has these now: each that was changed
    /// or made unknown since is as here. `now` are these in the measure of
    /// `better`, and `near` is as in `agree_with`.
    pub fn changes_in(
        self,
        old: Self,
        now: Self,
        better: Self,
        near: impl Fn(f64, f64, f64) -> bool,
    ) -> Self {
        let pick = |part: Part, old: Part, now: Part, better: Part, unit: f64| {
            if part.is_still(old, |a, b| near(a, b, unit)) {
                better
            } else {
                now
            }
        };
        Self {
            saturated_fat: pick(
                self.saturated_fat,
                old.saturated_fat,
                now.saturated_fat,
                better.saturated_fat,
                0.1,
            ),
            sugars: pick(self.sugars, old.sugars, now.sugars, better.sugars, 0.1),
            salt: pick(self.salt, old.salt, now.salt, better.salt, 0.01),
        }
    }

    /// Those that are unknown here as `other` has them.
    pub fn or(self, other: Self) -> Self {
        let or = |part: Part, other: Part| if part.whole { part } else { other };
        Self {
            saturated_fat: or(self.saturated_fat, other.saturated_fat),
            sugars: or(self.sugars, other.sugars),
            salt: or(self.salt, other.salt),
        }
    }
}

impl Add for Details {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            saturated_fat: self.saturated_fat + other.saturated_fat,
            sugars: self.sugars + other.sugars,
            salt: self.salt + other.salt,
        }
    }
}

impl Said {
    /// What it says nothing about is unknown.
    pub fn details(self) -> Details {
        Details {
            saturated_fat: self.saturated_fat.unwrap_or(Part::UNKNOWN),
            sugars: self.sugars.unwrap_or(Part::UNKNOWN),
            salt: self.salt.unwrap_or(Part::UNKNOWN),
        }
    }

    /// `details`, only what this says nothing about is as in `known`.
    pub fn with_unsaid(self, details: Details, known: Details) -> Details {
        let or = |said: Option<Part>, part, known| if said.is_some() { part } else { known };
        Details {
            saturated_fat: or(
                self.saturated_fat,
                details.saturated_fat,
                known.saturated_fat,
            ),
            sugars: or(self.sugars, details.sugars, known.sugars),
            salt: or(self.salt, details.salt, known.salt),
        }
    }
}

impl Said {
    /// What another amount of a food has when this was said with it: `item` as
    /// it was counted from what was said, `exact` as its food says it now, and
    /// `before` what it was only another amount of. The food is more exact,
    /// but it tells nothing that was unknown or that somebody said otherwise,
    /// and what it does not say any more was still eaten.
    pub fn of_another_amount(
        self,
        item: Details,
        before: Option<Details>,
        exact: Details,
    ) -> Details {
        let pick = |said: Option<Part>, item: Part, before: Option<Part>, exact: Part| {
            let was_known = before.is_none_or(|before| before.whole);
            match said {
                Some(said) if !said.whole => Part::UNKNOWN,
                Some(_) if !was_known => item,
                None if !was_known => Part::UNKNOWN,
                _ if !exact.whole => item,
                _ => exact,
            }
        };
        Details {
            saturated_fat: pick(
                self.saturated_fat,
                item.saturated_fat,
                before.map(|before| before.saturated_fat),
                exact.saturated_fat,
            ),
            sugars: pick(
                self.sugars,
                item.sugars,
                before.map(|before| before.sugars),
                exact.sugars,
            ),
            salt: pick(
                self.salt,
                item.salt,
                before.map(|before| before.salt),
                exact.salt,
            ),
        }
    }
}

impl From<Details> for Said {
    fn from(details: Details) -> Self {
        Self {
            saturated_fat: Some(details.saturated_fat),
            sugars: Some(details.sugars),
            salt: Some(details.salt),
        }
    }
}

impl From<Written> for Details {
    fn from(written: Written) -> Self {
        Said::from(written).details()
    }
}

impl From<Written> for Said {
    fn from(written: Written) -> Self {
        let part = |which: Which, grams: Option<Option<f64>>| {
            grams.map(|grams| Part {
                whole: grams.is_some() && !written.at_least.contains(&which),
                grams: grams.unwrap_or(0.0),
            })
        };
        Self {
            saturated_fat: part(Which::SaturatedFat, written.saturated_fat),
            sugars: part(Which::Sugars, written.sugars),
            salt: part(Which::Salt, written.salt),
        }
    }
}

impl From<Details> for Written {
    fn from(details: Details) -> Self {
        let parts = [
            (Which::SaturatedFat, details.saturated_fat),
            (Which::Sugars, details.sugars),
            (Which::Salt, details.salt),
        ];
        let partly = |(_, part): &(Which, Part)| !part.whole && part.at_least().is_some();
        Self {
            saturated_fat: Some(details.saturated_fat.at_least()),
            sugars: Some(details.sugars.at_least()),
            salt: Some(details.salt.at_least()),
            at_least: parts
                .into_iter()
                .filter(partly)
                .map(|part| part.0)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn details(saturated_fat: Option<f64>, sugars: Option<f64>, salt: Option<f64>) -> Details {
        Details {
            saturated_fat: saturated_fat.into(),
            sugars: sugars.into(),
            salt: salt.into(),
        }
    }

    #[test]
    fn a_sum_with_an_unknown_part_is_at_least_what_is_known() {
        let cheese = details(Some(9.0), Some(0.0), Some(0.62));
        let soup = details(None, None, Some(1.1));
        let sum = Details::default() + cheese + soup;
        let written = json!({"saturated_fat": 9.0, "sugars": null, "salt": 1.7200000000000002,
            "at_least": ["saturated_fat"]});
        // At least nothing is as much as unknown.
        assert_eq!(json!(sum), written);
        assert_eq!(sum.saturated_fat.exactly(), None);
        // Whatever the order.
        assert_eq!(json!(soup + cheese + Details::default()), written);
        let nothing = Details::default() + Details::UNKNOWN;
        let unknown = json!({"saturated_fat": null, "sugars": null, "salt": null});
        assert_eq!(json!(nothing), unknown);
        assert_eq!(json!(cheese + cheese)["salt"], 1.24);
        assert_eq!(json!(cheese).get("at_least"), None);
    }

    #[test]
    fn what_is_missing_is_unknown_and_not_zero() {
        let read = |json| serde_json::from_value::<Details>(json).expect("details");
        assert_eq!(read(json!({})), Details::UNKNOWN);
        assert_eq!(
            read(json!({"sugars": null, "salt": 0})),
            details(None, None, Some(0.0))
        );
        for sum in [
            details(Some(1.0), None, Some(0.0)) + Details::UNKNOWN,
            Details::default(),
        ] {
            assert_eq!(json!(read(json!(sum))), json!(sum));
        }
    }

    #[test]
    fn who_says_nothing_does_not_say_that_nobody_knows() {
        let said: Said = serde_json::from_value(json!({"sugars": null, "salt": 0.3})).expect("it");
        assert_eq!(said.details(), details(None, None, Some(0.3)));
        let known = details(Some(2.0), Some(3.0), Some(1.0));
        let all = said.with_unsaid(said.details(), known);
        assert_eq!(all, details(Some(2.0), None, Some(0.3)));
        let whole = Said::from(Details::UNKNOWN);
        assert_eq!(whole.with_unsaid(whole.details(), known), Details::UNKNOWN);
    }

    #[test]
    fn a_part_is_never_more_than_its_whole() {
        let check = |details: Details| details.checked(10.0, 5.0, 100.0);
        let rounded = check(details(Some(5.4), Some(10.5), Some(1.0))).expect("only rounding");
        assert_eq!(rounded, details(Some(5.0), Some(10.0), Some(1.0)));
        for impossible in [
            details(Some(5.6), None, None),
            details(None, Some(10.6), None),
            details(Some(-0.1), None, None),
            details(None, None, Some(-0.1)),
            details(None, None, Some(101.0)),
            details(None, Some(f64::NAN), None),
        ] {
            assert!(check(impossible).is_err(), "{impossible:?}");
            let possible = impossible.possible(10.0, 5.0, 100.0);
            assert_eq!(possible, Details::UNKNOWN);
        }
        // A large portion of a label that rounds.
        let bowl = details(Some(6.5), None, None).checked(50.0, 5.0, 400.0);
        assert_eq!(bowl, Ok(details(Some(5.0), None, None)));
    }
}
