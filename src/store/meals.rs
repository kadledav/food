//! Own meals: kept under a name with their own values, to be eaten again. One
//! for more portions is a recipe.

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::Json;
use super::entries::{Checked, Content, Portion, Served, When, checked_title};
use super::keys::{Made, key_taken};
use crate::added_fat::as_ingredients;
use crate::error::AppError;
use crate::nutrition::{Flags, Item, Values, total};
use crate::recipe::{Amount, Yield};
use crate::text::tidy;
use crate::unknown::Unknown;

/// The list is sent as a whole.
const MAX_MEALS: i64 = 200;

#[derive(Debug, Serialize)]
pub struct OwnMeal {
    pub id: i64,
    pub revision: i64,
    pub title: String,
    pub flags: Option<Flags>,
    /// All that went into the pot.
    pub items: Vec<Item>,
    /// In it besides the items, and in no sum.
    pub unknown: Unknown,
    pub totals: Values,
    #[serde(flatten)]
    pub food: Yield,
    pub per_portion: Values,
    pub per_100: Option<Values>,
}

/// What to keep as an own meal: an entry as it is now, or these items.
#[derive(Debug, Deserialize)]
pub struct NewMeal {
    entry_id: Option<i64>,
    items: Option<Vec<Portion>>,
    /// Only with items, like the next one. They are what the user made of it,
    /// so `unknown` must be said too: nobody can tell from them what is left.
    draft_id: Option<i64>,
    unknown: Option<Vec<String>>,
    title: Option<String>,
    flags: Option<Flags>,
    /// Without them it is one: a meal as it was eaten.
    portions: Option<f64>,
    cooked_grams: Option<f64>,
}

/// What a change says about the pot.
#[derive(Debug, Deserialize)]
pub struct YieldChange {
    /// As before when missing.
    portions: Option<f64>,
    #[serde(default)]
    cooked_grams: Cooked,
}

/// The weight of the finished food in a change.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(from = "Option<f64>")]
enum Cooked {
    /// The page did not say.
    #[default]
    Untold,
    Unknown,
    Grams(f64),
}

impl From<Option<f64>> for Cooked {
    fn from(grams: Option<f64>) -> Self {
        grams.map_or(Self::Unknown, Self::Grams)
    }
}

/// How much of a meal to eat.
#[derive(Debug, Deserialize)]
pub struct Helping {
    /// Of the meal that the page showed.
    revision: Option<i64>,
    portion: Option<f64>,
    /// Of the finished food, instead of portions.
    grams: Option<f64>,
}

/// The columns that `read_meal` reads.
const MEAL: &str = "id, revision, title, flags, items, unknown, portions, cooked_grams";

