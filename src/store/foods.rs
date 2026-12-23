//! Own foods, with values in 100 g.

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::Serialize;

use super::Store;
use super::columns::{VALUES, read_values};
use crate::error::AppError;
use crate::estimate::Label;
use crate::nutrition::{Item, RawValues, Values, checked_name};

/// More would only slow the list down.
const MAX_FOODS: i64 = 2000;

#[derive(Debug, Serialize)]
pub struct Food {
    pub id: i64,
    pub revision: i64,
    pub name: String,
    pub per_100: Values,
}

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

fn checked(name: &str, per_100: &RawValues) -> Result<(String, Values), AppError> {
    let name = checked_name(name).map_err(AppError::Invalid)?;
    let values = Values::checked(per_100, 100.0).map_err(AppError::Invalid)?;
    Ok((name, values))
}

impl Store {
    pub fn foods(&self, user: i64) -> Result<Vec<Food>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT id, revision, name, {VALUES} FROM food WHERE user_id = ?1
                 ORDER BY name_key"
            ))?
            .query_map([user], read_food)?
            .collect::<Result<_, _>>()?)
    }

    pub(super) fn food(&self, user: i64, id: i64) -> Result<Food, AppError> {
        self.db
            .prepare_cached(&format!(
                "SELECT id, revision, name, {VALUES} FROM food WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_food)
            .optional()?
            .ok_or(AppError::NotFound)
    }

    /// To be run atomically.
    pub fn add_food(&self, user: i64, name: &str, per_100: &RawValues) -> Result<Food, AppError> {
        let (name, values) = checked(name, per_100)?;
        self.insert_food(user, &name, &values)
    }

    /// A product from its package; one with the same name is replaced.
    pub(super) fn save_label(&self, user: i64, label: &Label) -> Result<Food, AppError> {
        self.db.execute(
            "DELETE FROM food WHERE user_id = ?1 AND name_key = ?2",
            params![user, label.name.to_lowercase()],
        )?;
        self.insert_food(user, &label.name, &label.per_100)
    }

    fn insert_food(&self, user: i64, name: &str, values: &Values) -> Result<Food, AppError> {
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
                    "INSERT INTO food (user_id, name, name_key, {VALUES})
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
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
                    values.fiber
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
        name: &str,
        per_100: &RawValues,
    ) -> Result<Food, AppError> {
        let (name, values) = checked(name, per_100)?;
        let changed = self
            .db
            .execute(
                "UPDATE food SET revision = revision + 1, name = ?4, name_key = ?5, kcal = ?6,
                    protein = ?7, carbs = ?8, fat = ?9, fat_high = ?10, fiber = ?11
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
                    values.fiber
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
