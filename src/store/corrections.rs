//! Values that the user corrected, to be offered when the same food is
//! estimated again.

use rusqlite::{OptionalExtension, params};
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

/// Proposals that still make sense when `old` items became `new`.
pub(super) fn still_valid(
    mut proposals: Vec<Proposal>,
    old: &[Item],
    new: &[Item],
) -> Vec<Proposal> {
    proposals.retain(|proposal| {
        let place = proposal.position;
        let pair = old.get(place).zip(new.get(place));
        pair.is_some_and(|(old, new)| {
            (&old.name, old.unit) == (&new.name, new.unit) && new.is_same_food_as(old)
        })
    });
    proposals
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
            let mut foods = foods.iter().filter(|food| food.unit == item.unit);
            let same = foods.clone().find(|food| name_key(&food.name) == exact);
            let near = || foods.find(|food| food_key(&food.name) == key);
            let food = same.or_else(near);
            let known = match food {
                Some(food) => Some((Source::Food, food.name.clone(), food.per_100)),
                None => self
                    .corrected(user, &exact, &key)?
                    .map(|known| (Source::Correction, item.name.clone(), known.per_100)),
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
            let better = proposal.item(items);
            if better.is_some_and(|better| better.values.differ_noticeably(&item.values)) {
                proposals.push(proposal);
            }
        }
        Ok(proposals)
    }

    /// The one of this very name, or else the latest of a similar one.
    fn corrected(&self, user: i64, exact: &str, key: &str) -> Result<Option<Remembered>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT per_100 FROM correction WHERE user_id = ?1 AND food_key = ?2
                 ORDER BY name_key = ?3 DESC, id DESC LIMIT 1",
            )?
            .query_row(params![user, key, exact], |row| {
                Ok(row.get::<_, Json<_>>(0)?.0)
            })
            .optional()?)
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
}
