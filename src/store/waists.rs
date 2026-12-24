//! What the waist measured.

use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::Store;
use super::columns::Word;
use super::known::Known;
use crate::error::AppError;
use crate::nutrition::tenths;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Waist {
    pub date: Date,
    pub cm: f64,
    pub revision: i64,
}

impl Store {
    pub fn waists(&self, user: i64, from: Date, to: Date) -> Result<Vec<Waist>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT date, cm, revision FROM waist
                 WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3 ORDER BY date",
            )?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok(Waist {
                    date: row.get::<_, Word<_>>(0)?.0,
                    cm: row.get(1)?,
                    revision: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// One a day; the last one stays. `false` when a page that says what it
    /// knew sends the one that is there already. To be run atomically.
    pub fn set_waist(
        &self,
        user: i64,
        date: Date,
        cm: f64,
        known: Known,
    ) -> Result<bool, AppError> {
        if !(40.0..=250.0).contains(&cm) || !(2000..=2100).contains(&date.year()) {
            return Err(AppError::invalid("Pas musí být 40 až 250 cm."));
        }
        let cm = tenths(cm);
        let replaces = self.may_replace_waist(user, date, Some(cm), known)?;
        if replaces {
            self.db.execute(
                "INSERT INTO waist (user_id, date, cm) VALUES (?1, ?2, ?3)
                 ON CONFLICT DO UPDATE SET cm = excluded.cm, revision = revision + 1",
                params![user, Word(date), cm],
            )?;
        }
        Ok(replaces)
    }

    /// To be run atomically.
    pub fn remove_waist(&self, user: i64, date: Date, known: Known) -> Result<(), AppError> {
        if self.may_replace_waist(user, date, None, known)? {
            self.db.execute(
                "DELETE FROM waist WHERE user_id = ?1 AND date = ?2",
                params![user, Word(date)],
            )?;
        }
        Ok(())
    }

    fn may_replace_waist(
        &self,
        user: i64,
        date: Date,
        wanted: Option<f64>,
        known: Known,
    ) -> Result<bool, AppError> {
        let stored: Option<f64> = self
            .db
            .prepare_cached("SELECT cm FROM waist WHERE user_id = ?1 AND date = ?2")?
            .query_row(params![user, Word(date)], |row| row.get(0))
            .optional()?;
        known
            .replaces(stored, wanted)
            .map_err(|_| AppError::WaistChanged(stored))
    }
}
