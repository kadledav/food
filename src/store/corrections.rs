//! Values that the user corrected, to be offered when the same food is
//! estimated again.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::Json;
use super::name_key;
use crate::added_fat::is_called_so;
use crate::error::AppError;
use crate::nutrition::{Item, Origin, Unit, Values};
use crate::text::food_key;

/// Of one user. The oldest make room for new ones.
const MAX_CORRECTIONS: i64 = 500;
/// So much protein, carbs and fiber is in 100 g of a food only when it is dry:
/// pasta, rice, legumes and flour have 75 to 90 g, bread and jam about 60 g.
const DRY_GRAMS: f64 = 65.0;
/// How many times less of it is there in one with water. Cooked pasta, rice and
/// legumes have 2 to 3 times less, two kinds of a dry food differ by a fifth.
const WATERED_TIMES: f64 = 1.5;

#[derive(Debug, Serialize)]
pub struct Correction {
    pub id: i64,
    pub name: String,
    pub per_100: Values,
}

/// How a correction is stored.
#[derive(Debug, Serialize, Deserialize)]
struct Remembered {
    #[serde(flatten)]
    per_100: Values,
    /// Or did the user correct only the energy, and the fat is the estimated
    /// one? Older versions did not say: rather yes, so that none is lost.
    #[serde(default = "yes")]
    is_fat_corrected: bool,
}

impl Remembered {
    /// What of it is better than an estimate, in 100 g.
    fn better_for(&self, item: &Item) -> Values {
        if self.is_fat_corrected {
            return self.per_100;
        }
        // The rest was estimated too, and this estimate is about this food.
        Values {
            kcal: self.per_100.kcal,
            ..item.per_100_exactly()
        }
    }
}

fn yes() -> bool {
    true
}

/// Better values for one item of an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    /// Of the item in its entry.
    pub position: usize,
    source: Source,
    /// What the item would be called.
    name: String,
    per_100: Values,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// An own food.
    Food,
    Correction,
}

/// A proposal as the pages show it.
#[derive(Debug, Serialize)]
pub struct ProposalView {
    position: usize,
    source: Source,
    item: Item,
}

impl Proposal {
    /// `None` when it makes no sense any more.
    pub fn view(&self, items: &[Item]) -> Option<ProposalView> {
        Some(ProposalView {
            position: self.position,
            source: self.source,
            item: self.item(items)?,
        })
    }

    /// Is there anything to offer?
    fn is_better(&self, items: &[Item]) -> bool {
        let pair = self.item(items).zip(items.get(self.position));
        pair.is_some_and(|(better, item)| better.values.differ_noticeably(&item.values))
    }

    /// The item as it would be, with the weight it has now.
    pub fn item(&self, items: &[Item]) -> Option<Item> {
        let Item { grams, unit, .. } = *items.get(self.position)?;
        let item = Item::checked(&self.name, grams, &self.per_100.of_grams(grams)).ok()?;
        Some(Item {
            unit,
            source: (self.source == Source::Food).then_some(Origin::OwnFood),
            ..item
        })
    }
}

/// Proposals that still make sense when `old` items became `new`. Who changes
/// neither the fat nor the energy has not answered them; what was put right
/// besides them stays right in a proposal too, only an own food is whole.
pub(super) fn still_valid(
    mut proposals: Vec<Proposal>,
    old: &[Item],
    new: &[Item],
) -> Vec<Proposal> {
    proposals.retain_mut(|proposal| {
        let place = proposal.position;
        let Some((old, item)) = old.get(place).zip(new.get(place)) else {
            return false;
        };
        if (&old.name, old.unit) != (&item.name, item.unit)
            || !item.is_as_fat_as(old)
            || !item.is_as_rich_as(old)
        {
            return false;
        }
        let per_100 = match proposal.source {
            Source::Food => proposal.per_100,
            Source::Correction => item.with_changes_since(old, &proposal.per_100),
        };
        if per_100 == proposal.per_100 {
            return true;
        }
        proposal.per_100 = per_100;
        proposal.is_better(new)
    });
    proposals
}

/// Is one of the two, in 100 g, the dry food and the other one the same with the
/// water that it was cooked in? A weight of one with values of the other is wrong
/// by that water. The energy does not tell: a fat yogurt has twice as much of it
/// as one without fat, as dry pasta has against cooked. So the fat is left out.
fn is_only_one_dry(one: &Values, other: &Values) -> bool {
    let [less, more] = {
        let rest = [one, other].map(|of| of.protein + of.carbs + of.fiber);
        [rest[0].min(rest[1]), rest[0].max(rest[1])]
    };
    more >= DRY_GRAMS && more >= less * WATERED_TIMES
}

