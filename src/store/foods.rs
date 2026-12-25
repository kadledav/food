//! Own foods, with values in 100 g.

use std::collections::BTreeSet;

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::{Json, VALUES, Word, read_values};
use crate::barcode::Barcode;
use crate::error::AppError;
use crate::estimate::Label;
use crate::nutrition::{Flags, Item, Origin, RawValues, Unit, Values, checked_name};

/// More would only slow the list down.
const MAX_FOODS: i64 = 2000;
/// Of one food.
const MAX_CODES: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct Food {
    pub id: i64,
    pub revision: i64,
    pub name: String,
    /// In 100 of `unit`.
    pub per_100: Values,
    pub unit: Unit,
    /// Barcodes it is found by.
    pub codes: BTreeSet<Barcode>,
    pub flags: Option<Flags>,
}

/// A food as the user gives it.
#[derive(Debug, Deserialize)]
pub struct NewFood {
    pub name: String,
    /// In 100 of `unit`.
    /// A changed food without details keeps them while it is the same: neither
    /// its name nor its values are another.
    pub per_100: RawValues,
    /// Without it, and without `codes`, a changed food keeps what it has.
    pub unit: Option<Unit>,
    pub codes: Option<Vec<String>>,
    pub flags: Option<Flags>,
}

/// The columns that `read_food` reads.
const FOOD: &str = "id, revision, name, kcal, protein, carbs, fat, fat_high, fiber,
    saturated_fat, sugars, salt, flags, unit,
    (SELECT json_group_array(code) FROM food_code WHERE food_id = food.id)";

impl Food {
    /// So much of it, in its unit.
    pub fn portion(&self, amount: f64) -> Result<Item, AppError> {
        let item = Item::checked(&self.name, amount, &self.per_100.of_grams(amount));
        Ok(Item {
            unit: self.unit,
            source: Some(Origin::OwnFood),
            ..item.map_err(AppError::Invalid)?
        })
    }

    /// The same, found by a barcode.
    pub fn portion_by(&self, code: &Barcode, amount: f64) -> Result<Item, AppError> {
        Ok(Item {
            code: Some(code.clone()),
            ..self.portion(amount)?
        })
    }
}

fn read_food(row: &Row<'_>) -> rusqlite::Result<Food> {
    Ok(Food {
        id: row.get(0)?,
        revision: row.get(1)?,
        name: row.get(2)?,
        per_100: read_values(row, 3)?,
        flags: row.get::<_, Json<_>>(12)?.0,
        unit: row.get::<_, Word<_>>(13)?.0,
        codes: row.get::<_, Json<_>>(14)?.0,
    })
}

fn name_taken(error: rusqlite::Error) -> AppError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => {
            AppError::conflict("Potravinu s tímhle názvem už máš.")
        }
        _ => error.into(),
    }
}

fn checked(food: &NewFood) -> Result<(String, Values), AppError> {
    let name = checked_name(&food.name).map_err(AppError::Invalid)?;
    let values = Values::checked(&food.per_100, 100.0).map_err(AppError::Invalid)?;
    Ok((name, values))
}

/// Codes that can be remembered.
fn checked_codes<'a>(
    codes: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeSet<Barcode>, AppError> {
    let codes = codes.into_iter().map(|code| {
        let code: Barcode = code.parse().map_err(AppError::invalid)?;
        if code.is_of_one_piece() {
            return Err(AppError::invalid(
                "Tenhle kód vytiskl obchod jen pro tenhle kus, příště bude jiný. Ulož to bez něj.",
            ));
        }
        Ok(code)
    });
    let codes = codes.collect::<Result<BTreeSet<_>, _>>()?;
    if codes.len() > MAX_CODES {
        return Err(AppError::invalid(format!(
            "Potravina může mít nejvýš {MAX_CODES} čárových kódů."
        )));
    }
    Ok(codes)
}

