//! Food cooked at once and eaten several times: what a portion of it has, what
//! 100 g of it has, and which ingredient makes it fat. A meal that is no
//! recipe is one portion.

use serde::Serialize;

use crate::nutrition::{Item, MAX_GRAMS, Values, tenths, total};
use crate::text::food_key;

const MAX_PORTIONS: f64 = 100.0;
/// Of a whole pot.
const MAX_COOKED_GRAMS: f64 = 20_000.0;
/// How many portions one entry may be.
const MAX_EATEN: f64 = 20.0;
/// Less fat in what is eaten is not worth changing a recipe for.
const LITTLE_FAT: f64 = 1.0;

/// What came out of the pot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Yield {
    pub portions: u32,
    /// What all of the finished food weighs. Only somebody with a scale knows:
    /// water boils away, and rice soaks it up.
    pub cooked_grams: Option<f64>,
}

/// How much of it is eaten, as the user says it.
#[derive(Debug, Clone, Copy)]
pub enum Amount {
    Portions(f64),
    /// Of the finished food.
    Grams(f64),
}

/// The same in both ways, as far as they are known.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Part {
    pub portion: f64,
    pub grams: Option<f64>,
    /// Of the whole pot.
    #[serde(skip)]
    share: f64,
}

/// What brings the most fat into some of the food, and what the same share of
/// the pot would have with less of it.
#[derive(Debug, PartialEq)]
pub struct Lighter {
    pub name: String,
    /// The same ingredient may be there more than once.
    pub positions: Vec<usize>,
    pub fat: f64,
    pub fat_high: f64,
    pub half: Values,
    pub without: Values,
}

/// How many times something is eaten, rounded so that a part by weight is
/// still nearly exact. The error is a Czech sentence, like all that follow.
pub fn checked_portion(portion: f64) -> Result<f64, String> {
    let portion = (portion * 10_000.0).round() / 10_000.0;
    // NaN is in no range.
    if (0.0001..=MAX_EATEN).contains(&portion) {
        Ok(portion)
    } else {
        Err(format!("Porce musí být větší než 0 a nejvýš {MAX_EATEN}."))
    }
}

/// What a share of a pot has: the same as the sum of its items, which are
/// rounded one by one.
fn sum_of_shares<'a>(shares: impl Iterator<Item = (&'a Item, f64)>) -> Values {
    let parts = shares.map(|(item, share)| item.values.times(share));
    parts.sum::<Values>().rounded()
}

impl Yield {
    /// Of `items` for so many portions.
    pub fn checked(
        portions: f64,
        cooked_grams: Option<f64>,
        items: &[Item],
    ) -> Result<Self, String> {
        Ok(Self {
            portions: Self::checked_portions(portions)?,
            cooked_grams: cooked_grams
                .map(|grams| Self::checked_cooked(grams, items))
                .transpose()?,
        })
    }

    pub fn checked_portions(portions: f64) -> Result<u32, String> {
        if (1.0..=MAX_PORTIONS).contains(&portions) && portions.fract() == 0.0 {
            Ok(portions as u32)
        } else {
            Err(format!(
                "Počet porcí musí být celé číslo od 1 do {MAX_PORTIONS}."
            ))
        }
    }

    pub fn checked_cooked(grams: f64, items: &[Item]) -> Result<f64, String> {
        if !(1.0..=MAX_COOKED_GRAMS).contains(&grams) {
            return Err(format!(
                "Hotové jídlo musí vážit 1 až {MAX_COOKED_GRAMS} g."
            ));
        }
        let grams = tenths(grams);
        if total(items).fit_in(grams) {
            Ok(grams)
        } else {
            Err(
                "Hotové jídlo nemůže vážit míň, než kolik je v něm živin. Zkontroluj hmotnost."
                    .to_owned(),
            )
        }
    }

    pub fn per_portion(&self, items: &[Item]) -> Values {
        let share = 1.0 / f64::from(self.portions);
        sum_of_shares(items.iter().map(|item| (item, share)))
    }

    /// Of the finished food; `None` when nobody knows what it weighs.
    pub fn per_100(&self, items: &[Item]) -> Option<Values> {
        let cooked = self.cooked_grams?;
        Some(total(items).times(100.0 / cooked))
    }

    pub fn part(&self, amount: Amount) -> Result<Part, String> {
        let portions = f64::from(self.portions);
        match amount {
            Amount::Portions(portion) => {
                let portion = checked_portion(portion)?;
                let share = portion / portions;
                Ok(Part {
                    portion,
                    grams: self.cooked_grams.map(|cooked| tenths(cooked * share)),
                    share,
                })
            }
            Amount::Grams(grams) => {
                let cooked = self
                    .cooked_grams
                    .ok_or("Hotové jídlo není zvážené, na gramy ho zapsat nejde. Zadej porce.")?;
                if !(1.0..=MAX_GRAMS).contains(&grams) {
                    return Err(format!("Množství musí být 1 až {MAX_GRAMS} g."));
                }
                let grams = tenths(grams);
                let share = grams / cooked;
                Ok(Part {
                    portion: checked_portion(share * portions)?,
                    grams: Some(grams),
                    share,
                })
            }
        }
    }