impl Store {
    pub fn corrections(&self, user: i64) -> Result<Vec<Correction>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT id, name, per_100 FROM correction WHERE user_id = ?1 ORDER BY name_key",
            )?
            .query_map([user], |row| {
                Ok(Correction {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    per_100: row.get::<_, Json<_>>(2)?.0,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub fn remove_correction(&self, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            "DELETE FROM correction WHERE id = ?1 AND user_id = ?2",
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    /// Remembers items whose fat or energy, not only their amount, the user
    /// changed. Who changes only the energy does not say that the fat is right:
    /// one that was corrected before stays, with the new energy.
    pub(super) fn remember_corrections(
        &self,
        user: i64,
        old: &[Item],
        new: &[Item],
    ) -> Result<(), AppError> {
        for item in new {
            let key = food_key(&item.name);
            let same = |old: &&Item| food_key(&old.name) == key;
            let before: Vec<_> = old.iter().filter(same).collect();
            // With two of the same name nobody knows which one it was: the
            // other one may be new and this one as it was.
            // Remembered values are for 100 g.
            if key.is_empty()
                || is_called_so(&item.name)
                || item.unit != Unit::G
                || new.iter().filter(same).count() > 1
                || before.is_empty()
                || before
                    .iter()
                    .any(|old| item.is_as_fat_as(old) && item.is_as_rich_as(old))
            {
                continue;
            }
            let Ok(per_100) = item.per_100() else {
                continue;
            };
            let mut new = Remembered {
                per_100,
                is_fat_corrected: !before.iter().any(|old| item.is_as_fat_as(old)),
            };
            if !new.is_fat_corrected {
                let known = self.corrected(user, &name_key(&item.name), &key)?;
                if let Some(known) = known.filter(|known| known.is_fat_corrected) {
                    new = known;
                    new.per_100.kcal = per_100.kcal;
                }
            }
            self.remember_correction(user, &item.name, &key, &new)?;
        }
        self.db.execute(
            "DELETE FROM correction WHERE user_id = ?1 AND id <= (
                SELECT id FROM correction WHERE user_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
            [user, MAX_CORRECTIONS],
        )?;
        Ok(())
    }

    fn remember_correction(
        &self,
        user: i64,
        name: &str,
        key: &str,
        remembered: &Remembered,
    ) -> Result<(), AppError> {
        // Always a new id: the smallest one is the oldest.
        self.db.execute(
            "INSERT OR REPLACE INTO correction (user_id, name, name_key, food_key, per_100)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user, name, name_key(name), key, Json(remembered)],
        )?;
        Ok(())
    }

    /// What is known better about estimated items: from own foods, then from
    /// earlier corrections.
    pub(super) fn proposals_for(
        &self,
        user: i64,
        items: &[Item],
    ) -> Result<Vec<Proposal>, AppError> {
        let foods = self.foods(user)?;
        let mut proposals = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let key = food_key(&item.name);
            if key.is_empty() {
                continue;
            }
            // The very name says more than a similar one.
            let exact = name_key(&item.name);
            let present = item.per_100_exactly();
            let is_like = |per_100: &Values| !is_only_one_dry(per_100, &present);
            let mut foods = foods
                .iter()
                .filter(|food| food.unit == item.unit && is_like(&food.per_100));
            let same = foods.clone().find(|food| name_key(&food.name) == exact);
            let near = || foods.find(|food| food_key(&food.name) == key);
            let food = same.or_else(near);
            let known = match food {
                Some(food) => Some((Source::Food, food.name.clone(), food.per_100)),
                None => {
                    let known = self.corrected(user, &exact, &key)?;
                    let known = known.filter(|known| is_like(&known.per_100));
                    known.map(|known| {
                        (
                            Source::Correction,
                            item.name.clone(),
                            known.better_for(item),
                        )
                    })
                }
            };
            let Some((source, name, per_100)) = known else {
                continue;
            };
            let proposal = Proposal {
                position,
                source,
                name,
                per_100,
            };
            if proposal.is_better(items) {
                proposals.push(proposal);
            }
        }
        Ok(proposals)
    }

    /// The one of this very name, or else the latest of a similar one. A fat
    /// that somebody corrected goes before one that nobody did.
    fn corrected(&self, user: i64, exact: &str, key: &str) -> Result<Option<Remembered>, AppError> {
        let mut known = self
            .db
            .prepare_cached(
                "SELECT per_100 FROM correction WHERE user_id = ?1 AND food_key = ?2
                 ORDER BY name_key = ?3 DESC, id DESC",
            )?
            .query_map(params![user, key, exact], |row| {
                Ok(row.get::<_, Json<Remembered>>(0)?.0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let best = known.iter().position(|known| known.is_fat_corrected);
        let best = best.unwrap_or(0);
        Ok((best < known.len()).then(|| known.swap_remove(best)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposal_keeps_the_unit_and_goes_with_it() {
        let values = Values {
            kcal: 40.0,
            carbs: 10.0,
            ..Values::default()
        };
        let item = |unit| {
            let item = Item::checked("limonáda", 200.0, &values.of_grams(200.0));
            Item {
                unit,
                ..item.expect("an item")
            }
        };
        let proposal = Proposal {
            position: 0,
            source: Source::Food,
            name: "Limonáda".to_owned(),
            per_100: values,
        };
        let [g, ml] = [Unit::G, Unit::Ml].map(item);
        let better = proposal.item(std::slice::from_ref(&ml)).expect("an item");
        assert_eq!((better.unit, better.grams), (Unit::Ml, 200.0));
        let valid = |old: &Item, new: &Item| {
            let (old, new) = (std::slice::from_ref(old), std::slice::from_ref(new));
            still_valid(vec![proposal.clone()], old, new).len()
        };
        assert_eq!((valid(&ml, &ml), valid(&g, &ml)), (1, 0));
    }

    /// Grams of protein, carbs, fat and fiber in 100 g.
    type Grams = [f64; 4];

    fn of([protein, carbs, fat, fiber]: Grams) -> Values {
        Values {
            protein,
            carbs,
            fat,
            fiber,
            ..Values::default()
        }
    }

    #[test]
    fn only_one_of_the_dry_and_the_cooked_food_has_its_water() {
        const PAIRS: [(&str, Grams, Grams); 6] = [
            ("pasta", [13.0, 74.7, 1.5, 3.2], [5.8, 30.9, 0.9, 1.8]),
            ("firm pasta", [13.0, 74.7, 1.5, 3.2], [6.6, 36.0, 1.0, 2.0]),
            ("rice", [7.1, 80.0, 0.7, 1.3], [2.7, 28.2, 0.3, 0.4]),
            ("lentils", [24.6, 52.7, 1.1, 10.7], [9.0, 12.2, 0.4, 7.9]),
            ("beans", [21.0, 40.0, 1.5, 15.0], [8.7, 15.0, 0.5, 7.0]),
            ("soup powder", [9.0, 58.0, 12.0, 4.0], [0.7, 4.6, 1.0, 0.3]),
        ];
        for (name, dry, cooked) in PAIRS {
            let (dry, cooked) = (of(dry), of(cooked));
            assert!(is_only_one_dry(&dry, &cooked), "{name}");
            assert!(is_only_one_dry(&cooked, &dry), "{name}");
        }
    }

    #[test]
    fn a_fatter_or_a_leaner_one_is_the_same_food() {
        const PAIRS: [(&str, Grams, Grams); 8] = [
            ("yogurt", [4.3, 5.6, 0.0, 0.0], [5.0, 4.0, 10.0, 0.0]),
            ("cream", [3.0, 4.0, 12.0, 0.0], [2.2, 3.1, 33.0, 0.0]),
            ("butter", [0.7, 0.7, 82.0, 0.0], [2.0, 1.5, 39.0, 0.0]),
            ("mayonnaise", [1.0, 1.5, 78.0, 0.0], [0.7, 9.0, 27.0, 0.0]),
            ("lemonade", [0.0, 10.0, 0.0, 0.0], [0.0, 0.1, 0.0, 0.0]),
            ("jam", [0.4, 60.0, 0.1, 1.0], [0.5, 30.0, 0.1, 1.5]),
            ("bread", [8.0, 49.0, 1.5, 4.0], [10.0, 65.0, 2.0, 15.0]),
            ("dry pasta", [13.0, 74.7, 1.5, 3.2], [14.0, 64.0, 2.5, 9.0]),
        ];
        for (name, one, other) in PAIRS {
            let (one, other) = (of(one), of(other));
            assert!(!is_only_one_dry(&one, &other), "{name}");
            assert!(!is_only_one_dry(&other, &one), "{name}");
        }
    }
}
