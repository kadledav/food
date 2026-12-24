//! Oil, butter or a dressing that the user adds to a meal, because the estimate
//! does not know about it. It is an item of its own, over what is there, so
//! that one tap adds it, changes it and takes it back.

use serde::{Deserialize, Serialize};

use crate::details::Details;
use crate::nutrition::{Item, Unit, Values, tenths};

const NAME: &str = "tuk navíc";
/// In one portion; more is a mistake.
const MAX_GRAMS: f64 = 100.0;
const KCAL_IN_GRAM: f64 = 9.0;
/// In a gram, as olive oil has. Others have from 7 % to a half, which nobody
/// asks about: that would be one more tap.
const SATURATED: f64 = 0.14;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AddedFat {
    /// In one whole portion of the entry, more than 0.
    grams: f64,
}

/// As the pages show it.
#[derive(Debug, Serialize)]
pub struct AddedFatView {
    /// Of its item.
    position: usize,
    /// What the user said, of one whole portion.
    grams: f64,
}

/// As a page sends it with the rest of an entry: what the user has seen there.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SeenFat {
    /// In one whole portion.
    grams: f64,
}

impl SeenFat {
    pub fn checked(self) -> Result<Option<AddedFat>, String> {
        AddedFat::new(self.grams)
    }
}

impl AddedFat {
    /// `None` when there is none.
    pub fn new(grams: f64) -> Result<Option<Self>, String> {
        if !(0.0..=MAX_GRAMS).contains(&grams) {
            return Err(format!("Tuku navíc může být 0 až {MAX_GRAMS} g."));
        }
        Ok((grams > 0.0).then_some(Self { grams }))
    }

    /// How much of it is in so many portions. The user knows it, so the upper
    /// estimate is the same.
    pub fn item(&self, portion: f64) -> Item {
        let fat = self.grams * portion;
        let values = Values {
            kcal: fat * KCAL_IN_GRAM,
            fat,
            fat_high: fat,
            details: Details {
                saturated_fat: Some(fat * SATURATED).into(),
                ..Details::default()
            },
            ..Values::default()
        };
        Item {
            name: NAME.to_owned(),
            grams: tenths(fat),
            values: values.rounded(),
            unit: Unit::G,
            source: None,
            code: None,
            added: true,
        }
    }

    pub fn view(&self, position: usize) -> AddedFatView {
        AddedFatView {
            position,
            grams: self.grams,
        }
    }

    /// Finds it among the items of a corrected meal, where the model has it as
    /// an ingredient. The meal had `portion` and is one whole portion now.
    /// Without it among them the correction took it away; one that is not
    /// clearly this fat any more stays an item as any other.
    pub fn corrected(self, portion: f64, items: Vec<Item>) -> (Vec<Item>, Option<Self>) {
        let mut found = (0..)
            .zip(&items)
            .filter(|(_, item)| is_called_so(&item.name));
        let (Some((position, item)), None) = (found.next(), found.next()) else {
            return (items, None);
        };
        let now = if item.values.agree_with(&self.item(portion).values) {
            // The model got a rounded number.
            Some(Self {
                grams: self.grams * portion,
            })
        } else {
            let of = item.values;
            let is_certain = of.fat == of.fat_high && of.protein + of.carbs == 0.0;
            let said = Self::new(of.fat).ok().flatten();
            said.filter(|_| is_certain)
        };
        let now = now.filter(|now| now.grams <= MAX_GRAMS);
        let mut items = items;
        if now.is_some() {
            items.remove(position);
        }
        (items, now)
    }
}

/// Did a correction bring fat of its own although this one stayed? Who has
/// added a spoon and then wrote that it was made on butter has it there twice.
/// So much new fat as a half of this one is enough: butter is not all fat. More
/// of what was there already is another amount of the meal, not this fat again.
pub fn is_twice(before: &[Item], now: &[Item]) -> bool {
    let is_there = |items: &[Item]| items.iter().any(|item| item.added);
    let rest = |items: &[Item]| -> f64 {
        let others = items.iter().filter(|item| !item.added);
        others.map(|item| item.values.fat).sum()
    };
    let mut known: Vec<&str> = before.iter().map(|item| item.name.as_str()).collect();
    let brings_item = now.iter().filter(|item| !item.added).any(|item| {
        let place = known.iter().position(|name| *name == item.name);
        place.map(|place| known.swap_remove(place)).is_none()
    });
    let added = now.iter().find(|item| item.added);
    is_there(before)
        && brings_item
        && added.is_some_and(|added| rest(now) - rest(before) >= added.values.fat / 2.0)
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

/// Where it is an ingredient as any other: in a meal of the user's own, a
/// recipe, or for the model. A crumb of a small portion, with 0 g, is none.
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

    fn fat(grams: f64) -> AddedFat {
        let fat = AddedFat::new(grams).expect("a possible amount");
        fat.expect("some fat")
    }

    #[test]
    fn it_is_possible_food_of_so_much_fat() {
        for grams in [1.0, 4.5, 13.5, 27.0, 100.0] {
            let item = fat(grams).item(1.0);
            assert!(item.values.fit_in(item.grams), "{item:?}");
            assert!(item.per_100().is_ok(), "{item:?}");
        }
        let half = fat(27.0).item(0.5);
        assert_eq!((half.grams, half.values.kcal), (13.5, 122.0));
        assert_eq!((half.values.fat, half.values.fat_high), (13.5, 13.5));
        assert_eq!(AddedFat::new(0.0), Ok(None));
        for grams in [-0.1, 100.1, f64::NAN] {
            assert!(AddedFat::new(grams).is_err(), "{grams}");
        }
    }

    #[test]
    fn a_correction_keeps_it_changes_it_or_takes_it_away() {
        let spoon = fat(4.5);
        let rice = Item {
            name: "rýže".to_owned(),
            ..fat(1.0).item(1.0)
        };
        let correct = |portion, fats: &[Item]| {
            let mut items = vec![rice.clone()];
            items.extend(as_ingredients(fats.to_vec()));
            let (items, now) = spoon.corrected(portion, items);
            (items.len(), now)
        };
        // What was there for a third is one whole portion now.
        let third = correct(0.333, &[spoon.item(0.333)]);
        assert_eq!(third, (1, Some(fat(4.5 * 0.333))));
        assert_eq!(correct(1.0, &[fat(2.3).item(1.0)]), (1, Some(fat(2.3))));
        assert_eq!(correct(1.0, &[]), (1, None));

        // Nothing of what the model said is lost.
        let mut uncertain = spoon.item(1.0);
        uncertain.values.fat_high = 9.0;
        assert_eq!(correct(1.0, &[uncertain]), (2, None));
        let two = [spoon.item(1.0), fat(9.0).item(1.0)];
        assert_eq!(correct(1.0, &two), (3, None));
        let much = fat(60.0);
        let items = as_ingredients(vec![much.item(2.0)]);
        assert_eq!(much.corrected(2.0, items.clone()), (items, None));
    }

    #[test]
    fn elsewhere_it_is_an_ordinary_ingredient() {
        let spoon = fat(4.5);
        assert!(as_ingredients(vec![spoon.item(0.01)]).is_empty());
        assert!(others(&[spoon.item(1.0)]).is_empty());
        let kept = as_ingredients(vec![spoon.item(1.0)]);
        assert!(!kept[0].added && others(&kept) == kept);
    }
}
