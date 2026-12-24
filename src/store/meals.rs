//! Own meals: kept under a name with their own values, to be eaten again.

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::Serialize;

use super::Store;
use super::columns::Json;
use super::entries::{Content, When, checked_title};
use super::keys::{Made, key_taken};
use crate::error::AppError;
use crate::nutrition::{Flags, Item, Values, total};
use crate::text::tidy;

/// The list is sent as a whole.
const MAX_MEALS: i64 = 200;

#[derive(Debug, Serialize)]
pub struct OwnMeal {
    pub id: i64,
    pub revision: i64,
    pub title: String,
    pub flags: Option<Flags>,
    pub items: Vec<Item>,
    pub totals: Values,
}

/// The columns that `read_meal` reads.
const MEAL: &str = "id, revision, title, flags, items";

fn read_meal(row: &Row<'_>) -> rusqlite::Result<OwnMeal> {
    let items: Vec<Item> = row.get::<_, Json<_>>(4)?.0;
    Ok(OwnMeal {
        id: row.get(0)?,
        revision: row.get(1)?,
        title: row.get(2)?,
        flags: row.get::<_, Json<_>>(3)?.0,
        totals: total(&items),
        items,
    })
}

fn title_taken(error: rusqlite::Error) -> AppError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => {
            AppError::conflict("Jídlo s tímhle názvem už máš. Zvol jiný název.")
        }
        _ => error.into(),
    }
}

impl Store {
    pub fn meals(&self, user: i64) -> Result<Vec<OwnMeal>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {MEAL} FROM meal WHERE user_id = ?1 ORDER BY title_key"
            ))?
            .query_map([user], read_meal)?
            .collect::<Result<_, _>>()?)
    }

    fn meal(&self, user: i64, id: i64) -> Result<OwnMeal, AppError> {
        self.db
            .prepare_cached(&format!(
                "SELECT {MEAL} FROM meal WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_meal)
            .optional()?
            .ok_or(AppError::NotFound)
    }

    /// Keeps what an entry contains now, under its title or another one. To
    /// be run atomically, like all that follow.
    pub fn save_meal(
        &self,
        user: i64,
        key: &str,
        entry: i64,
        title: Option<&str>,
        now: i64,
    ) -> Result<OwnMeal, AppError> {
        match self.made_by(user, key)? {
            None => {}
            Some(Made::Meal(id)) => return self.meal(user, id),
            Some(_) => return Err(key_taken()),
        }
        let entry = self.entry(user, entry)?;
        if entry.items.is_empty() {
            return Err(AppError::invalid("Tenhle záznam ještě nemá hodnoty."));
        }
        let title = match title.filter(|title| !tidy(title).is_empty()) {
            Some(title) => checked_title(title, &entry.items)?,
            None => entry.title,
        };
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM meal WHERE user_id = ?1",
            [user],
            |row| row.get(0),
        )?;
        if count >= MAX_MEALS {
            return Err(AppError::invalid(format!(
                "Vlastních jídel může být nejvýš {MAX_MEALS}. Nejdřív nějaké smaž."
            )));
        }
        self.db
            .execute(
                "INSERT INTO meal (user_id, title, title_key, flags, items)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    user,
                    title,
                    title.to_lowercase(),
                    Json(&entry.flags),
                    Json(&entry.items)
                ],
            )
            .map_err(title_taken)?;
        let id = self.db.last_insert_rowid();
        self.remember_key(user, key, Made::Meal(id), now)?;
        self.meal(user, id)
    }

    /// Entries made from it stay as they are.
    pub fn change_meal(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        content: &Content,
    ) -> Result<OwnMeal, AppError> {
        let stored = self.meal(user, id)?;
        if stored.revision != revision {
            return Err(AppError::stale());
        }
        let new = self.checked_content(user, content, &stored.items)?;
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        self.db
            .execute(
                "UPDATE meal SET revision = revision + 1, title = ?2, title_key = ?3, flags = ?4,
                    items = ?5
                 WHERE id = ?1",
                params![
                    id,
                    new.title,
                    new.title.to_lowercase(),
                    Json(&new.flags),
                    Json(&new.items)
                ],
            )
            .map_err(title_taken)?;
        self.meal(user, id)
    }

    pub fn remove_meal(&self, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            "DELETE FROM meal WHERE id = ?1 AND user_id = ?2",
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    /// Writes `portion` times the meal to the diary and returns the entry.
    pub fn eat_meal(
        &self,
        user: i64,
        id: i64,
        key: &str,
        when: When,
        portion: Option<f64>,
        now: i64,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let meal = self.meal(user, id)?;
        let flags = meal.flags.as_ref();
        let entry = self.serve(user, when, &meal.title, flags, &meal.items, portion)?;
        self.remember_key(user, key, Made::Entry(entry), now)?;
        Ok(entry)
    }
}
