//! The diary: what somebody ate and when.

use jiff::civil::Date;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::columns::{Json, VALUES, Word, read_item, read_values};
use super::keys::Made;
use super::{AnalysisView, Budget, Food, Input, Restart, Store};
use crate::error::AppError;
use crate::estimate::{Confidence, Label, MAX_TITLE_CHARS, MealEstimate, Task};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, MAX_ITEMS, RawValues, Values};
use crate::text::{fits, tidy};

/// When something is eaten.
#[derive(Debug, Clone, Copy)]
pub struct When {
    pub date: Date,
    pub time: Clock,
    pub meal: Meal,
}

/// An item as the user gives it.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Portion {
    /// Of an own food.
    Food { food_id: i64, grams: f64 },
    Item {
        name: String,
        grams: f64,
        #[serde(flatten)]
        values: RawValues,
    },
}

/// What was eaten, as the user gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct Content {
    /// Empty: the name of the first item.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub flags: Flags,
    pub items: Vec<Portion>,
}

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub revision: i64,
    pub when: When,
    pub title: String,
    pub flags: Flags,
    pub items: Vec<Item>,
    pub confidence: Option<Confidence>,
    pub label: Option<Label>,
    /// `None` for an entry made by hand.
    pub analysis: Option<AnalysisView>,
}

/// What one day contained.
#[derive(Debug, Serialize)]
pub struct DayValues {
    pub date: Date,
    #[serde(flatten)]
    pub values: Values,
}

/// Lately eaten, for writing it again.
#[derive(Debug, Serialize)]
pub struct Recent {
    pub items: Vec<Item>,
    pub meals: Vec<RecentMeal>,
}

#[derive(Debug, Serialize)]
pub struct RecentMeal {
    pub entry_id: i64,
    pub date: Date,
    pub title: String,
    pub kcal: f64,
}

/// How many of each are lately eaten.
const RECENT: i64 = 30;

/// What `read_entry` reads, without items.
const ENTRY: &str = "id, revision, date, time, meal, title, flags, confidence, label, analysis_id";

/// What the columns of an entry hold; the rest is in other tables.
struct EntryRow {
    entry: Entry,
    analysis: Option<i64>,
}

fn read_entry(row: &Row<'_>) -> rusqlite::Result<EntryRow> {
    Ok(EntryRow {
        entry: Entry {
            id: row.get(0)?,
            revision: row.get(1)?,
            when: When {
                date: row.get::<_, Word<_>>(2)?.0,
                time: row.get::<_, Word<_>>(3)?.0,
                meal: row.get::<_, Word<_>>(4)?.0,
            },
            title: row.get(5)?,
            flags: row.get::<_, Json<_>>(6)?.0,
            items: Vec::new(),
            confidence: row.get::<_, Option<Word<_>>>(7)?.map(|Word(word)| word),
            label: row.get::<_, Option<Json<_>>>(8)?.map(|Json(label)| label),
            analysis: None,
        },
        analysis: row.get(9)?,
    })
}

impl When {
    fn check(&self) -> Result<(), AppError> {
        if (2000..=2100).contains(&self.date.year()) {
            Ok(())
        } else {
            Err(AppError::invalid("Datum je mimo rozsah."))
        }
    }
}

