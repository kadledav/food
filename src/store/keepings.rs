//! Which weight is kept and what was said about it.

use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};

use super::Store;
use super::columns::Word;
use crate::error::AppError;

/// The weight that a user keeps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kept {
    pub kg: f64,
    pub since: Date,
    /// The weighing at which the user was told that the weight went away.
    pub told: Option<Date>,
}

impl Store {
    /// `None` with another goal, and when nobody knew the weight.
    pub fn kept_weight(&self, user: i64) -> Result<Option<Kept>, AppError> {
        Ok(self
            .db
            .query_row(
                "SELECT kg, since, told FROM keeping WHERE user_id = ?1 AND kg IS NOT NULL",
                [user],
                |row| {
                    Ok(Kept {
                        kg: row.get(0)?,
                        since: row.get::<_, Word<_>>(1)?.0,
                        told: row.get::<_, Option<Word<_>>>(2)?.map(|Word(day)| day),
                    })
                },
            )
            .optional()?)
    }

    pub fn keep_weight(&self, user: i64, kg: f64, since: Date) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO keeping (user_id, kg, since) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET kg = excluded.kg, since = excluded.since, told = NULL",
            params![user, kg, Word(since)],
        )?;
        Ok(())
    }

    pub fn stop_keeping(&self, user: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE keeping SET kg = NULL, since = NULL, told = NULL WHERE user_id = ?1",
            [user],
        )?;
        Ok(())
    }

    /// Never goes back: a request may come late.
    pub fn note_told(&self, user: i64, weighing: Date) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE keeping SET told = ?2
             WHERE user_id = ?1 AND kg IS NOT NULL AND (told IS NULL OR told < ?2)",
            params![user, Word(weighing)],
        )?;
        Ok(())
    }

    /// The target weight at which keeping it was refused.
    pub fn refused_keeping(&self, user: i64) -> Result<Option<f64>, AppError> {
        Ok(self
            .db
            .query_row(
                "SELECT refused_kg FROM keeping WHERE user_id = ?1",
                [user],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    pub fn refuse_keeping(&self, user: i64, target_kg: f64) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO keeping (user_id, refused_kg) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET refused_kg = excluded.refused_kg",
            params![user, target_kg],
        )?;
        Ok(())
    }
}