    /// How many grams one entry may be at most.
    pub fn most_grams(&self) -> Option<f64> {
        let portion = self.cooked_grams? / f64::from(self.portions);
        Some((portion * MAX_EATEN).min(MAX_GRAMS))
    }

    /// The upper estimate of the fat in so many grams of the finished food;
    /// `None` when nobody knows what it weighs.
    pub fn fat_by_grams(&self, items: &[Item]) -> Option<impl Fn(f64) -> f64> {
        let cooked = self.cooked_grams?;
        Some(move |grams: f64| {
            sum_of_shares(items.iter().map(|item| (item, grams / cooked))).fat_high
        })
    }
}

impl Amount {
    /// One portion when nobody says how much.
    pub fn new(portion: Option<f64>, grams: Option<f64>) -> Result<Self, String> {
        match (portion, grams) {
            (Some(_), Some(_)) => Err("Zadej buď porce, nebo gramy.".to_owned()),
            (None, Some(grams)) => Ok(Self::Grams(grams)),
            (portion, None) => Ok(Self::Portions(portion.unwrap_or(1.0))),
        }
    }
}

impl Part {
    /// Of food that is no recipe.
    pub fn of_one_portion(portion: f64) -> Result<Self, String> {
        let whole = Yield {
            portions: 1,
            cooked_grams: None,
        };
        whole.part(Amount::Portions(portion))
    }

    /// What is eaten of `items`.
    pub fn of(&self, items: &[Item]) -> Result<Vec<Item>, String> {
        items.iter().map(|item| item.times(self.share)).collect()
    }

