//! Fat used to prepare a meal, which no photo shows: oil, butter, a dressing.
//! It is an item of its own, so that the user can say how much it was.

use serde::{Deserialize, Serialize};

use crate::nutrition::{Item, Unit, Values, tenths};

const NAME: &str = "tuk z přípravy";
/// Less by the upper estimate is not worth an item.
const LEAST_GRAMS: f64 = 1.0;
/// In one portion; more is a mistake.
const MAX_GRAMS: f64 = 100.0;
const KCAL_IN_GRAM: f64 = 9.0;

/// How much fat it is, in grams.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range {
    fat: f64,
    /// Never less than `fat`.
    fat_high: f64,
}

/// All that is known about it, for one whole portion of the entry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AddedFat {
    estimate: Range,
    /// By the user.
    said: Option<f64>,
}

/// As the pages show it.
#[derive(Debug, Serialize)]
pub struct AddedFatView {
    /// Of its item.
    position: usize,
    /// This and `said` are of the present portion.
    estimate: Range,
    said: Option<f64>,
    /// What was said, of one whole portion.
    grams: Option<f64>,
}

impl Range {
    /// `None` when it makes no sense.
    pub fn new(fat: f64, fat_high: f64) -> Option<Self> {
        let possible = |grams: f64| grams.is_finite() && grams >= 0.0;
        (possible(fat) && possible(fat_high)).then(|| Self {
            fat: fat.min(MAX_GRAMS),
            fat_high: fat_high.max(fat).min(MAX_GRAMS),
        })
    }

    fn exactly(grams: f64) -> Self {
        Self {
            fat: grams,
            fat_high: grams,
        }
    }

    pub fn is_worth_an_item(&self) -> bool {
        self.fat_high >= LEAST_GRAMS
    }

    fn times(&self, portion: f64) -> Self {
        Self {
            fat: self.fat * portion,
            fat_high: self.fat_high * portion,
        }
    }

    fn rounded(&self) -> Self {
        Self {
            fat: tenths(self.fat),
            fat_high: tenths(self.fat_high),
        }
    }

    /// Nothing weighs less than its fat, so the weight is the upper estimate.
    pub fn item(&self) -> Item {
        let values = Values {
            kcal: self.fat * KCAL_IN_GRAM,
            fat: self.fat,
            fat_high: self.fat_high,
            ..Values::default()
        };
        Item {
            name: NAME.to_owned(),
            grams: tenths(self.fat_high),
            values: values.rounded(),
            unit: Unit::G,
            source: None,
            code: None,
            added: false,
        }
    }
}

impl AddedFat {
    /// `None` when there is next to none.
    pub fn estimated(estimate: Range) -> Option<Self> {
        estimate.is_worth_an_item().then_some(Self {
            estimate,
            said: None,
        })
    }

    /// The user knows how much it was, or with `None` does not any more.
    pub fn say(self, grams: Option<f64>) -> Result<Self, String> {
        if grams.is_some_and(|grams| !(0.0..=MAX_GRAMS).contains(&grams)) {
            return Err(format!("Tuku z přípravy může být 0 až {MAX_GRAMS} g."));
        }
        Ok(Self {
            said: grams,
            ..self
        })
    }

    /// How much of it is in so many portions, by who knows it best.
    pub fn amount(&self, portion: f64) -> Range {
        let amount = self.said.map_or(self.estimate, Range::exactly);
        amount.times(portion).rounded()
    }

    pub fn item(&self, portion: f64) -> Item {
        Item {
            added: true,
            ..self.amount(portion).item()
        }
    }

    pub fn view(&self, position: usize, portion: f64) -> AddedFatView {
        AddedFatView {
            position,
            estimate: self.estimate.times(portion).rounded(),
            said: self.said.map(|grams| tenths(grams * portion)),
            grams: self.said,
        }
    }

    /// After a correction of the meal, which had `portion` and is one whole
    /// portion now. `corrected` is `None` when the correction was not about it.
    pub fn corrected(self, portion: f64, corrected: Option<Range>) -> Self {
        let now = Self {
            estimate: self.estimate.times(portion),
            said: self.said.map(|grams| grams * portion),
        };
        match corrected {
            // The model may also copy what it got.
            Some(amount) if amount != self.amount(portion) => {
                if amount.fat == amount.fat_high || !amount.is_worth_an_item() {
                    // The estimate stays to go back to.
                    Self {
                        said: Some(amount.fat),
                        ..now
                    }
                } else {
                    Self {
                        estimate: amount,
                        said: None,
                    }
                }
            }
            _ => now,
        }
    }
}