fn read_meal(row: &Row<'_>) -> rusqlite::Result<OwnMeal> {
    let items: Vec<Item> = row.get::<_, Json<_>>(4)?.0;
    let food = Yield {
        portions: row.get(6)?,
        cooked_grams: row.get(7)?,
    };
    Ok(OwnMeal {
        id: row.get(0)?,
        revision: row.get(1)?,
        title: row.get(2)?,
        flags: row.get::<_, Json<_>>(3)?.0,
        unknown: row.get::<_, Json<_>>(5)?.0,
        totals: total(&items),
        per_portion: food.per_portion(&items),
        per_100: food.per_100(&items),
        food,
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

    pub fn meal(&self, user: i64, id: i64) -> Result<OwnMeal, AppError> {
        self.db
            .prepare_cached(&format!(
                "SELECT {MEAL} FROM meal WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_meal)
            .optional()?
            .ok_or(AppError::NotFound)
    }

    /// Keeps an entry, a draft that the user confirmed, or anything else. To
    /// be run atomically, like all that follow.
    pub fn save_meal(
        &self,
        user: i64,
        key: &str,
        new: &NewMeal,
        now: i64,
    ) -> Result<OwnMeal, AppError> {
        match self.made_by(user, key)? {
            None => {}
            Some(Made::Meal(id)) => return self.meal(user, id),
            Some(_) => return Err(key_taken()),
        }
        let content = match (new.entry_id, &new.items) {
            (Some(entry), None) if new.draft_id.is_none() => {
                self.content_of_entry(user, entry, new)?
            }
            (None, Some(items)) => self.content_of_items(user, items, new)?,
            _ => return Err(AppError::invalid("Požadavek nemá správný tvar.")),
        };
        let portions = match new.portions {
            None if new.draft_id.is_some() => {
                return Err(AppError::invalid("Napiš, na kolik porcí recept je."));
            }
            portions => portions.unwrap_or(1.0),
        };
        let food = Yield::checked(portions, new.cooked_grams, &content.items);
        let food = food.map_err(AppError::Invalid)?;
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
                "INSERT INTO meal (user_id, title, title_key, flags, items, unknown, portions,
                    cooked_grams)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    user,
                    content.title,
                    content.title.to_lowercase(),
                    Json(&content.flags),
                    Json(&content.items),
                    Json(&content.unknown),
                    food.portions,
                    food.cooked_grams
                ],
            )
            .map_err(title_taken)?;
        let id = self.db.last_insert_rowid();
        if let Some(draft) = new.draft_id {
            self.draft_became(draft, id)?;
        }
        self.remember_key(user, key, Made::Meal(id), now)?;
        self.meal(user, id)
    }

    /// Under its title or another one.
    fn content_of_entry(&self, user: i64, id: i64, new: &NewMeal) -> Result<Checked, AppError> {
        let entry = self.entry(user, id)?;
        let items = as_ingredients(entry.items);
        if items.is_empty() {
            return Err(AppError::invalid("Tenhle záznam ještě nemá hodnoty."));
        }
        let title = match new.title.as_deref().filter(|title| !tidy(title).is_empty()) {
            Some(title) => checked_title(title, &items)?,
            None => entry.title,
        };
        Ok(Checked {
            title,
            portion: None,
            flags: entry.flags,
            unknown: entry.unknown,
            items,
        })
    }

    fn content_of_items(
        &self,
        user: i64,
        items: &[Portion],
        new: &NewMeal,
    ) -> Result<Checked, AppError> {
        if let Some(draft) = new.draft_id {
            self.check_draft_to_save(user, draft)?;
            // It may be another reading than the one that the page showed.
            if new.unknown.is_none() {
                return Err(AppError::invalid(
                    "Chybí, které suroviny jsou bez hodnot. Načti aplikaci znovu.",
                ));
            }
        }
        let content = Content {
            title: new.title.clone().unwrap_or_default(),
            flags: new.flags.clone(),
            portion: None,
            items: items.to_vec(),
            unknown: new.unknown.clone(),
            added_fat: None,
        };
        self.checked_meal(user, &content, &[], &Unknown::default())
    }

    fn checked_meal(
        &self,
        user: i64,
        content: &Content,
        old: &[Item],
        unknown: &Unknown,
    ) -> Result<Checked, AppError> {
        let new = self.checked_content(user, content, old, unknown)?;
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        Ok(new)
    }

    /// Entries made from it stay as they are.
    pub fn change_meal(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        content: &Content,
        change: &YieldChange,
    ) -> Result<OwnMeal, AppError> {
        let stored = self.meal_at(user, id, Some(revision))?;
        let new = self.checked_meal(user, content, &stored.items, &stored.unknown)?;
        let portions = change.portions.unwrap_or(stored.food.portions.into());
        let cooked = match change.cooked_grams {
            Cooked::Grams(grams) => Some(grams),
            Cooked::Unknown => None,
            // Made of something else it may weigh anything.
            Cooked::Untold => stored
                .food
                .cooked_grams
                .filter(|_| new.items == stored.items),
        };
        let food = Yield::checked(portions, cooked, &new.items).map_err(AppError::Invalid)?;
        self.db
            .execute(
                "UPDATE meal SET revision = revision + 1, title = ?2, title_key = ?3, flags = ?4,
                    items = ?5, unknown = ?6, portions = ?7, cooked_grams = ?8
                 WHERE id = ?1",
                params![
                    id,
                    new.title,
                    new.title.to_lowercase(),
                    Json(&new.flags),
                    Json(&new.items),
                    Json(&new.unknown),
                    food.portions,
                    food.cooked_grams
                ],
            )
            .map_err(title_taken)?;
        self.meal(user, id)
    }

    /// The one that the page showed, if it says which.
    fn meal_at(&self, user: i64, id: i64, revision: Option<i64>) -> Result<OwnMeal, AppError> {
        let meal = self.meal(user, id)?;
        if revision.is_none_or(|revision| revision == meal.revision) {
            Ok(meal)
        } else {
            Err(AppError::stale())
        }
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

    /// Writes so much of the meal to the diary and returns the entry.
    pub fn eat_meal(
        &self,
        user: i64,
        id: i64,
        key: &str,
        when: When,
        helping: &Helping,
        now: i64,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let meal = self.meal_at(user, id, helping.revision)?;
        let part = Amount::new(helping.portion, helping.grams)
            .and_then(|amount| meal.food.part(amount))
            .map_err(AppError::Invalid)?;
        let served = Served {
            title: &meal.title,
            flags: meal.flags.as_ref(),
            items: &meal.items,
            unknown: &meal.unknown,
        };
        let entry = self.serve(user, when, &served, &part)?;
        self.remember_key(user, key, Made::Entry(entry), now)?;
        Ok(entry)
    }
}
