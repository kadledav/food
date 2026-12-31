//! The diary: what somebody ate and when.

use std::collections::BTreeSet;

use jiff::civil::{Date, DateTime};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::amendments::BeforeCorrection;
use super::by_hand::Whose;
use super::columns::{
    ITEM_COLUMNS, ITEM_END, ITEM_START, Json, SUM_COLUMNS, SUMS, VALUES, Word, read_item, read_sums,
};
use super::corrections::{Proposal, still_valid};
use super::keys::{Made, key_taken};
use super::{AnalysisView, Budget, Food, Input, PhotoView, Restart, Store, Trouble};
use crate::added_fat::{self, AddedFat, SeenFat};
use crate::barcode::Barcode;
use crate::details::Said;
use crate::error::AppError;
use crate::estimate::{Confidence, Label, MAX_TITLE_CHARS, MealEstimate, Task};
use crate::meal::{Clock, Meal};
use crate::nutrition::{
    Flags, Item, MAX_ITEMS, Origin, RawValues, Unit, Values, flags_of_all, tenths,
};
use crate::present;
use crate::recipe::{Part as Helping, checked_portion};
use crate::text::{fits, tidy};
use crate::told::Told;
use crate::unknown::Unknown;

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
    Food {
        food_id: i64,
        grams: f64,
    },
    Item {
        name: String,
        grams: f64,
        #[serde(flatten)]
        values: RawValues,
        /// As `RecentItem` has them.
        #[serde(default)]
        flags: Option<Flags>,
        /// This and the rest as an answer had them.
        #[serde(default)]
        unit: Option<Unit>,
        #[serde(default)]
        source: Option<Origin>,
        #[serde(default)]
        code: Option<Barcode>,
        /// It is the added fat of the entry.
        #[serde(default)]
        added: bool,
    },
    Product(ByCode),
}

impl Portion {
    fn is_added(&self) -> bool {
        matches!(self, Self::Item { added: true, .. })
    }

    /// A crumb of the added fat, in a small portion.
    fn is_no_fat(&self) -> bool {
        matches!(self, Self::Item { added: true, grams, .. } if *grams == 0.0)
    }
}

/// Of what a barcode stands for. No values may be with it: a whole item with a
/// mistake must not become the product.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByCode {
    code: Barcode,
    grams: f64,
    /// What the page showed for it.
    #[serde(default)]
    source: Option<Origin>,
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
    /// Names of what else is in it. Without them a changed entry keeps its
    /// own that are not among the items now.
    pub unknown: Option<Vec<String>>,
    /// How much of the added fat is meant by its item. Without it a changed
    /// entry keeps what it has.
    pub added_fat: Option<SeenFat>,
}

impl Content {
    /// Without the added fat, and whether it was there.
    fn without_added_fat(&self) -> Result<(Self, bool), AppError> {
        let mut others = self.clone();
        others.items.retain(|item| !item.is_added());
        match self.items.len() - others.items.len() {
            0 => Ok((others, false)),
            1 => Ok((others, true)),
            _ => Err(AppError::invalid(
                "Tuk navíc může být v záznamu jen jednou.",
            )),
        }
    }
}

/// `Content` after the checks.
pub(super) struct Checked {
    pub title: String,
    pub portion: Option<f64>,
    pub flags: Option<Flags>,
    pub items: Vec<Item>,
    pub unknown: Unknown,
}

/// Something known, to be written as eaten.
pub(super) struct Served<'a> {
    pub title: &'a str,
    pub flags: Option<&'a Flags>,
    pub items: &'a [Item],
    pub unknown: &'a Unknown,
}

/// An item of a new content.
struct Part {
    item: Item,
    /// If the page said it.
    unit: Option<Unit>,
    flags: Option<Flags>,
    /// What the page said of the details, when the values are from it, and so
    /// is where they come from.
    claimed: Option<Said>,
}

impl Part {
    fn known(item: Item, flags: Option<Flags>) -> Self {
        Self {
            unit: Some(item.unit),
            item,
            flags,
            claimed: None,
        }
    }
}

/// About a product read from its package.
#[derive(Debug, Deserialize)]
pub struct LabelDecision {
    /// Put it among own foods?
    save: bool,
    /// Which its table is for 100 of.
    #[serde(default)]
    unit: Unit,
    /// The barcode to find it by the next time.
    code: Option<String>,
}

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub revision: i64,
    pub when: When,
    pub title: String,
    pub portion: f64,
    pub flags: Option<Flags>,
    /// By the user, for this very entry.
    pub(super) flags_said: bool,
    pub items: Vec<Item>,
    /// What else was in it, with values that nobody knows.
    pub unknown: Unknown,
    /// Of the model in the last values that it gave.
    pub confidence: Option<Confidence>,
    /// `None` when nobody knows.
    pub(super) whose: Option<Whose>,
    pub label: Option<Label>,
    /// `None` for an entry made by hand.
    pub analysis: Option<AnalysisView>,
    pub trouble: Option<Trouble>,
    pub proposals: Vec<Proposal>,
    /// Before its last correction or new estimate, until it is changed in
    /// another way.
    pub before_correction: Option<BeforeCorrection>,
    /// It has an item of its own, the last one.
    pub added_fat: Option<AddedFat>,
}