/// Is it called as this fat? It is in every meal another amount of something
/// else, so nothing is to be learned from it for the next one.
pub fn is_called_so(name: &str) -> bool {
    name == NAME
}

/// Items without this one.
pub fn others(items: &[Item]) -> Vec<Item> {
    let others = items.iter().filter(|item| !item.added);
    others.cloned().collect()
}

/// For a meal or a recipe, where it is an ingredient as any other; none of it
/// is no ingredient.
pub fn as_ingredients(items: Vec<Item>) -> Vec<Item> {
    let items = items.into_iter();
    let items = items.filter(|item| !(item.added && item.grams == 0.0));
    let ordinary = items.map(|item| Item {
        added: false,
        ..item
    });
    ordinary.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estimate(fat: f64, fat_high: f64) -> AddedFat {
        let range = Range::new(fat, fat_high).expect("a range");
        AddedFat::estimated(range).expect("enough")
    }

    #[test]
    fn only_possible_amounts_are_read() {
        assert_eq!(Range::new(-1.0, 5.0), None);
        assert_eq!(Range::new(1.0, f64::NAN), None);
        assert_eq!(Range::new(f64::INFINITY, 5.0), None);
        assert_eq!(Range::new(6.0, 2.0), Range::new(6.0, 6.0));
        assert_eq!(Range::new(500.0, 900.0), Range::new(100.0, 100.0));
        let crumb = Range::new(0.3, 0.9).expect("a range");
        assert_eq!(AddedFat::estimated(crumb), None);
    }

    #[test]
    fn the_item_is_possible_food() {
        for fat in [
            estimate(6.0, 14.0),
            estimate(0.0, 5.0),
            estimate(100.0, 100.0),
        ] {
            let item = fat.item(1.0);
            assert!(item.values.fit_in(item.grams), "{item:?}");
            assert!(item.per_100().is_ok(), "{item:?}");
        }
        let item = estimate(6.0, 14.0).item(1.0);
        assert_eq!((item.grams, item.values.kcal), (14.0, 54.0));
    }

    #[test]
    fn what_is_said_replaces_the_estimate_and_can_be_taken_back() {
        let fat = estimate(6.0, 14.0);
        let spoon = fat.say(Some(4.5)).expect("a teaspoon");
        assert_eq!(spoon.amount(1.0), Range::exactly(4.5));
        assert_eq!(spoon.item(0.5).values.fat_high, 2.3);
        assert_eq!(spoon.view(0, 0.5).grams, Some(4.5));
        let none = spoon.say(Some(0.0)).expect("none").item(1.0);
        assert_eq!((none.grams, none.values), (0.0, Values::default()));
        assert_eq!(spoon.say(None), Ok(fat));
        for grams in [-0.1, 100.1, f64::NAN] {
            assert!(fat.say(Some(grams)).is_err(), "{grams}");
        }
    }

    #[test]
    fn a_correction_changes_it_only_when_it_is_about_it() {
        let spoon = estimate(6.0, 14.0).say(Some(4.5)).expect("a teaspoon");
        // What was there for two portions is one whole portion now.
        let kept = spoon.corrected(2.0, None);
        assert_eq!(kept.amount(1.0), Range::exactly(9.0));
        assert_eq!(kept.say(None).expect("back"), estimate(12.0, 28.0));
        // The model gets rounded numbers.
        assert_eq!(
            spoon.corrected(0.5, Some(Range::exactly(2.3))),
            spoon.corrected(0.5, None)
        );

        let dry = spoon.corrected(1.0, Range::new(0.0, 0.0));
        assert_eq!(dry.amount(1.0), Range::exactly(0.0));
        assert_eq!(dry.say(None).expect("back"), estimate(6.0, 14.0));
        let more = spoon.corrected(1.0, Range::new(10.0, 20.0));
        assert_eq!(more, estimate(10.0, 20.0));
    }

    #[test]
    fn elsewhere_it_is_an_ordinary_ingredient() {
        let fat = estimate(6.0, 14.0);
        let none = fat.say(Some(0.0)).expect("none").item(1.0);
        assert!(as_ingredients(vec![none]).is_empty());
        assert!(others(&[fat.item(1.0)]).is_empty());
        let kept = as_ingredients(vec![fat.item(1.0)]);
        assert!(!kept[0].added && others(&kept) == kept);
    }
}