impl Store {
    pub fn foods(&self, user: i64) -> Result<Vec<Food>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {FOOD} FROM food WHERE user_id = ?1
                 ORDER BY name_key"
            ))?
            .query_map([user], read_food)?
            .collect::<Result<_, _>>()?)
    }

    pub(super) fn food(&self, user: i64, id: i64) -> Result<Food, AppError> {
        self.db
            .prepare_cached(&format!(
                "SELECT {FOOD} FROM food WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_food)
            .optional()?
            .ok_or(AppError::NotFound)
    }

    pub(super) fn food_named(&self, user: i64, name: &str) -> Result<Option<Food>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {FOOD} FROM food WHERE user_id = ?1 AND name_key = ?2"
            ))?
            .query_row(params![user, name.to_lowercase()], read_food)
            .optional()?)
    }

    /// To be run atomically.
    pub fn add_food(&self, user: i64, food: &NewFood) -> Result<Food, AppError> {
        let (name, values) = checked(food)?;
        let codes = checked_codes(food.codes.iter().flatten().map(String::as_str))?;
        let unit = food.unit.unwrap_or_default();
        let id = self.insert_food(user, &name, &values, unit, food.flags.as_ref())?;
        self.set_codes(user, id, &codes)?;
        self.food(user, id)
    }

    /// A product from its package, with the code on it. One with the same name
    /// is replaced, only its flags and codes stay.
    pub(super) fn save_label(
        &self,
        user: i64,
        label: &Label,
        unit: Unit,
        code: Option<&str>,
    ) -> Result<Food, AppError> {
        let mut codes = checked_codes(code)?;
        let replaced = self.food_named(user, &label.name)?;
        let mut flags = None;
        if let Some(mut replaced) = replaced {
            self.remove_food(user, replaced.id)?;
            codes.append(&mut replaced.codes);
            flags = replaced.flags;
        }
        let id = self.insert_food(user, &label.name, &label.per_100, unit, flags.as_ref())?;
        self.set_codes(user, id, &codes)?;
        self.food(user, id)
    }

    /// Gives the food these codes and no others.
    fn set_codes(&self, user: i64, food: i64, codes: &BTreeSet<Barcode>) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM food_code WHERE food_id = ?1", [food])?;
        for code in codes {
            if let Some(other) = self.food_by_code(user, code)? {
                return Err(AppError::conflict(format!(
                    "Čárový kód {code} už má potravina {}. Uprav ji, nebo jí ho nejdřív odeber.",
                    other.name
                )));
            }
            self.db.execute(
                "INSERT INTO food_code (user_id, code, food_id) VALUES (?1, ?2, ?3)",
                params![user, code.as_str(), food],
            )?;
        }
        Ok(())
    }

    fn insert_food(
        &self,
        user: i64,
        name: &str,
        values: &Values,
        unit: Unit,
        flags: Option<&Flags>,
    ) -> Result<i64, AppError> {
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM food WHERE user_id = ?1",
            [user],
            |row| row.get(0),
        )?;
        if count >= MAX_FOODS {
            return Err(AppError::invalid("Vlastních potravin už je příliš mnoho."));
        }
        self.db
            .execute(
                &format!(
                    "INSERT INTO food (user_id, name, name_key, {VALUES}, flags, unit)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                        ?14)"
                ),
                params![
                    user,
                    name,
                    name.to_lowercase(),
                    values.kcal,
                    values.protein,
                    values.carbs,
                    values.fat,
                    values.fat_high,
                    values.fiber,
                    values.details.saturated_fat.exactly(),
                    values.details.sugars.exactly(),
                    values.details.salt.exactly(),
                    Json(flags),
                    Word(unit)
                ],
            )
            .map_err(name_taken)?;
        Ok(self.db.last_insert_rowid())
    }

    /// Entries keep the values they were written with. To be run atomically.
    pub fn change_food(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        food: &NewFood,
    ) -> Result<Food, AppError> {
        let stored = self.food(user, id)?;
        if stored.revision != revision {
            return Err(AppError::stale());
        }
        let (name, _) = checked(food)?;
        let unit = food.unit.unwrap_or(stored.unit);
        let hundred = Item::checked(&name, 100.0, &food.per_100).map_err(AppError::Invalid)?;
        let mut hundred = Item { unit, ..hundred };
        hundred.inherit_unsaid(food.per_100.details, &[stored.portion(100.0)?], 0);
        let values = hundred.values;
        self.db
            .execute(
                "UPDATE food SET revision = revision + 1, name = ?2, name_key = ?3, kcal = ?4,
                    protein = ?5, carbs = ?6, fat = ?7, fat_high = ?8, fiber = ?9,
                    saturated_fat = ?10, sugars = ?11, salt = ?12, flags = ?13, unit = ?14
                 WHERE id = ?1",
                params![
                    id,
                    name,
                    name.to_lowercase(),
                    values.kcal,
                    values.protein,
                    values.carbs,
                    values.fat,
                    values.fat_high,
                    values.fiber,
                    values.details.saturated_fat.exactly(),
                    values.details.sugars.exactly(),
                    values.details.salt.exactly(),
                    Json(&food.flags),
                    Word(unit)
                ],
            )
            .map_err(name_taken)?;
        if let Some(codes) = &food.codes {
            let codes = checked_codes(codes.iter().map(String::as_str))?;
            self.set_codes(user, id, &codes)?;
        }
        self.food(user, id)
    }

    pub fn remove_food(&self, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            "DELETE FROM food WHERE id = ?1 AND user_id = ?2",
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }
}
