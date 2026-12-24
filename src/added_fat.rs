//! Fat used to prepare a meal, which no photo shows: oil, butter, a dressing.
//! It is an item of its own, so that the user can say how much it was.

use serde::{Deserialize, Serialize};

use crate::nutrition::{Item, MAX_ITEMS, Unit, Values, tenths};

const NAME: &str = "tuk z přípravy";
/// Less by the upper estimate is not worth an item.
const LEAST_GRAMS: f64 = 1.0;
/// In one portion; more is a mistake.
const MAX_GRAMS: f64 = 100.0;
const KCAL_IN_GRAM: f64 = 9.0;
/// The same, with the rounding of small amounts and of butter, which is not
/// only fat.
const LEAST_KCAL_IN_GRAM: f64 = 8.0;
/// Protein or carbohydrates in what is left of butter without its fat.
const CRUMB_GRAMS: f64 = 0.5;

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

    fn is_worth_an_item(&self) -> bool {
        self.fat_high >= LEAST_GRAMS
    }

    fn kcal(&self) -> f64 {
        (self.fat * KCAL_IN_GRAM).round()
    }

    /// As much of it as `item` can have in it, at most `most` grams. What is
    /// left there must be possible too.
    fn possible_in(&self, item: &Item, most: f64) -> Self {
        let of = item.values;
        // Rounded down, not to be more than any of them.
        let down = |grams: f64| (grams * 10.0 + 1e-6).floor() / 10.0;
        let limits = [of.fat, of.kcal / LEAST_KCAL_IN_GRAM, most];
        let fat = down(limits.into_iter().fold(self.fat, f64::min));
        let high = self.fat_high.max(fat);
        let high = high.min(of.fat_high - of.fat + fat).min(most);
        Self {
            fat,
            fat_high: down(high).max(fat),
        }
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

/// Takes the fat used for preparing out of the items that have it in them,
/// and says how much it was. All of the fat is as much as before, and so is
/// the energy, unless an item has less than its fat gives. Weights stay what
/// they were said to be; oil that was only for preparing is no item any more.
/// When it is not worth an item, everything stays where it is.
pub fn taken_out(items: Vec<Item>, hidden: &[Option<Range>]) -> (Vec<Item>, Option<Range>) {
    let mut taken = Range::exactly(0.0);
    let mut others = Vec::with_capacity(items.len());
    for (at, item) in items.iter().enumerate() {
        let part = hidden.get(at).copied().flatten();
        let part = part.map(|part| part.possible_in(item, MAX_GRAMS - taken.fat_high));
        let Some(part) = part.filter(|part| part.fat_high > 0.0) else {
            others.push(item.clone());
            continue;
        };
        let more = Range {
            fat: tenths(taken.fat + part.fat),
            fat_high: tenths(taken.fat_high + part.fat_high),
        };
        // By the sums, so that their rounding does not add up.
        let kcal = more.kcal() - taken.kcal();
        taken = more;
        let mut rest = item.clone();
        rest.values.kcal = (rest.values.kcal - kcal).max(0.0);
        rest.values.fat = tenths(rest.values.fat - part.fat);
        rest.values.fat_high = tenths(rest.values.fat_high - part.fat_high);
        let Values { protein, carbs, .. } = rest.values;
        if rest.values.fat_high > 0.0 || protein + carbs > CRUMB_GRAMS {
            others.push(rest);
        }
    }
    let is_possible = !others.is_empty() && others.len() < MAX_ITEMS;
    match taken.is_worth_an_item() && is_possible {
        true => (others, Some(taken)),
        false => (items, None),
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
    use crate::nutrition::total;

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

    fn food(name: &str, grams: f64, kcal: f64, fat: f64, fat_high: f64) -> Item {
        let values = Values {
            kcal,
            protein: grams / 10.0,
            fat,
            fat_high,
            ..Values::default()
        };
        Item {
            name: name.to_owned(),
            grams,
            values,
            ..Range::exactly(0.0).item()
        }
    }

    /// The sums before and after, which must be the same.
    fn sums(items: &[Item], hidden: &[Option<Range>]) -> (Values, Values) {
        let (mut others, taken) = taken_out(items.to_vec(), hidden);
        let is_left = |item: &Item| {
            let Values { fat, fat_high, .. } = item.values;
            fat >= 0.0 && fat_high >= fat && item.values.kcal >= 0.0
        };
        assert!(others.iter().all(is_left), "{others:?}");
        assert!(others.len() < MAX_ITEMS || taken.is_none());
        others.extend(taken.map(|fat| fat.item()));
        (total(items), total(&others))
    }

    #[test]
    fn no_split_changes_the_sums() {
        let items = [
            food("řízek", 200.0, 520.0, 22.0, 32.0),
            food("brambory", 150.0, 247.0, 13.3, 19.7),
            food("citron", 10.0, 3.0, 0.0, 0.0),
            food("omáčka", 60.0, 290.0, 17.7, 25.1),
        ];
        let parts = [0.0, 0.04, 0.35, 1.0, 4.45, 8.0, 13.3, 40.0, 100.0];
        let mut splits = 0;
        for low in parts {
            for high in parts {
                for other in parts {
                    // Also more than there is, and an upper one below the
                    // likely one.
                    let hidden = [
                        Range::new(low, high),
                        None,
                        Range::new(high, low),
                        Range::new(other, low),
                    ];
                    let (before, after) = sums(&items, &hidden);
                    assert_eq!(before, after, "{hidden:?}");
                    splits += u32::from(taken_out(items.to_vec(), &hidden).1.is_some());
                }
            }
        }
        assert!(splits > 500, "{splits}");
    }

    #[test]
    fn what_is_taken_out_is_in_the_item_no_more() {
        let items = vec![
            food("kuře", 150.0, 246.0, 8.7, 18.0),
            food("rýže", 180.0, 235.0, 1.0, 2.0),
        ];
        let hidden = [Range::new(6.0, 14.0), None];
        let (others, taken) = taken_out(items.clone(), &hidden);
        assert_eq!(taken, Range::new(6.0, 14.0));
        let chicken = &others[0];
        assert_eq!((chicken.values.fat, chicken.values.fat_high), (2.7, 4.0));
        assert_eq!((chicken.values.kcal, chicken.grams), (192.0, 150.0));
        assert_eq!(others[1], items[1]);

        // Next to nothing is left where it is.
        let crumb = [Range::new(0.2, 0.9), None];
        assert_eq!(taken_out(items.clone(), &crumb), (items.clone(), None));
        assert_eq!(taken_out(items.clone(), &[]), (items, None));
    }

    #[test]
    fn oil_that_was_only_for_preparing_is_no_item_any_more() {
        let mut oil = food("olej", 10.0, 88.0, 10.0, 10.0);
        oil.values.protein = 0.0;
        let mut butter = food("máslo", 14.0, 104.0, 11.5, 11.6);
        butter.values.protein = 0.1;
        let rice = food("rýže", 180.0, 235.0, 1.0, 2.0);
        let all = Range::new(50.0, 50.0);
        let items = vec![oil.clone(), rice.clone(), butter];
        let (others, taken) = taken_out(items, &[all, None, all]);
        assert_eq!((others, taken), (vec![rice], Range::new(21.5, 21.6)));
        // A spoon of oil alone is the food.
        assert_eq!(taken_out(vec![oil.clone()], &[all]), (vec![oil], None));
        // There is no place for one more.
        let many = vec![food("rýže", 180.0, 235.0, 5.0, 9.0); MAX_ITEMS];
        let hidden = [Range::new(1.0, 2.0); MAX_ITEMS];
        assert_eq!(taken_out(many.clone(), &hidden), (many, None));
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
