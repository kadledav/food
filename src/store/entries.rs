//! The diary: what somebody ate and when.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::columns::{Json, VALUES, Word, read_item, read_values};
use super::keys::{Made, key_taken};
use super::{AnalysisView, Budget, Food, Input, Restart, Store};
use crate::error::AppError;
use crate::estimate::{Confidence, Label, MAX_TITLE_CHARS, MealEstimate, Task};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, MAX_ITEMS, RawValues, Values, flags_of_all, tenths};
use crate::text::{fits, tidy};

/// When something is eaten; `new` lets only a sensible date in.
#[derive(Debug, Clone, Copy)]
pub struct When {
    date: Date,
    time: Clock,
    meal: Meal,
}

/// Days to copy an entry to. Without a time or a kind of meal the copies have
/// those of the entry.
#[derive(Debug, Clone, Deserialize)]
pub struct Days {
    /// Each day only once.
    dates: BTreeSet<Date>,
    time: Option<Clock>,
    meal: Option<Meal>,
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
        /// As `RecentItem` has them.
        #[serde(default)]
        flags: Option<Flags>,
    },
}

/// What was eaten, as the user gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct Content {
    /// Empty: the name of the first item.
    #[serde(default)]
    pub title: String,
    /// What the user says about all of it; otherwise they follow from items.
    pub flags: Option<Flags>,
    /// How many times the first estimate the items stand for. Without it a
    /// new entry has 1 and a changed one keeps its own.
    pub portion: Option<f64>,
    pub items: Vec<Portion>,
}

/// `Content` after the checks.
pub(super) struct Checked {
    pub title: String,
    pub portion: Option<f64>,
    pub flags: Option<Flags>,
    pub items: Vec<Item>,
}

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub revision: i64,
    pub when: When,
    pub title: String,
    pub portion: f64,
    pub flags: Option<Flags>,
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
    /// Entries whose values nobody knows yet.
    pub missing: u32,
    /// Is there any entry with values?
    #[serde(skip)]
    pub known: bool,
    /// How many kinds of meal the entries are of.
    #[serde(skip)]
    pub kinds: u32,
}

/// Meals of one title and the fat they brought.
#[derive(Debug, Serialize)]
pub struct FatSource {
    pub title: String,
    pub fat: f64,
    pub fat_high: f64,
    pub count: u32,
}

/// Lately eaten, for writing it again.
#[derive(Debug, Serialize)]
pub struct Recent {
    pub items: Vec<RecentItem>,
    pub meals: Vec<RecentMeal>,
}

#[derive(Debug, Serialize)]
pub struct RecentItem {
    #[serde(flatten)]
    pub item: Item,
    pub flags: Option<Flags>,
    pub count: u32,
}

#[derive(Debug, Serialize)]
pub struct RecentMeal {
    pub entry_id: i64,
    pub date: Date,
    pub title: String,
    pub kcal: f64,
    pub count: u32,
}

/// How many of each are offered again.
const RECENT: i64 = 30;
/// How far back it counts how often something is eaten.
const HABIT_DAYS: i64 = 60;
const FAT_SOURCES: i64 = 5;
const MAX_PORTION: f64 = 20.0;
/// An older date is a mistake.
const FIRST_YEAR: i16 = 2000;
/// Of one request.
const MAX_COPIES: usize = 14;

/// What `read_entry` reads, without items.
const ENTRY: &str =
    "id, revision, date, time, meal, title, flags, confidence, label, portion, analysis_id";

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
            portion: row.get(9)?,
            analysis: None,
        },
        analysis: row.get(10)?,
    })
}

/// An empty title becomes the name of the first item.
pub(super) fn checked_title(title: &str, items: &[Item]) -> Result<String, AppError> {
    let title = tidy(title);
    if !fits(&title, MAX_TITLE_CHARS) {
        return Err(AppError::invalid(format!(
            "Název může mít nejvýš {MAX_TITLE_CHARS} znaků."
        )));
    }
    Ok(match items.first() {
        Some(first) if title.is_empty() => first.name.clone(),
        _ => title,
    })
}

fn checked_portion(portion: Option<f64>) -> Result<Option<f64>, AppError> {
    let portion = portion.map(|n| (n * 100.0).round() / 100.0);
    // NaN is in no range.
    if portion.is_some_and(|n| !(0.01..=MAX_PORTION).contains(&n)) {
        return Err(AppError::invalid(format!(
            "Porce musí být větší než 0 a nejvýš {MAX_PORTION}."
        )));
    }
    Ok(portion)
}

