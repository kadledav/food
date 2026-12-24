//! Troubles after a meal, or without one.

use jiff::civil::{Date, DateTime};
use jiff::{ToSpan, Zoned};
use rusqlite::{OptionalExtension, Row, ToSql, params, params_from_iter};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::Word;
use super::entries::When;
use super::keys::{Made, key_taken};
use crate::error::AppError;
use crate::meal::Clock;
use crate::nutrition::tenths;
use crate::present;
use crate::text::{fits, tidy};

const MAX_NOTE_CHARS: usize = 200;
const MAX_HOURS: f64 = 48.0;
/// Of `About::strength`.
pub const STRONGEST: u8 = 3;
/// Without a meal, in one day.
const MAX_A_DAY: i64 = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trouble {
    pub id: i64,
    pub revision: i64,
    /// The meal that was marked, if any.
    pub entry_id: Option<i64>,
    /// When it came: with a meal so many hours after it.
    pub date: Date,
    pub time: Clock,
    /// When it was written or changed the last time, in seconds since 1970.
    /// Unknown without a key of the request, and after the key is forgotten.
    pub written: Option<i64>,
    #[serde(flatten)]
    pub about: About,
}

/// What the user says about a trouble.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    pub strength: Option<u8>,
    /// After the meal; `None` without one.
    pub hours: Option<f64>,
    pub note: String,
}

impl Trouble {
    pub fn at(&self) -> DateTime {
        self.time.on(self.date)
    }
}

impl About {
    fn checked(&self, with_meal: bool) -> Result<Self, AppError> {
        let note = tidy(&self.note);
        if !fits(&note, MAX_NOTE_CHARS) {
            return Err(AppError::invalid(format!(
                "Poznámka může mít nejvýš {MAX_NOTE_CHARS} znaků."
            )));
        }
        if self.strength.is_some_and(|n| !(1..=STRONGEST).contains(&n)) {
            return Err(AppError::invalid(format!(
                "Síla potíží musí být 1 až {STRONGEST}."
            )));
        }
        let hours = self.hours.filter(|_| with_meal);
        if hours.is_some_and(|hours| !(0.0..=MAX_HOURS).contains(&hours)) {
            return Err(AppError::invalid(format!(
                "Potíže můžou přijít 0 až {MAX_HOURS} hodin po jídle."
            )));
        }
        Ok(Self {
            strength: self.strength,
            hours: hours.map(tenths),
            note,
        })
    }

    /// Nobody knows of a trouble that is yet to come after a meal `eaten`.
    fn not_after(mut self, eaten: DateTime, now: &Zoned) -> Result<Self, AppError> {
        let Some(hours) = self.hours.filter(|hours| *hours > 0.0) else {
            return Ok(self);
        };
        let Some(passed) = present::minutes_since(eaten, now) else {
            return Ok(self);
        };
        let after = (hours * 60.0).round() as i64;
        if after > passed + ROUNDED_MINUTES {
            return Err(AppError::invalid(
                "Tolik hodin od jídla ještě neuběhlo. Zkontroluj čas jídla nebo hodiny.",
            ));
        }
        if after > passed {
            // Down, not to be over again.
            self.hours = Some((passed as f64 / 6.0).floor() / 10.0);
        }
        Ok(self)
    }
}

/// So little over the present is only rounding: "two hours ago" after a lunch
/// that was written five minutes late.
const ROUNDED_MINUTES: i64 = 30;

/// What `read_trouble` reads; the day and the time are those of the meal when
/// there is one.
const TROUBLE: &str = "SELECT trouble.id, trouble.revision, entry_id, strength, hours, note,
        coalesce(trouble.date, entry.date) AS day, coalesce(trouble.time, entry.time) AS clock,
        (SELECT max(created) FROM request_key WHERE trouble_id = trouble.id)
     FROM trouble LEFT JOIN entry ON entry.id = entry_id";

fn read_trouble(row: &Row<'_>) -> rusqlite::Result<Trouble> {
    let hours: Option<f64> = row.get(4)?;
    let date = row.get::<_, Word<Date>>(6)?.0;
    let time = row.get::<_, Word<Clock>>(7)?.0;
    // At most two days, in minutes.
    let after = (hours.unwrap_or(0.0) * 60.0).round() as i64;
    let at = time.on(date).saturating_add(after.minutes());
    Ok(Trouble {
        id: row.get(0)?,
        revision: row.get(1)?,
        entry_id: row.get(2)?,
        date: at.date(),
        time: at.time().into(),
        written: row.get(8)?,
        about: About {
            strength: row.get(3)?,
            hours,
            note: row.get(5)?,
        },
    })
}

