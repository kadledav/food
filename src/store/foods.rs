//! Own foods, with values in 100 g.

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::{Json, VALUES, read_values};
use crate::error::AppError;
use crate::estimate::Label;
use crate::nutrition::{Flags, Item, RawValues, Values, checked_name};

/// More would only slow the list down.
const MAX_FOODS: i64 = 2000;

#[derive(Debug, Serialize)]
pub struct Food {
    pub id: i64,
    pub revision: i64,
    pub name: String,
    pub per_100: Values,
    pub flags: Option<Flags>,
}

/// A food as the user gives it.
#[derive(Debug, Deserialize)]
pub struct NewFood {
    pub name: String,
    /// In 100 g.
    pub per_100: RawValues,
    pub flags: Option<Flags>,
}

/// The columns that `read_food` reads.
const FOOD: &str = "id, revision, name, kcal, protein, carbs, fat, fat_high, fiber, flags";

impl Food {
    pub fn portion(&self, grams: f64) -> Result<Item, AppError> {
        Item::checked(&self.name, grams, &self.per_100.of_grams(grams)).map_err(AppError::Invalid)
    }
}

fn read_food(row: &Row<'_>) -> rusqlite::Result<Food> {
    Ok(Food {
        id: row.get(0)?,
        revision: row.get(1)?,
        name: row.get(2)?,
        per_100: read_values(row, 3)?,
        flags: row.get::<_, Json<_>>(9)?.0,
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

    /// To be run atomically.
    pub fn add_food(&self, user: i64, food: &NewFood) -> Result<Food, AppError> {
        let (name, values) = checked(food)?;
        self.insert_food(user, &name, &values, food.flags.as_ref())
    }

    /// A product from its package. One with the same name is replaced, only
    /// its flags stay.
    pub(super) fn save_label(&self, user: i64, label: &Label) -> Result<Food, AppError> {
        let replaced: Option<Json<Option<Flags>>> = self
            .db
            .query_row(
                "DELETE FROM food WHERE user_id = ?1 AND name_key = ?2 RETURNING flags",
                params![user, label.name.to_lowercase()],
                |row| row.get(0),
            )
            .optional()?;
        let flags = replaced.and_then(|Json(flags)| flags);
        self.insert_food(user, &label.name, &label.per_100, flags.as_ref())
    }

    fn insert_food(
        &self,
        user: i64,
        name: &str,
        values: &Values,
        flags: Option<&Flags>,
    ) -> Result<Food, AppError> {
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
                    "INSERT INTO food (user_id, name, name_key, {VALUES}, flags)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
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
                    Json(flags)
                ],
            )
            .map_err(name_taken)?;
        self.food(user, self.db.last_insert_rowid())
    }

    /// Entries keep the values they were written with.
    pub fn change_food(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        food: &NewFood,
    ) -> Result<Food, AppError> {
        let (name, values) = checked(food)?;
        let changed = self
            .db
            .execute(
                "UPDATE food SET revision = revision + 1, name = ?4, name_key = ?5, kcal = ?6,
                    protein = ?7, carbs = ?8, fat = ?9, fat_high = ?10, fiber = ?11,
                    flags = ?12
                 WHERE id = ?1 AND user_id = ?2 AND revision = ?3",
                params![
                    id,
                    user,
                    revision,
                    name,
                    name.to_lowercase(),
                    values.kcal,
                    values.protein,
                    values.carbs,
                    values.fat,
                    values.fat_high,
                    values.fiber,
                    Json(&food.flags)
                ],
            )
            .map_err(name_taken)?;
        let food = self.food(user, id)?;
        if changed == 0 {
            return Err(AppError::stale());
        }
        Ok(food)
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