/// Where an entry is among those of its owner, written `DATE,HH:MM,ID`. The
/// entry itself may be gone since.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct EntryPlace {
    date: Date,
    time: Clock,
    id: i64,
}

impl From<&Entry> for EntryPlace {
    fn from(entry: &Entry) -> Self {
        Self {
            date: entry.when.date,
            time: entry.when.time,
            id: entry.id,
        }
    }
}

impl From<EntryPlace> for String {
    fn from(EntryPlace { date, time, id }: EntryPlace) -> Self {
        format!("{date},{time},{id}")
    }
}

impl TryFrom<String> for EntryPlace {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let mut parts = text.splitn(3, ',');
        let mut part = || parts.next().unwrap_or_default();
        let (date, time, id) = (part().parse(), part().parse(), part().parse());
        match (date, time, id) {
            (Ok(date), Ok(time), Ok(id)) => Ok(Self { date, time, id }),
            _ => Err("a place must be DATE,HH:MM,ID"),
        }
    }
}

/// An entry with values, as short as sums and comparisons need it.
#[derive(Debug)]
pub struct Eaten {
    pub id: i64,
    pub when: When,
    pub title: String,
    pub flags: Option<Flags>,
    pub values: Values,
    /// Is there more in it, with unknown values?
    pub incomplete: bool,
    /// Which the values belong to.
    pub portion: f64,
    /// Names of the items, from the one with the most energy, without the
    /// added fat, which is no food of its own.
    pub names: Vec<String>,
    /// The trouble it was marked with.
    pub trouble: Option<i64>,
    /// Is some of it a product found by its barcode?
    pub from_package: bool,
    /// May the fat of such a product be a mistake? Then `fat` is what is
    /// written down and `fat_high` what it could be.
    pub doubted: bool,
}

/// One item of an entry, for whoever asks what the food was.
#[derive(Debug)]
pub struct EatenItem {
    pub date: Date,
    pub meal: Meal,
    pub name: String,
    pub grams: f64,
    pub kcal: f64,
}

/// What one day contained.
#[derive(Debug, Serialize)]
pub struct DayValues {
    pub date: Date,
    #[serde(flatten)]
    pub values: Values,
    #[serde(skip)]
    pub told: Told,
    /// Entries whose values nobody knows yet, or not all of them.
    pub missing: u32,
    /// Is there any entry with values?
    #[serde(skip)]
    pub known: bool,
    /// How many of `Meal::MAIN` have an entry, with `Meal::LATE_BREAKFAST` as
    /// the breakfast when there is no other.
    #[serde(skip)]
    pub main_meals: u32,
}

/// Meals of one title and the fat they brought.
#[derive(Debug, Serialize)]
pub struct FatSource {
    pub title: String,
    pub fat: f64,
    pub fat_high: f64,
    pub count: u32,
    /// Is there more in any of them, with unknown values? Then it is at least
    /// so much fat.
    pub incomplete: bool,
    /// The one with the most of it.
    pub entry: Fattest,
}

#[derive(Debug, Serialize)]
pub struct Fattest {
    pub id: i64,
    pub date: Date,
}

#[derive(Debug, Serialize)]
pub struct RecentItem {
    #[serde(flatten)]
    pub item: Item,
    pub flags: Option<Flags>,
    pub count: u32,
}

const FAT_SOURCES: i64 = 5;
/// More entries than anybody eats in a day.
const MAX_NEW_A_DAY: u32 = 60;
/// Of older versions. A day is always shown whole.
pub const MAX_ENTRIES_A_DAY: u32 = 500;
/// Of everything in an entry together: 30 long Czech names.
const MAX_NAMES_BYTES: usize = 4000;
/// An older date is a mistake.
const FIRST_YEAR: i16 = 2000;
/// Of one request.
const MAX_COPIES: usize = 14;

/// How many entries single days have.
const COUNTS: &str = "SELECT date, count(*) FROM entry
     WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY date";

/// What `read_entry` reads, without items.
const ENTRY: &str =
    "id, revision, date, time, meal, title, flags, confidence, label, portion, analysis_id,
        proposals, before_correction, flags_said, unknown, added_fat, whose";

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
            flags_said: row.get(13)?,
            items: Vec::new(),
            unknown: row.get::<_, Json<_>>(14)?.0,
            confidence: row.get::<_, Option<Word<_>>>(7)?.map(|Word(word)| word),
            whose: row.get::<_, Option<Word<_>>>(16)?.map(|Word(whose)| whose),
            label: row.get::<_, Option<Json<_>>>(8)?.map(|Json(label)| label),
            portion: row.get(9)?,
            analysis: None,
            trouble: None,
            proposals: row
                .get::<_, Option<Json<_>>>(11)?
                .map(|Json(proposals)| proposals)
                .unwrap_or_default(),
            before_correction: row.get::<_, Option<Json<_>>>(12)?.map(|Json(old)| old),
            added_fat: row.get::<_, Option<Json<_>>>(15)?.map(|Json(fat)| fat),
        },
        analysis: row.get(10)?,
    })
}