impl Store {
    pub fn trouble(&self, user: i64, id: i64) -> Result<Trouble, AppError> {
        self.one_trouble("trouble.id = ?1 AND trouble.user_id = ?2", [id, user])?
            .ok_or(AppError::NotFound)
    }

    pub(super) fn trouble_of_entry(&self, entry: i64) -> Result<Option<Trouble>, AppError> {
        self.one_trouble("entry_id = ?1", [entry])
    }

    fn one_trouble<const N: usize>(
        &self,
        condition: &str,
        ids: [i64; N],
    ) -> Result<Option<Trouble>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!("{TROUBLE} WHERE {condition}"))?
            .query_row(params_from_iter(ids), read_trouble)
            .optional()?)
    }

    fn many_troubles(
        &self,
        condition: &str,
        values: &[&dyn ToSql],
    ) -> Result<Vec<Trouble>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!("{TROUBLE} WHERE {condition}"))?
            .query_map(values, read_trouble)?
            .collect::<Result<_, _>>()?)
    }

    /// Of both kinds, by the time they came.
    pub fn troubles(&self, user: i64, from: Date, to: Date) -> Result<Vec<Trouble>, AppError> {
        // Those of a meal may have come two days after it.
        let since = from.saturating_sub(2.days());
        let mut troubles = self.many_troubles(
            "trouble.user_id = ?1 AND day BETWEEN ?2 AND ?3",
            &[&user, &Word(since), &Word(to)],
        )?;
        troubles.retain(|trouble| (from..=to).contains(&trouble.date));
        troubles.sort_by_key(|trouble| (trouble.at(), trouble.id));
        Ok(troubles)
    }

    /// Those without a meal in the order they came, at most `limit` of them,
    /// after the trouble `after`.
    pub fn troubles_without_meal(
        &self,
        user: i64,
        from: Date,
        to: Date,
        after: Option<&Trouble>,
        limit: u32,
    ) -> Result<Vec<Trouble>, AppError> {
        let id = after.map_or(0, |trouble| trouble.id);
        let time = after.map(|trouble| Word(trouble.time));
        let since = Word(after.map_or(from, |trouble| trouble.date));
        self.many_troubles(
            "trouble.user_id = ?1 AND trouble.date BETWEEN ?2 AND ?3
                AND (?4 IS NULL OR (trouble.date, trouble.time, trouble.id) > (?2, ?4, ?5))
             ORDER BY trouble.date, trouble.time, trouble.id LIMIT ?6",
            &[&user, &since, &Word(to), &time, &id, &limit],
        )
    }

    /// Marks an entry, once: one that is marked already stays as it is. To be
    /// run atomically, like all that follow.
    ///
    /// The key belongs only to a request that made the trouble: taking back
    /// another one must not delete what was there before.
    pub fn mark_entry(
        &self,
        user: i64,
        entry: i64,
        key: Option<&str>,
        about: &About,
        now: &Zoned,
    ) -> Result<Trouble, AppError> {
        if let Some(key) = key
            && let Some(trouble) = self.trouble_made_by(user, key, Some(entry))?
        {
            return Ok(trouble);
        }
        let entry = self.entry(user, entry)?;
        if let Some(trouble) = entry.trouble {
            return Ok(trouble);
        }
        let about = about.checked(true)?.not_after(entry.when.at(), now)?;
        self.db.execute(
            "INSERT INTO trouble (user_id, entry_id, strength, hours, note)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user, entry.id, about.strength, about.hours, about.note],
        )?;
        let id = self.db.last_insert_rowid();
        if let Some(key) = key {
            self.remember_key(user, key, Made::Trouble(id), now.timestamp().as_second())?;
        }
        self.trouble(user, id)
    }

    /// Finds what an earlier request with this key made for the same `entry`.
    fn trouble_made_by(
        &self,
        user: i64,
        key: &str,
        entry: Option<i64>,
    ) -> Result<Option<Trouble>, AppError> {
        let made = match self.made_by(user, key)? {
            None => return Ok(None),
            Some(Made::Trouble(id)) => self.trouble(user, id)?,
            Some(_) => return Err(key_taken()),
        };
        if made.entry_id == entry {
            Ok(Some(made))
        } else {
            Err(key_taken())
        }
    }

    /// Writes a trouble that nobody knows the meal of.
    pub fn add_trouble(
        &self,
        user: i64,
        key: &str,
        when: When,
        about: &About,
        now: i64,
    ) -> Result<Trouble, AppError> {
        if let Some(trouble) = self.trouble_made_by(user, key, None)? {
            return Ok(trouble);
        }
        let about = about.checked(false)?;
        self.check_room(user, when.date())?;
        self.db.execute(
            "INSERT INTO trouble (user_id, date, time, strength, note)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                user,
                Word(when.date()),
                Word(when.time()),
                about.strength,
                about.note
            ],
        )?;
        let id = self.db.last_insert_rowid();
        self.remember_key(user, key, Made::Trouble(id), now)?;
        self.trouble(user, id)
    }

    fn check_room(&self, user: i64, date: Date) -> Result<(), AppError> {
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM trouble WHERE user_id = ?1 AND date = ?2",
            params![user, Word(date)],
            |row| row.get(0),
        )?;
        if count >= MAX_A_DAY {
            return Err(AppError::invalid(format!(
                "Na jeden den jde zapsat nejvýš {MAX_A_DAY} potíží."
            )));
        }
        Ok(())
    }

    /// The one that the page showed: an error when it is another one by now.
    pub fn trouble_at(&self, user: i64, id: i64, revision: i64) -> Result<Trouble, AppError> {
        let trouble = self.trouble(user, id)?;
        if trouble.revision == revision {
            Ok(trouble)
        } else {
            Err(AppError::stale())
        }
    }

    /// `when` moves a trouble without a meal; that of a meal moves with it.
    pub fn change_trouble(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        when: Option<When>,
        about: &About,
        now: &Zoned,
    ) -> Result<Trouble, AppError> {
        let stored = self.trouble_at(user, id, revision)?;
        let mut about = about.checked(stored.entry_id.is_some())?;
        if let Some(entry) = stored
            .entry_id
            .filter(|_| about.hours != stored.about.hours)
        {
            about = about.not_after(self.entry(user, entry)?.when.at(), now)?;
        }
        self.db.execute(
            "UPDATE trouble SET revision = revision + 1, strength = ?2, hours = ?3, note = ?4
             WHERE id = ?1",
            params![id, about.strength, about.hours, about.note],
        )?;
        self.db.execute(
            "UPDATE request_key SET created = ?2 WHERE trouble_id = ?1",
            [id, now.timestamp().as_second()],
        )?;
        if let Some(when) = when.filter(|_| stored.entry_id.is_none()) {
            if when.date() != stored.date {
                self.check_room(user, when.date())?;
            }
            self.db.execute(
                "UPDATE trouble SET date = ?2, time = ?3 WHERE id = ?1",
                params![id, Word(when.date()), Word(when.time())],
            )?;
        }
        self.trouble(user, id)
    }

    pub fn remove_trouble(&self, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            "DELETE FROM trouble WHERE id = ?1 AND user_id = ?2",
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_after_a_meal_are_those_that_really_passed() {
        let night = "2027-10-31T02:35:00+01:00[Europe/Prague]";
        let now: Zoned = night.parse().expect("a time");
        let after = |hours: f64, eaten: &str| {
            let about = About {
                hours: Some(hours),
                ..About::default()
            };
            let judged = about.not_after(eaten.parse().expect("a time"), &now);
            judged.ok().and_then(|about| about.hours)
        };
        // The clock shows 2:35 for the second time.
        assert_eq!(after(1.0, "2027-10-31T02:30:00"), Some(1.0));
        assert_eq!(after(2.0, "2027-10-31T01:30:00"), Some(2.0));
        assert_eq!(after(2.0, "2027-10-31T02:30:00"), None);
        // Half an hour more is only rounding, and it is rounded back.
        assert_eq!(after(1.5, "2027-10-31T02:30:00"), Some(1.0));
        // A meal of tomorrow: this clock is behind and knows nothing.
        assert_eq!(after(1.0, "2027-11-01T12:00:00"), Some(1.0));
    }
}