impl Store {
    pub fn entry(&self, user: i64, id: i64) -> Result<Entry, AppError> {
        let row = self
            .db
            .prepare_cached(&format!(
                "SELECT {ENTRY} FROM entry WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_entry)
            .optional()?
            .ok_or(AppError::NotFound)?;
        self.complete(row)
    }

    /// Entries of the days in the order they were eaten, at most `limit` of
    /// them, after the entry `after`.
    pub fn entries(
        &self,
        user: i64,
        from: Date,
        to: Date,
        after: Option<&Entry>,
        limit: u32,
    ) -> Result<Vec<Entry>, AppError> {
        let after = after.map(|entry| (Word(entry.when.date), Word(entry.when.time), entry.id));
        let (date, time, id) = match after {
            Some((date, time, id)) => (Some(date), Some(time), id),
            None => (None, None, 0),
        };
        let rows = self
            .db
            .prepare_cached(&format!(
                "SELECT {ENTRY} FROM entry
                 WHERE user_id = ?1 AND date BETWEEN coalesce(?4, ?2) AND ?3
                    AND (?4 IS NULL OR (date, time, id) > (?4, ?5, ?6))
                 ORDER BY date, time, id LIMIT ?7"
            ))?
            .query_map(
                params![user, Word(from), Word(to), date, time, id, limit],
                read_entry,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter().map(|row| self.complete(row)).collect()
    }

    fn complete(&self, row: EntryRow) -> Result<Entry, AppError> {
        let mut entry = row.entry;
        entry.items = self
            .db
            .prepare_cached(&format!(
                "SELECT name, grams, {VALUES} FROM item WHERE entry_id = ?1 ORDER BY position"
            ))?
            .query_map([entry.id], read_item)?
            .collect::<Result<_, _>>()?;
        entry.analysis = row.analysis.map(|id| self.analysis(id)).transpose()?;
        Ok(entry)
    }

    /// Writes an entry by hand. To be run atomically, like all that follow.
    pub fn add_entry(
        &self,
        user: i64,
        key: &str,
        when: When,
        content: &Content,
        now: i64,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let (title, items) = self.checked_content(user, content)?;
        if items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        let id = self.insert_entry(user, when, &title, &content.flags, &items)?;
        self.remember_key(user, key, Made::Entry(id), now)?;
        Ok(id)
    }

    /// Writes an entry whose content the model will fill in.
    pub fn add_entry_to_analyse(
        &self,
        user: i64,
        key: &str,
        when: When,
        input: &Input,
        budget: Budget,
        now: i64,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let analysis = self.add_analysis(user, Task::Meal, input, budget, now)?;
        let id = self.insert_entry(user, when, "", &Flags::new(), &[])?;
        self.db.execute(
            "UPDATE entry SET analysis_id = ?2 WHERE id = ?1",
            [id, analysis],
        )?;
        self.remember_key(user, key, Made::Entry(id), now)?;
        Ok(id)
    }

    /// Writes the content of an earlier entry again, without its photo.
    pub fn copy_entry(
        &self,
        user: i64,
        id: i64,
        key: &str,
        when: When,
        now: i64,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let entry = self.entry(user, id)?;
        if entry.items.is_empty() {
            return Err(AppError::invalid("Tenhle záznam ještě nemá hodnoty."));
        }
        let copy = self.insert_entry(user, when, &entry.title, &entry.flags, &entry.items)?;
        self.remember_key(user, key, Made::Entry(copy), now)?;
        Ok(copy)
    }

    fn entry_made_by(&self, user: i64, key: &str) -> Result<Option<i64>, AppError> {
        match self.made_by(user, key)? {
            None => Ok(None),
            Some(Made::Entry(id)) => Ok(Some(id)),
            Some(Made::Query(_)) => Err(AppError::conflict("Tenhle klíč už patří dotazu.")),
        }
    }

    pub(super) fn insert_entry(
        &self,
        user: i64,
        when: When,
        title: &str,
        flags: &Flags,
        items: &[Item],
    ) -> Result<i64, AppError> {
        when.check()?;
        self.db.execute(
            "INSERT INTO entry (user_id, date, time, meal, title, flags)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                user,
                Word(when.date),
                Word(when.time),
                Word(when.meal),
                title,
                Json(flags)
            ],
        )?;
        let id = self.db.last_insert_rowid();
        self.set_items(id, items)?;
        Ok(id)
    }

    fn set_items(&self, entry: i64, items: &[Item]) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM item WHERE entry_id = ?1", [entry])?;
        let mut insert = self.db.prepare_cached(&format!(
            "INSERT INTO item (entry_id, position, name, grams, {VALUES})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
        ))?;
        for (position, item) in (0_i64..).zip(items) {
            let values = &item.values;
            insert.execute(params![
                entry,
                position,
                item.name,
                item.grams,
                values.kcal,
                values.protein,
                values.carbs,
                values.fat,
                values.fat_high,
                values.fiber
            ])?;
        }
        Ok(())
    }

    fn checked_content(
        &self,
        user: i64,
        content: &Content,
    ) -> Result<(String, Vec<Item>), AppError> {
        if content.items.len() > MAX_ITEMS {
            return Err(AppError::invalid(format!(
                "Záznam může mít nejvýš {MAX_ITEMS} položek."
            )));
        }
        let items = content.items.iter().map(|portion| match portion {
            Portion::Food { food_id, grams } => self.food(user, *food_id)?.portion(*grams),
            Portion::Item {
                name,
                grams,
                values,
            } => Item::checked(name, *grams, values).map_err(AppError::Invalid),
        });
        let items = items.collect::<Result<Vec<_>, _>>()?;
        let title = tidy(&content.title);
        if !fits(&title, MAX_TITLE_CHARS) {
            return Err(AppError::invalid(format!(
                "Název může mít nejvýš {MAX_TITLE_CHARS} znaků."
            )));
        }
        let title = match items.first() {
            Some(first) if title.is_empty() => first.name.clone(),
            _ => title,
        };
        Ok((title, items))
    }

    /// Marks an entry as changed. Fails when it is not at `revision`, and
    /// tells which request to the model filled it.
    fn touch_entry(&self, user: i64, id: i64, revision: i64) -> Result<Option<i64>, AppError> {
        let (stored, analysis) = self
            .db
            .prepare_cached(
                "SELECT revision, analysis_id FROM entry WHERE id = ?1 AND user_id = ?2",
            )?
            .query_row([id, user], |row| Ok((row.get::<_, i64>(0)?, row.get(1)?)))
            .optional()?
            .ok_or(AppError::NotFound)?;
        if stored != revision {
            return Err(AppError::stale());
        }
        self.db.execute(
            "UPDATE entry SET revision = revision + 1 WHERE id = ?1",
            [id],
        )?;
        Ok(analysis)
    }

    /// Changes an entry. When its content changes, an estimate that is still
    /// on its way is dropped: what the user wrote counts more.
    pub fn change_entry(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        when: When,
        content: &Content,
    ) -> Result<(), AppError> {
        when.check()?;
        let analysis = self.touch_entry(user, id, revision)?;
        self.db.execute(
            "UPDATE entry SET date = ?2, time = ?3, meal = ?4 WHERE id = ?1",
            params![id, Word(when.date), Word(when.time), Word(when.meal)],
        )?;
        let stored = self.entry(user, id)?;
        let (title, items) = self.checked_content(user, content)?;
        if title == stored.title && content.flags == stored.flags && items == stored.items {
            return Ok(());
        }
        if items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        self.db.execute(
            "UPDATE entry SET title = ?2, flags = ?3 WHERE id = ?1",
            params![id, title, Json(&content.flags)],
        )?;
        self.set_items(id, &items)?;
        if let Some(analysis) = analysis {
            self.settle_analysis(analysis)?;
        }
        Ok(())
    }

    /// Deletes an entry with its photo; an estimate on its way has nowhere to
    /// go then.
    pub fn remove_entry(&self, user: i64, id: i64) -> Result<(), AppError> {
        let analysis: Option<i64> = self
            .db
            .query_row(
                "DELETE FROM entry WHERE id = ?1 AND user_id = ?2 RETURNING analysis_id",
                [id, user],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        analysis.map_or(Ok(()), |analysis| self.remove_analysis(analysis))
    }

    pub fn analyse_entry_again(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        restart: &Restart,
        budget: Budget,
        now: i64,
    ) -> Result<(), AppError> {
        let analysis = self
            .touch_entry(user, id, revision)?
            .ok_or_else(|| AppError::invalid("Tenhle záznam je zapsaný ručně."))?;
        self.restart_analysis(user, analysis, restart, budget, now)
    }

    pub fn skip_question(&self, user: i64, id: i64, revision: i64) -> Result<(), AppError> {
        match self.touch_entry(user, id, revision)? {
            Some(analysis) => self.drop_question(analysis),
            None => Ok(()),
        }
    }

    /// Decides about the product read from a package: `save` puts it among
    /// own foods. It is not offered again.
    pub fn decide_label(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        save: bool,
    ) -> Result<Option<Food>, AppError> {
        self.touch_entry(user, id, revision)?;
        let label = self.entry(user, id)?.label.ok_or_else(AppError::stale)?;
        self.db
            .execute("UPDATE entry SET label = NULL WHERE id = ?1", [id])?;
        save.then(|| self.save_label(user, &label)).transpose()
    }

    /// Stores an estimate in the entry that waits for it.
    pub(super) fn fill_entry(&self, analysis: i64, meal: &MealEstimate) -> Result<(), AppError> {
        let id: i64 = self.db.query_row(
            "UPDATE entry SET revision = revision + 1, title = ?2, flags = ?3, confidence = ?4,
                label = ?5
             WHERE analysis_id = ?1 RETURNING id",
            params![
                analysis,
                meal.title,
                Json(&meal.flags),
                Word(meal.confidence),
                meal.label.as_ref().map(Json)
            ],
            |row| row.get(0),
        )?;
        self.set_items(id, &meal.items)
    }

    // ── sums ───────────────────────────────────────────────────────────────

    /// Only days with something eaten.
    pub fn days(&self, user: i64, from: Date, to: Date) -> Result<Vec<DayValues>, AppError> {
        let days = self
            .db
            .prepare_cached(
                "SELECT date, sum(kcal), sum(protein), sum(carbs), sum(fat), sum(fat_high),
                    sum(fiber)
                 FROM entry JOIN item ON entry_id = id
                 WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY date ORDER BY date",
            )?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok(DayValues {
                    date: row.get::<_, Word<_>>(0)?.0,
                    values: read_values(row, 1)?.rounded(),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(days)
    }

    pub fn recent(&self, user: i64) -> Result<Recent, AppError> {
        // With max() SQLite takes the other columns from the row it is in.
        let items = self
            .db
            .prepare_cached(&format!(
                "SELECT name, grams, {VALUES}, max(entry_id) AS last
                 FROM item JOIN entry ON id = entry_id
                 WHERE user_id = ?1 GROUP BY name ORDER BY last DESC, position LIMIT ?2"
            ))?
            .query_map([user, RECENT], read_item)?
            .collect::<Result<_, _>>()?;
        let meals = self
            .db
            .prepare_cached(
                "SELECT id, date, title, (SELECT sum(kcal) FROM item WHERE entry_id = id)
                 FROM entry WHERE id IN (
                    SELECT max(id) FROM entry
                    WHERE user_id = ?1 AND EXISTS (SELECT 1 FROM item WHERE entry_id = id)
                    GROUP BY title ORDER BY max(id) DESC LIMIT ?2
                 ) ORDER BY id DESC",
            )?
            .query_map([user, RECENT], |row| {
                Ok(RecentMeal {
                    entry_id: row.get(0)?,
                    date: row.get::<_, Word<_>>(1)?.0,
                    title: row.get(2)?,
                    kcal: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Recent { items, meals })
    }
}