fn no_added_fat() -> AppError {
    AppError::invalid("Tenhle záznam nemá žádný tuk navíc.")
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

/// Are `new` items the `old` ones, only another portion of them?
fn is_helping_of((old, old_portion): (&[Item], f64), (new, new_portion): (&[Item], f64)) -> bool {
    if new_portion == old_portion {
        return new == old;
    }
    let times = new_portion / old_portion;
    // Both weights are rounded to tenths.
    let rounding = 0.05 * (1.0 + times) + 1e-9;
    let has_whole = old_portion == 1.0 || new_portion == 1.0;
    let is_so_much = |(new, old): (&Item, &Item)| {
        // The other way round the rounding of the less one would hide a change.
        let (less, more) = if times < 1.0 { (new, old) } else { (old, new) };
        // Two parts of a whole portion are both rounded, so they agree less.
        let is_same = if has_whole {
            less.is_multiple_of(more)
        } else {
            less.is_same_food_as(more)
        };
        (&new.name, new.unit) == (&old.name, old.unit)
            && (new.grams - old.grams * times).abs() <= rounding
            && is_same
    };
    new.len() == old.len() && new.iter().zip(old).all(is_so_much)
}

fn names_bytes(items: &[Item], unknown: &Unknown) -> usize {
    let names = items.iter().map(|item| &item.name).chain(unknown.names());
    names.map(String::len).sum()
}

impl When {
    /// `today` is the day of the server.
    pub fn new(date: Date, time: Clock, meal: Meal, today: Date) -> Result<Self, AppError> {
        if date.year() < FIRST_YEAR {
            return Err(AppError::invalid("Datum je moc dávno. Zkontroluj rok."));
        }
        if date > present::furthest(today) {
            return Err(AppError::invalid(
                "Datum je moc daleko v budoucnosti. Zkontroluj ho, i hodiny v telefonu a na serveru.",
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

    pub fn at(&self) -> DateTime {
        self.time.on(self.date)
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
    /// them, after the place `after`.
    pub fn entries(
        &self,
        user: i64,
        from: Date,
        to: Date,
        after: Option<EntryPlace>,
        limit: u32,
    ) -> Result<Vec<Entry>, AppError> {
        let (date, time, id) = match after {
            Some(EntryPlace { date, time, id }) => (Some(Word(date)), Some(Word(time)), id),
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
                "SELECT {ITEM_START}, {VALUES}, {ITEM_END} FROM item WHERE entry_id = ?1
                 ORDER BY position"
            ))?
            .query_map([entry.id], read_item)?
            .collect::<Result<_, _>>()?;
        entry.analysis = row.analysis.map(|id| self.analysis(id)).transpose()?;
        entry.trouble = self.trouble_of_entry(entry.id)?;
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
        let new = self.checked_content(user, content, &[], &Unknown::default())?;
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        let id = self.insert_entry(user, when, &new.title, new.flags.as_ref(), &new.items)?;
        self.set_flags_said(id, content.flags.is_some())?;
        self.set_portion(id, new.portion.unwrap_or(1.0))?;
        self.set_unknown(id, &new.unknown)?;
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
        self.set_unknown(copy, &entry.unknown)?;
        self.set_added_fat(copy, entry.added_fat.as_ref())?;
        Ok(copy)
    }

    pub(super) fn entry_made_by(&self, user: i64, key: &str) -> Result<Option<i64>, AppError> {
        match self.made_by(user, key)? {
            None => Ok(None),
            Some(Made::Entry(id)) => Ok(Some(id)),
            Some(_) => Err(key_taken()),
        }
    }

    /// Writes a part of something known as eaten.
    pub(super) fn serve(
        &self,
        user: i64,
        when: When,
        food: &Served<'_>,
        part: &Helping,
    ) -> Result<i64, AppError> {
        let items = part.of(food.items).map_err(AppError::Invalid)?;
        let id = self.insert_entry(user, when, food.title, food.flags, &items)?;
        self.set_portion(id, part.portion)?;
        self.set_unknown(id, food.unknown)?;
        Ok(id)
    }

    /// Is there a place for one more entry?
    fn check_day(&self, user: i64, date: Date) -> Result<(), AppError> {
        let count: u32 = self
            .db
            .prepare_cached("SELECT count(*) FROM entry WHERE user_id = ?1 AND date = ?2")?
            .query_row(params![user, Word(date)], |row| row.get(0))?;
        if count >= MAX_NEW_A_DAY {
            return Err(AppError::invalid(format!(
                "Na jeden den jde zapsat nejvýš {MAX_NEW_A_DAY} jídel."
            )));
        }
        Ok(())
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
        self.check_day(user, when.date)?;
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

    pub(super) fn set_flags_said(&self, entry: i64, said: bool) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET flags_said = ?2 WHERE id = ?1",
            params![entry, said],
        )?;
        Ok(())
    }

    pub(super) fn set_portion(&self, entry: i64, portion: f64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET portion = ?2 WHERE id = ?1",
            params![entry, portion],
        )?;
        Ok(())
    }

    pub(super) fn set_label(&self, entry: i64, label: Option<&Label>) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET label = ?2 WHERE id = ?1",
            params![entry, label.map(Json)],
        )?;
        Ok(())
    }

    pub(super) fn set_whose(&self, entry: i64, whose: Option<Whose>) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET whose = ?2 WHERE id = ?1",
            params![entry, whose.map(Word)],
        )?;
        Ok(())
    }

    pub(super) fn set_unknown(&self, entry: i64, unknown: &Unknown) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET unknown = ?2 WHERE id = ?1",
            params![entry, Json(unknown)],
        )?;
        Ok(())
    }

    /// Its item has to be written by `set_items`.
    pub(super) fn set_added_fat(&self, entry: i64, fat: Option<&AddedFat>) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET added_fat = ?2 WHERE id = ?1",
            params![entry, fat.map(Json)],
        )?;
        Ok(())
    }

    pub(super) fn set_items(&self, entry: i64, items: &[Item]) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM item WHERE entry_id = ?1", [entry])?;
        let mut insert = self.db.prepare_cached(&format!(
            "INSERT INTO item (entry_id, position, {ITEM_START}, {VALUES}, {ITEM_END})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17)"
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
                values.fiber,
                values.details.saturated_fat.exactly(),
                values.details.sugars.exactly(),
                values.details.salt.exactly(),
                Word(item.unit),
                item.source.map(Word),
                item.code.as_ref().map(Word),
                item.added
            ])?;
        }
        Ok(())
    }

    /// `old` are the items that these replace: the page may leave out where
    /// their values came from, and what was unknown besides them.
    pub(super) fn checked_content(
        &self,
        user: i64,
        content: &Content,
        old: &[Item],
        old_unknown: &Unknown,
    ) -> Result<Checked, AppError> {
        if content.items.len() > MAX_ITEMS {
            return Err(AppError::invalid(format!(
                "Záznam může mít nejvýš {MAX_ITEMS} položek."
            )));
        }
        let parts = content.items.iter().filter(|portion| !portion.is_no_fat());
        let parts = parts.map(|portion| match portion {
            Portion::Food { food_id, grams } => {
                let food = self.food(user, *food_id)?;
                let item = food.portion(*grams)?;
                Ok(Part::known(item, food.flags))
            }
            Portion::Item {
                name,
                grams,
                values,
                flags,
                unit,
                source,
                code,
                added: _,
            } => {
                let item = Item::checked(name, *grams, values).map_err(AppError::Invalid)?;
                let item = Item {
                    source: *source,
                    code: code.clone(),
                    ..item
                };
                Ok(Part {
                    item,
                    unit: *unit,
                    flags: flags.clone(),
                    claimed: Some(values.details),
                })
            }
            Portion::Product(ByCode {
                code,
                grams,
                source,
            }) => {
                let (item, flags) = self.portion_by_code(user, code, *grams)?;
                if source.is_some() && *source != item.source {
                    return Err(AppError::OtherProduct(Box::new(item)));
                }
                Ok(Part::known(item, flags))
            }
        });
        let parts = parts.collect::<Result<Vec<_>, AppError>>()?;
        let new: Vec<_> = parts.iter().map(|part| (&part.item, part.unit)).collect();
        let units = Item::units_among(old, &new);
        let (mut items, mut flags) = (Vec::new(), Vec::new());
        for (place, (part, unit)) in parts.into_iter().zip(units).enumerate() {
            let mut item = part.item;
            if let Some(said) = part.claimed {
                item.unit = part.unit.or(unit).unwrap_or_default();
                item.inherit_unsaid(said, old, place);
                // Rounded values of a crumb say too little about where they are
                // from, so what is only more of it must be found out first.
                item =
                    match self.another_amount(user, (&item, said, place), content.portion, old)? {
                        Some(exact) => exact,
                        None => {
                            item = self.with_true_source(user, item)?;
                            item.inherit_source(old, place);
                            item
                        }
                    };
            }
            items.push(item);
            flags.push(part.flags);
        }
        let title = checked_title(&content.title, &items)?;
        let unknown = match &content.unknown {
            Some(names) => Unknown::checked(names).map_err(AppError::Invalid)?,
            None => old_unknown.after(old, &items),
        };
        // What is longer already may stay as it is.
        let most = MAX_NAMES_BYTES.max(names_bytes(old, old_unknown));
        if names_bytes(&items, &unknown) > most {
            return Err(AppError::invalid(
                "Názvy jsou dohromady moc dlouhé. Zkrať je, nebo jídlo rozděl na dvě.",
            ));
        }
        Ok(Checked {
            title,
            portion: content
                .portion
                .map(checked_portion)
                .transpose()
                .map_err(AppError::Invalid)?,
            unknown,
            flags: content.flags.clone().or_else(|| flags_of_all(&flags)),
            items,
        })
    }

    /// Marks an entry as changed. Fails when it is not at `revision`, and
    /// tells which request to the model filled it.
    pub(super) fn touch_entry(
        &self,
        user: i64,
        id: i64,
        revision: i64,
    ) -> Result<Option<i64>, AppError> {
        self.check_entry(user, id, revision)?;
        Ok(self.db.query_row(
            "UPDATE entry SET revision = revision + 1 WHERE id = ?1 RETURNING analysis_id",
            [id],
            |row| row.get(0),
        )?)
    }

    /// An error when the entry is not the one that the page showed.
    pub fn check_entry(&self, user: i64, id: i64, revision: i64) -> Result<(), AppError> {
        let stored: i64 = self
            .db
            .prepare_cached("SELECT revision FROM entry WHERE id = ?1 AND user_id = ?2")?
            .query_row([id, user], |row| row.get(0))
            .optional()?
            .ok_or(AppError::NotFound)?;
        if stored == revision {
            Ok(())
        } else {
            Err(AppError::stale())
        }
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
        let stored = self.entry(user, id)?;
        if stored.when.date != when.date {
            self.check_day(user, when.date)?;
        }
        self.db.execute(
            "UPDATE entry SET date = ?2, time = ?3, meal = ?4 WHERE id = ?1",
            params![id, Word(when.date), Word(when.time), Word(when.meal)],
        )?;
        let old_items = added_fat::others(&stored.items);
        let (others, keeps_fat) = content.without_added_fat()?;
        let mut new = self.checked_content(user, &others, &old_items, &stored.unknown)?;
        let portion = new.portion.unwrap_or(stored.portion);
        let new_items = new.items.clone();
        let fat = match (keeps_fat, content.added_fat, stored.added_fat) {
            (false, _, _) => None,
            // It may have been changed since the page got it.
            (true, Some(seen), _) => seen.checked().map_err(AppError::Invalid)?,
            (true, None, None) => return Err(no_added_fat()),
            (true, None, fat) => fat,
        };
        if let Some(fat) = &fat {
            new.items.push(fat.item(portion));
            new.title = checked_title(&new.title, &new.items)?;
        }
        // These say nothing while there is nothing they could be about.
        let same = (&new.flags, portion) == (&stored.flags, stored.portion);
        let same = same || new.items.is_empty();
        let same = same && new.unknown == stored.unknown;
        if new.title == stored.title && same && new.items == stored.items {
            return Ok(());
        }
        if new.items.is_empty() {
            return Err(AppError::invalid("Přidej aspoň jednu položku."));
        }
        self.db.execute(
            "UPDATE entry SET title = ?2, flags = ?3, before_correction = NULL WHERE id = ?1",
            params![id, new.title, Json(&new.flags)],
        )?;
        // A page sends back what it showed, which is no answer of the user.
        let as_shown = content.flags == stored.flags;
        let said = content.flags.is_some() && (!as_shown || stored.flags_said);
        self.set_flags_said(id, said)?;
        let is_same_food = new.title == stored.title
            && !said
            && new.unknown == stored.unknown
            && is_helping_of((&old_items, stored.portion), (&new_items, portion));
        if !is_same_food {
            self.set_whose(id, Some(Whose::ByHand))?;
        }
        self.set_items(id, &new.items)?;
        self.set_portion(id, portion)?;
        self.set_unknown(id, &new.unknown)?;
        self.set_added_fat(id, fat.as_ref())?;
        let proposals = still_valid(stored.proposals, &old_items, &new_items);
        self.set_proposals(id, &proposals)?;
        if let Some(analysis) = analysis {
            self.remember_corrections(user, &old_items, &new_items)?;
            self.settle_analysis(analysis)?;
        }
        Ok(())
    }

    /// Deletes an entry with its photo; an estimate on its way has nowhere to
    /// go then.
    /// With `shown` only the entry as it was shown: a deletion may wait in a
    /// phone, and what was changed since must not go with it.
    pub fn remove_entry(&self, user: i64, id: i64, shown: Option<i64>) -> Result<(), AppError> {
        let (analysis, revision): (Option<i64>, i64) = self
            .db
            .query_row(
                "DELETE FROM entry WHERE id = ?1 AND user_id = ?2 RETURNING analysis_id, revision",
                [id, user],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        if shown.is_some_and(|shown| shown != revision) {
            // An error takes the deletion back.
            return Err(AppError::Doubt {
                code: "entry_changed",
                message: "Jídlo se mezitím změnilo, proto se nesmazalo.".to_owned(),
            });
        }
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
        let analysis = match self.touch_entry(user, id, revision)? {
            Some(analysis) => analysis,
            None => {
                let analysis = self.add_empty_analysis(user, now)?;
                self.db.execute(
                    "UPDATE entry SET analysis_id = ?2 WHERE id = ?1",
                    [id, analysis],
                )?;
                analysis
            }
        };
        let entry = self.entry(user, id)?;
        if restart.correction.is_some() && entry.items.is_empty() {
            return Err(AppError::invalid("Tenhle záznam ještě nemá hodnoty."));
        }
        self.restart_analysis(user, analysis, restart, budget, now)
    }

    pub fn skip_question(&self, user: i64, id: i64, revision: i64) -> Result<(), AppError> {
        match self.touch_entry(user, id, revision)? {
            Some(analysis) => self.drop_question(analysis),
            None => Ok(()),
        }
    }

    /// Decides about the product read from a package. It is not offered again.
    pub fn decide_label(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        decision: &LabelDecision,
    ) -> Result<Option<Food>, AppError> {
        self.touch_entry(user, id, revision)?;
        let label = self.entry(user, id)?.label.ok_or_else(AppError::stale)?;
        self.set_label(id, None)?;
        let save = || self.save_label(user, &label, decision.unit, decision.code.as_deref());
        decision.save.then(save).transpose()
    }

    pub(super) fn set_proposals(&self, entry: i64, proposals: &[Proposal]) -> Result<(), AppError> {
        let proposals = (!proposals.is_empty()).then_some(Json(proposals));
        self.db.execute(
            "UPDATE entry SET proposals = ?2 WHERE id = ?1",
            params![entry, proposals],
        )?;
        Ok(())
    }

    /// Puts the better values of the item at `position` in the entry, or
    /// refuses them. They are not proposed for it again.
    pub fn decide_proposal(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        position: usize,
        apply: bool,
    ) -> Result<(), AppError> {
        self.touch_entry(user, id, revision)?;
        let Entry {
            mut items,
            mut proposals,
            analysis,
            mut before_correction,
            ..
        } = self.entry(user, id)?;
        // Its answer would overwrite the values.
        if analysis.is_some_and(|analysis| analysis.is_under_way()) {
            return Err(AppError::conflict("Rozbor ještě běží. Počkej, až skončí."));
        }
        let place = proposals
            .iter()
            .position(|proposal| proposal.position == position)
            .ok_or_else(AppError::stale)?;
        let proposal = proposals.remove(place);
        let item = proposal.item(&items);
        if let Some((stored, better)) = items.get_mut(position).zip(item.filter(|_| apply)) {
            *stored = better;
            self.set_items(id, &items)?;
            self.set_whose(id, Some(Whose::ByHand))?;
            before_correction = None;
        } else if let Some(before) = &mut before_correction {
            before.refuse(&proposal);
        }
        self.set_before_correction(id, before_correction.as_ref())?;
        self.set_proposals(id, &proposals)
    }

    /// The user adds so much fat to one whole portion, instead of what was added
    /// before, or takes it back with `None`. To be run atomically.
    pub fn say_added_fat(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        grams: Option<f64>,
    ) -> Result<(), AppError> {
        self.touch_entry(user, id, revision)?;
        let entry = self.entry(user, id)?;
        // Its answer would overwrite it.
        if entry
            .analysis
            .is_some_and(|analysis| analysis.is_under_way())
        {
            return Err(AppError::conflict("Rozbor ještě běží. Počkej, až skončí."));
        }
        let fat = AddedFat::new(grams.unwrap_or_default()).map_err(AppError::Invalid)?;
        let mut items = added_fat::others(&entry.items);
        if fat.is_some() && entry.items.is_empty() {
            return Err(AppError::invalid("Jídlo zatím nemá žádné položky."));
        }
        // Nothing would be left of a meal that the user has reduced to it.
        if fat.is_none() && items.is_empty() && !entry.items.is_empty() {
            return Err(AppError::invalid(
                "Nic jiného v\u{a0}tomhle jídle není. Smaž celý záznam.",
            ));
        }
        items.extend(fat.map(|fat| fat.item(entry.portion)));
        self.set_items(id, &items)?;
        self.set_added_fat(id, fat.as_ref())?;
        self.set_before_correction(id, None)
    }

    pub(super) fn entry_of_analysis(&self, analysis: i64) -> Result<Entry, AppError> {
        let (user, id) = self.db.query_row(
            "SELECT user_id, id FROM entry WHERE analysis_id = ?1",
            [analysis],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        self.entry(user, id)
    }

    /// Stores an estimate in the entry that waits for it.
    pub(super) fn fill_entry(
        &self,
        user: i64,
        analysis: i64,
        meal: &MealEstimate,
    ) -> Result<(), AppError> {
        // What the user added is in the meal whatever a new estimate says.
        let old = self.entry_of_analysis(analysis)?;
        let (id, fat) = (old.id, old.added_fat.as_ref());
        let flags = meal.flags.as_ref();
        self.set_estimate(id, meal, flags, meal.label.as_ref(), fat)?;
        self.set_whose(id, Some(Whose::Found))?;
        self.set_proposals(id, &self.proposals_for(user, &meal.items)?)?;
        self.offer_way_back(old, true)
    }

    /// The entry is another one then, and what there was to go back to is gone.
    pub(super) fn set_estimate(
        &self,
        id: i64,
        meal: &MealEstimate,
        flags: Option<&Flags>,
        label: Option<&Label>,
        fat: Option<&AddedFat>,
    ) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET revision = revision + 1, title = ?2,
                flags_said = flags_said AND flags = ?3, flags = ?3, confidence = ?4,
                label = ?5, portion = 1, before_correction = NULL, unknown = '[]'
             WHERE id = ?1",
            params![
                id,
                meal.title,
                Json(flags),
                Word(meal.confidence),
                label.map(Json)
            ],
        )?;
        let mut items = meal.items.clone();
        items.extend(fat.map(|fat| fat.item(1.0)));
        self.set_items(id, &items)?;
        self.set_added_fat(id, fat)
    }

    /// Goes through the entries with values in the order they were eaten,
    /// keeping none of them.
    pub fn each_eaten(
        &self,
        user: i64,
        from: Date,
        to: Date,
        mut with: impl FnMut(Eaten),
    ) -> Result<(), AppError> {
        let mut entries = self.db.prepare_cached(&format!(
            "SELECT entry.id, entry.date, entry.time, meal, title, flags,
                json_group_array(name ORDER BY kcal DESC, position) FILTER (WHERE NOT added),
                trouble.id, portion,
                max(code IS NOT NULL), max(code IS NOT NULL AND fat_high > fat),
                unknown <> '[]', {SUMS}
             FROM entry JOIN item ON item.entry_id = entry.id
                LEFT JOIN trouble ON trouble.entry_id = entry.id
             WHERE entry.user_id = ?1 AND entry.date BETWEEN ?2 AND ?3
             GROUP BY entry.date, entry.time, entry.id
             ORDER BY entry.date, entry.time, entry.id"
        ))?;
        let entries = entries.query_map(params![user, Word(from), Word(to)], |row| {
            Ok(Eaten {
                id: row.get(0)?,
                when: When {
                    date: row.get::<_, Word<_>>(1)?.0,
                    time: row.get::<_, Word<_>>(2)?.0,
                    meal: row.get::<_, Word<_>>(3)?.0,
                },
                title: row.get(4)?,
                flags: row.get::<_, Json<_>>(5)?.0,
                names: row.get::<_, Json<_>>(6)?.0,
                trouble: row.get(7)?,
                portion: row.get(8)?,
                from_package: row.get(9)?,
                doubted: row.get(10)?,
                incomplete: row.get(11)?,
                values: read_sums(row, 12)?,
            })
        })?;
        for entry in entries {
            with(entry?);
        }
        Ok(())
    }

    /// Goes through the items of the entries, those of the same name after each
    /// other, keeping none of them.
    /// Without the added fat, which is no food of its own.
    pub fn each_item(
        &self,
        user: i64,
        from: Date,
        to: Date,
        mut with: impl FnMut(EatenItem),
    ) -> Result<(), AppError> {
        let mut items = self.db.prepare_cached(
            "SELECT entry.date, meal, name, grams, kcal
             FROM entry JOIN item ON item.entry_id = entry.id
             WHERE entry.user_id = ?1 AND entry.date BETWEEN ?2 AND ?3 AND NOT added
             ORDER BY name",
        )?;
        let items = items.query_map(params![user, Word(from), Word(to)], |row| {
            Ok(EatenItem {
                date: row.get::<_, Word<_>>(0)?.0,
                meal: row.get::<_, Word<_>>(1)?.0,
                name: row.get(2)?,
                grams: row.get(3)?,
                kcal: row.get(4)?,
            })
        })?;
        for item in items {
            with(item?);
        }
        Ok(())
    }

    // ── sums ───────────────────────────────────────────────────────────────

    /// How many entries there are of each day that has some.
    pub fn count_entries(
        &self,
        user: i64,
        from: Date,
        to: Date,
    ) -> Result<Vec<(Date, u32)>, AppError> {
        Ok(self
            .db
            .prepare_cached(COUNTS)?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok((row.get::<_, Word<_>>(0)?.0, row.get(1)?))
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Only days with an entry.
    pub fn days(&self, user: i64, from: Date, to: Date) -> Result<Vec<DayValues>, AppError> {
        let [breakfast, lunch, dinner] = Meal::MAIN.map(Word);
        // An entry without items has one row, with no item in it. A late
        // breakfast next to a breakfast is still one.
        let days = self
            .db
            .prepare_cached(&format!(
                "SELECT date, {SUMS},
                    count(DISTINCT CASE WHEN entry_id IS NULL OR unknown <> '[]' THEN id END),
                    count(entry_id) > 0,
                    count(DISTINCT CASE WHEN meal IN (?4, ?5, ?6) THEN meal WHEN meal = ?7 THEN ?4 END),
                    total(CASE WHEN saturated_fat IS NOT NULL THEN fat END),
                    total(CASE WHEN sugars IS NOT NULL THEN carbs END),
                    total(CASE WHEN salt IS NOT NULL THEN kcal END)
                 FROM entry LEFT JOIN item ON entry_id = id
                 WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY date ORDER BY date"
            ))?
            .query_map(
                params![user, Word(from), Word(to), breakfast, lunch, dinner, Word(Meal::LATE_BREAKFAST)],
                |row| {
                    Ok(DayValues {
                        date: row.get::<_, Word<_>>(0)?.0,
                        values: read_sums(row, 1)?,
                        missing: row.get(SUM_COLUMNS + 1)?,
                        known: row.get(SUM_COLUMNS + 2)?,
                        main_meals: row.get(SUM_COLUMNS + 3)?,
                        told: Told {
                            fat: row.get(SUM_COLUMNS + 4)?,
                            carbs: row.get(SUM_COLUMNS + 5)?,
                            kcal: row.get(SUM_COLUMNS + 6)?,
                        },
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(days)
    }

    /// The titles that brought the most fat. When only the upper estimate is
    /// high, a third of it counts: so nothing doubtful is left out, and usual
    /// estimates are in the order of the likely fat.
    pub fn fat_sources(&self, user: i64, from: Date, to: Date) -> Result<Vec<FatSource>, AppError> {
        // With max() SQLite takes the id and the day from the row it is in.
        let sources = self
            .db
            .prepare_cached(
                "SELECT title, sum(fat), sum(fat_high), count(*), id, date, max(fat_high),
                    total(incomplete) > 0
                 FROM (
                    SELECT id, date, title, sum(fat) AS fat, sum(fat_high) AS fat_high,
                        unknown <> '[]' AS incomplete
                    FROM entry JOIN item ON entry_id = id
                    WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY id
                 )
                 GROUP BY title HAVING sum(fat) > 0 OR sum(fat_high) > 3
                 ORDER BY max(sum(fat), sum(fat_high) / 3) DESC, title LIMIT ?4",
            )?
            .query_map(params![user, Word(from), Word(to), FAT_SOURCES], |row| {
                Ok(FatSource {
                    title: row.get(0)?,
                    fat: tenths(row.get(1)?),
                    fat_high: tenths(row.get(2)?),
                    count: row.get(3)?,
                    incomplete: row.get(7)?,
                    entry: Fattest {
                        id: row.get(4)?,
                        date: row.get::<_, Word<_>>(5)?.0,
                    },
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sources)
    }

    /// The last day up to `today` with an entry.
    pub fn last_day(&self, user: i64, today: Date) -> Result<Option<Date>, AppError> {
        let last: Option<Word<_>> = self
            .db
            .prepare_cached("SELECT max(date) FROM entry WHERE user_id = ?1 AND date <= ?2")?
            .query_row(params![user, Word(today)], |row| row.get(0))?;
        Ok(last.map(|day| day.0))
    }

    pub fn photo_of_entry(&self, id: i64) -> Result<Option<PhotoView>, AppError> {
        let analysis: Option<i64> = self
            .db
            .prepare_cached("SELECT analysis_id FROM entry WHERE id = ?1")?
            .query_row([id], |row| row.get(0))?;
        Ok(match analysis {
            Some(analysis) => self.analysis(analysis)?.photo,
            None => None,
        })
    }

    /// What was eaten most often in these days, of the same count the latest
    /// first, each with the values it was eaten with the last time. With a
    /// `name` only that one.
    pub fn recent_items(
        &self,
        user: i64,
        from: Date,
        to: Date,
        limit: u32,
        name: Option<&str>,
    ) -> Result<Vec<RecentItem>, AppError> {
        // With max() SQLite takes the other columns from the row it is in.
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {ITEM_START}, {VALUES}, {ITEM_END}, count, flags,
                    (SELECT count(*) FROM item WHERE entry_id = eaten.entry_id)
                 FROM (
                    SELECT item.*, flags, position AS place, count(DISTINCT entry_id) AS count,
                        max(date || time || printf('%019d', entry_id)) AS last
                    FROM item JOIN entry ON id = entry_id
                    WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 AND NOT added
                        AND (?5 IS NULL OR name = ?5)
                    GROUP BY name
                    ORDER BY count DESC, last DESC, place LIMIT ?4
                 ) AS eaten ORDER BY count DESC, last DESC, place"
            ))?
            .query_map(params![user, Word(from), Word(to), limit, name], |row| {
                let flags = row.get::<_, Json<Option<Flags>>>(ITEM_COLUMNS + 1)?.0;
                let alone = row.get::<_, i64>(ITEM_COLUMNS + 2)? == 1;
                Ok(RecentItem {
                    item: read_item(row)?,
                    // Nobody knows which of several items a flag is about.
                    flags: flags.filter(|flags| alone || flags.is_empty()),
                    count: row.get(ITEM_COLUMNS)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::details::Details;
    use crate::estimate::Estimate;

    #[test]
    fn counting_reads_only_an_index() {
        let counts = Store::in_memory().expect("a store").plan(COUNTS);
        assert!(
            counts.contains("USING COVERING INDEX entry_day"),
            "{counts}"
        );
    }

    /// What repeats before troubles, and what an entry is mostly of, is told
    /// by these names.
    #[test]
    fn added_fat_counts_but_is_not_among_the_names() {
        let store = Store::in_memory().expect("a store");
        let user = store.add_first_admin("eva", "-", 0).expect("a user");
        let day = Date::constant(2026, 3, 1);
        let noon = "12:00".parse().expect("a time");
        let when = When::new(day, noon, Meal::Lunch, day).expect("a date");
        let input = Input {
            note: "salát".to_owned(),
            photos: Vec::new(),
        };
        let budget = Budget { day, limit: 10 };
        store
            .add_entry_to_analyse(user, "entry-key", when, &input, budget, 0)
            .expect("an entry");
        let job = store
            .next_job(budget, None)
            .expect("a job")
            .job
            .expect("the entry");
        let values = RawValues {
            kcal: 20.0,
            protein: 1.0,
            carbs: 3.0,
            fat: 0.0,
            fat_high: None,
            fiber: 1.0,
            details: Details::UNKNOWN.into(),
        };
        let salad = MealEstimate {
            title: "Salát".to_owned(),
            items: vec![Item::checked("salát", 100.0, &values).expect("an item")],
            flags: None,
            confidence: Confidence::Medium,
            question: None,
            label: None,
        };
        store
            .finish_job(&job.id, &Ok(Estimate::Meal(salad)))
            .expect("stored");
        let mut id = 0;
        store
            .each_eaten(user, day, day, |entry| id = entry.id)
            .expect("the entry");
        let revision = store.entry(user, id).expect("the entry").revision;
        store
            .say_added_fat(user, id, revision, Some(10.0))
            .expect("added");
        let mut eaten = Vec::new();
        store
            .each_eaten(user, day, day, |entry| eaten.push(entry))
            .expect("the entries");
        assert_eq!(eaten.len(), 1);
        assert_eq!(eaten[0].names, ["salát"]);
        assert_eq!(
            (eaten[0].values.kcal, eaten[0].values.fat_high),
            (110.0, 10.0)
        );
        let mut items = Vec::new();
        store
            .each_item(user, day, day, |item| items.push(item))
            .expect("the items");
        assert_eq!(items.len(), 1);
        assert_eq!(
            (items[0].date, items[0].meal, items[0].name.as_str()),
            (day, Meal::Lunch, "salát")
        );
        assert_eq!((items[0].grams, items[0].kcal), (100.0, 20.0));
    }
}