    /// `None` when nothing in it is worth leaving out.
    pub fn lighter(&self, items: &[Item]) -> Option<Lighter> {
        // Nearly the same names are one ingredient.
        let mut kinds: Vec<(String, Vec<usize>)> = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let key = Some(food_key(&item.name)).filter(|key| !key.is_empty());
            let key = key.unwrap_or_else(|| item.name.clone());
            match kinds.iter_mut().find(|(known, _)| *known == key) {
                Some((_, positions)) => positions.push(position),
                None => kinds.push((key, vec![position])),
            }
        }
        if kinds.len() < 2 {
            return None;
        }
        let kinds = kinds.into_iter().map(|(_, positions)| {
            let its = positions.iter().filter_map(|at| items.get(*at));
            (sum_of_shares(its.map(|item| (item, self.share))), positions)
        });
        // Of the same fat the first one.
        let (fattest, positions) = kinds.reduce(|most, one| {
            let by_fat = one.0.fat_high.total_cmp(&most.0.fat_high);
            let order = by_fat.then(one.0.fat.total_cmp(&most.0.fat));
            if order.is_gt() { one } else { most }
        })?;
        if fattest.fat_high <= LITTLE_FAT {
            return None;
        }
        let with = |much: f64| {
            sum_of_shares(items.iter().enumerate().map(|(position, item)| {
                let is_it = positions.contains(&position);
                (item, self.share * if is_it { much } else { 1.0 })
            }))
        };
        Some(Lighter {
            name: items.get(*positions.first()?)?.name.clone(),
            fat: fattest.fat,
            fat_high: fattest.fat_high,
            half: with(0.5),
            without: with(0.0),
            positions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::details::Details;
    use crate::nutrition::RawValues;

    fn item(name: &str, grams: f64, kcal: f64, fat: f64, fat_high: f64) -> Item {
        let values = RawValues {
            kcal,
            protein: 0.0,
            carbs: 0.0,
            fat,
            fat_high: Some(fat_high),
            fiber: 0.0,
            details: Details::UNKNOWN.into(),
        };
        Item::checked(name, grams, &values).expect("an item")
    }

    fn pot() -> Vec<Item> {
        vec![
            item("kuřecí prsa", 300.0, 330.0, 5.4, 9.0),
            item("olej", 20.0, 180.0, 20.0, 21.0),
            item("rýže", 200.0, 700.0, 1.2, 1.6),
        ]
    }

    fn cooked(portions: u32, cooked_grams: Option<f64>) -> Yield {
        Yield {
            portions,
            cooked_grams,
        }
    }

    #[test]
    fn what_is_told_of_a_portion_is_what_is_written() {
        // Of thirteen portions nothing comes out in tenths.
        for portions in [1, 3, 4, 7, 13] {
            let food = cooked(portions, Some(1111.0));
            let written = |amount| {
                let part = food.part(amount).expect("a part");
                total(&part.of(&pot()).expect("items"))
            };
            assert_eq!(food.per_portion(&pot()), written(Amount::Portions(1.0)));
            let fat = food.fat_by_grams(&pot()).map(|fat| {
                let grams = [1.0, 123.4, 400.0, 1111.0];
                grams.map(|grams| (fat(grams), written(Amount::Grams(grams)).fat_high))
            });
            for (told, written) in fat.expect("a weight") {
                assert_eq!(told, written);
            }
        }
    }

    #[test]
    fn water_changes_the_weight_and_never_the_values() {
        let (thick, thin) = (cooked(4, Some(800.0)), cooked(4, Some(1600.0)));
        assert_eq!(thick.per_portion(&pot()), thin.per_portion(&pot()));
        let fat = |food: Yield| food.per_100(&pot()).map(|values| values.fat_high);
        assert_eq!((fat(thick), fat(thin)), (Some(4.0), Some(2.0)));
        assert_eq!(fat(cooked(4, None)), None);
        for (food, grams) in [(thick, 800.0), (thin, 1600.0)] {
            let all = food.part(Amount::Grams(grams)).expect("a part");
            assert_eq!((all.portion, all.of(&pot())), (4.0, Ok(pot())));
        }
    }

    #[test]
    fn amounts_have_limits_and_grams_need_a_weight() {
        let weighed = cooked(4, Some(1400.0));
        let part = weighed.part(Amount::Grams(100.0)).expect("a part");
        assert_eq!((part.portion, part.grams), (0.2857, Some(100.0)));
        let part = weighed.part(Amount::Portions(1.5)).expect("a part");
        assert_eq!(part.grams, Some(525.0));
        for wrong in [
            Amount::Portions(0.0),
            Amount::Portions(-1.0),
            Amount::Portions(20.1),
            Amount::Portions(f64::NAN),
            Amount::Grams(0.5),
            Amount::Grams(5001.0),
            Amount::Grams(f64::INFINITY),
        ] {
            assert!(weighed.part(wrong).is_err(), "{wrong:?}");
        }
        // More portions than anybody eats.
        let crumbs = cooked(100, Some(200.0));
        assert!(crumbs.part(Amount::Grams(100.0)).is_err());
        assert!(cooked(4, None).part(Amount::Grams(100.0)).is_err());
        assert!(Amount::new(Some(1.0), Some(100.0)).is_err());
    }

    #[test]
    fn a_pot_has_whole_portions_and_weighs_more_than_what_is_in_it() {
        for wrong in [0.0, 2.5, 101.0, -4.0, f64::NAN] {
            assert!(Yield::checked(wrong, None, &pot()).is_err(), "{wrong}");
        }
        for wrong in [0.0, 20_001.0, f64::NAN, 20.0] {
            assert!(Yield::checked(4.0, Some(wrong), &pot()).is_err(), "{wrong}");
        }
        // Heavier than an item may be, and lighter than the raw ingredients.
        for (grams, stored) in [(12_000.0, 12_000.0), (400.04, 400.0)] {
            let food = Yield::checked(4.0, Some(grams), &pot());
            assert_eq!(food, Ok(cooked(4, Some(stored))));
        }
    }

    #[test]
    fn finds_what_brings_the_fat() {
        let quarter = cooked(4, None).part(Amount::Portions(1.0));
        let quarter = quarter.expect("a part");
        let lighter = quarter.lighter(&pot()).expect("oil");
        assert_eq!(
            (lighter.name.as_str(), &lighter.positions[..]),
            ("olej", &[1][..])
        );
        assert_eq!((lighter.fat, lighter.fat_high), (5.0, 5.3));
        assert_eq!((lighter.half.fat, lighter.without.fat), (4.2, 1.7));
        assert_eq!((lighter.half.kcal, lighter.without.kcal), (281.0, 258.0));

        // The same butter twice is more than the cheese.
        let twice = [
            item("máslo", 20.0, 150.0, 16.0, 17.0),
            item("sýr", 80.0, 280.0, 22.0, 24.0),
            item("Máslo", 10.0, 75.0, 8.0, 8.5),
        ];
        let lighter = quarter.lighter(&twice).expect("butter");
        assert_eq!(lighter.positions, [0, 2]);
        assert_eq!(lighter.without.fat_high, 6.0);

        let lean = [
            item("rýže", 200.0, 700.0, 1.2, 1.6),
            item("mrkev", 200.0, 70.0, 0.4, 0.4),
        ];
        assert_eq!(quarter.lighter(&lean), None);
        assert_eq!(quarter.lighter(&pot()[1..2]), None, "nothing else is in it");
    }
}