impl When {
    /// `today` is the day of the server. The next one is allowed too: the
    /// phone may be in a time zone where it has begun.
    pub fn new(date: Date, time: Clock, meal: Meal, today: Date) -> Result<Self, AppError> {
        if date.year() < FIRST_YEAR {
            return Err(AppError::invalid("Datum je moc dávno. Zkontroluj rok."));
        }
        if today.tomorrow().is_ok_and(|tomorrow| date > tomorrow) {
            return Err(AppError::invalid(
                "Datum je v budoucnosti. Zapsat jde nejpozději zítřek.",
            ));
        }
        Ok(Self { date, time, meal })
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn time(&self) -> Clock {
        self.time
    }

    pub fn meal(&self) -> Meal {
        self.meal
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
        let new = self.checked_content(user, content)?;
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        let id = self.insert_entry(user, when, &new.title, new.flags.as_ref(), &new.items)?;
        self.set_portion(id, new.portion.unwrap_or(1.0))?;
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
        let id = self.insert_entry(user, when, "", None, &[])?;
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
        let copy = self.insert_copy(user, &self.entry(user, id)?, when)?;
        self.remember_key(user, key, Made::Entry(copy), now)?;
        Ok(copy)
    }

    /// Writes the content of an earlier entry to several days, or to none.
    /// Asked again, returns the copies that are still there.
    pub fn copy_entry_to_days(
        &self,
        user: i64,
        id: i64,
        key: &str,
        days: &Days,
        today: Date,
        now: i64,
    ) -> Result<Vec<i64>, AppError> {
        match self.made_by(user, key)? {
            None => {}
            Some(Made::Entries(copies)) => return Ok(copies),
            Some(_) => return Err(key_taken()),
        }
        if !(1..=MAX_COPIES).contains(&days.dates.len()) {
            return Err(AppError::invalid(format!(
                "Vyber 1 až {MAX_COPIES} dní, na které se má jídlo zapsat."
            )));
        }
        let entry = self.entry(user, id)?;
        let time = days.time.unwrap_or(entry.when.time);
        let meal = days.meal.unwrap_or(entry.when.meal);
        let copies = days.dates.iter().map(|date| {
            let when = When::new(*date, time, meal, today)?;
            self.insert_copy(user, &entry, when)
        });
        let copies = copies.collect::<Result<Vec<_>, _>>()?;
        self.remember_key(user, key, Made::Entries(copies.clone()), now)?;
        Ok(copies)
    }

    fn insert_copy(&self, user: i64, entry: &Entry, when: When) -> Result<i64, AppError> {
        if entry.items.is_empty() {
            return Err(AppError::invalid("Tenhle záznam ještě nemá hodnoty."));
        }
        let flags = entry.flags.as_ref();
        let copy = self.insert_entry(user, when, &entry.title, flags, &entry.items)?;
        self.set_portion(copy, entry.portion)?;
        Ok(copy)
    }

    pub(super) fn entry_made_by(&self, user: i64, key: &str) -> Result<Option<i64>, AppError> {
        match self.made_by(user, key)? {
            None => Ok(None),
            Some(Made::Entry(id)) => Ok(Some(id)),
            Some(_) => Err(key_taken()),
        }
    }

    /// Writes something known as eaten, `portion` times as much of it.
    pub(super) fn serve(
        &self,
        user: i64,
        when: When,
        title: &str,
        flags: Option<&Flags>,
        items: &[Item],
        portion: Option<f64>,
    ) -> Result<i64, AppError> {
        let portion = checked_portion(portion)?.unwrap_or(1.0);
        let items = items.iter().map(|item| item.times(portion));
        let items = items
            .collect::<Result<Vec<_>, _>>()
            .map_err(AppError::Invalid)?;
        let id = self.insert_entry(user, when, title, flags, &items)?;
        self.set_portion(id, portion)?;
        Ok(id)
    }

    /// Writes a new entry, as one whole portion.
    fn insert_entry(
        &self,
        user: i64,
        when: When,
        title: &str,
        flags: Option<&Flags>,
        items: &[Item],
    ) -> Result<i64, AppError> {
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

    fn set_portion(&self, entry: i64, portion: f64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET portion = ?2 WHERE id = ?1",
            params![entry, portion],
        )?;
        Ok(())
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

    pub(super) fn checked_content(
        &self,
        user: i64,
        content: &Content,
    ) -> Result<Checked, AppError> {
        if content.items.len() > MAX_ITEMS {
            return Err(AppError::invalid(format!(
                "Záznam může mít nejvýš {MAX_ITEMS} položek."
            )));
        }
        let parts = content.items.iter().map(|portion| match portion {
            Portion::Food { food_id, grams } => {
                let food = self.food(user, *food_id)?;
                Ok((food.portion(*grams)?, food.flags))
            }
            Portion::Item {
                name,
                grams,
                values,
                flags,
            } => {
                let item = Item::checked(name, *grams, values).map_err(AppError::Invalid)?;
                Ok((item, flags.clone()))
            }
        });
        let parts = parts.collect::<Result<Vec<_>, AppError>>()?;
        let (items, flags): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
        Ok(Checked {
            title: checked_title(&content.title, &items)?,
            portion: checked_portion(content.portion)?,
            flags: content.flags.clone().or_else(|| flags_of_all(&flags)),
            items,
        })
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
        let analysis = self.touch_entry(user, id, revision)?;
        self.db.execute(
            "UPDATE entry SET date = ?2, time = ?3, meal = ?4 WHERE id = ?1",
            params![id, Word(when.date), Word(when.time), Word(when.meal)],
        )?;
        let stored = self.entry(user, id)?;
        let new = self.checked_content(user, content)?;
        let portion = new.portion.unwrap_or(stored.portion);
        // These say nothing while there is nothing they could be about.
        let same = (&new.flags, portion) == (&stored.flags, stored.portion);
        let same = same || new.items.is_empty();
        if new.title == stored.title && same && new.items == stored.items {
            return Ok(());
        }
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        self.db.execute(
            "UPDATE entry SET title = ?2, flags = ?3 WHERE id = ?1",
            params![id, new.title, Json(&new.flags)],
        )?;
        self.set_items(id, &new.items)?;
        self.set_portion(id, portion)?;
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
                label = ?5, portion = 1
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

    /// Only days with an entry.
    pub fn days(&self, user: i64, from: Date, to: Date) -> Result<Vec<DayValues>, AppError> {
        // An entry without items has one row, with no item in it.
        let days = self
            .db
            .prepare_cached(
                "SELECT date, total(kcal), total(protein), total(carbs), total(fat),
                    total(fat_high), total(fiber), sum(entry_id IS NULL), count(entry_id) > 0,
                    count(DISTINCT meal)
                 FROM entry LEFT JOIN item ON entry_id = id
                 WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY date ORDER BY date",
            )?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok(DayValues {
                    date: row.get::<_, Word<_>>(0)?.0,
                    values: read_values(row, 1)?.rounded(),
                    missing: row.get(7)?,
                    known: row.get(8)?,
                    kinds: row.get(9)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(days)
    }

    /// The titles that brought the most fat.
    pub fn fat_sources(&self, user: i64, from: Date, to: Date) -> Result<Vec<FatSource>, AppError> {
        let sources = self
            .db
            .prepare_cached(
                "SELECT title, sum(fat) AS fat, sum(fat_high), count(DISTINCT id)
                 FROM entry JOIN item ON entry_id = id
                 WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3
                 GROUP BY title HAVING sum(item.fat) > 0 ORDER BY 2 DESC, title LIMIT ?4",
            )?
            .query_map(params![user, Word(from), Word(to), FAT_SOURCES], |row| {
                Ok(FatSource {
                    title: row.get(0)?,
                    fat: tenths(row.get(1)?),
                    fat_high: tenths(row.get(2)?),
                    count: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sources)
    }

    /// What was eaten most often lately, and after it the latest.
    pub fn recent(&self, user: i64, today: Date) -> Result<Recent, AppError> {
        let since = today
            .checked_sub(HABIT_DAYS.days())
            .map_err(AppError::internal)?;
        // With max() SQLite takes the other columns from the row it is in.
        let items = self
            .db
            .prepare_cached(&format!(
                "SELECT name, grams, {VALUES}, count, flags,
                    (SELECT count(*) FROM item WHERE entry_id = last)
                 FROM (
                    SELECT item.*, flags, max(entry_id) AS last, position AS place,
                        count(DISTINCT entry_id) FILTER (WHERE date > ?3) AS count
                    FROM item JOIN entry ON id = entry_id
                    WHERE user_id = ?1 GROUP BY name
                    ORDER BY count DESC, last DESC, place LIMIT ?2
                 ) ORDER BY count DESC, last DESC, place"
            ))?
            .query_map(params![user, RECENT, Word(since)], |row| {
                let flags = row.get::<_, Json<Option<Flags>>>(9)?.0;
                let alone = row.get::<_, i64>(10)? == 1;
                Ok(RecentItem {
                    item: read_item(row)?,
                    // Nobody knows which of several items a flag is about.
                    flags: flags.filter(|flags| alone || flags.is_empty()),
                    count: row.get(8)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let meals = self
            .db
            .prepare_cached(
                "SELECT last, date, title, (SELECT sum(kcal) FROM item WHERE entry_id = last), count
                 FROM (
                    SELECT max(id) AS last, date, title,
                        count(*) FILTER (WHERE date > ?3) AS count
                    FROM entry
                    WHERE user_id = ?1 AND EXISTS (SELECT 1 FROM item WHERE entry_id = id)
                    GROUP BY title ORDER BY count DESC, last DESC LIMIT ?2
                 ) ORDER BY count DESC, last DESC",
            )?
            .query_map(params![user, RECENT, Word(since)], |row| {
                Ok(RecentMeal {
                    entry_id: row.get(0)?,
                    date: row.get::<_, Word<_>>(1)?.0,
                    title: row.get(2)?,
                    kcal: row.get(3)?,
                    count: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Recent { items, meals })
    }
}
