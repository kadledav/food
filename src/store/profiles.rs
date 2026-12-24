//! Profiles and weights.

use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::{Json, Word};
use crate::error::AppError;
use crate::nutrition::tenths;
use crate::profile::Profile;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Weight {
    pub date: Date,
    pub kg: f64,
}

/// The weight of a day that the page knew when the user changed it.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(from = "Option<f64>")]
pub enum KnownWeight {
    /// The page did not say.
    #[default]
    Untold,
    Nothing,
    Kg(f64),
}

impl From<Option<f64>> for KnownWeight {
    fn from(kg: Option<f64>) -> Self {
        kg.map_or(Self::Nothing, Self::Kg)
    }
}

/// What was decided about proposals of energy.
#[derive(Debug, Clone, Copy, Default)]
pub struct EnergyChoice {
    pub quiet_until: Option<Date>,
    /// Older days were judged already.
    pub counts_from: Option<Date>,
}

impl Store {
    /// With its revision, 0 when nothing was saved yet.
    pub fn profile(&self, user: i64) -> Result<(i64, Profile), AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT revision, data FROM profile WHERE user_id = ?1")?
            .query_row([user], |row| Ok((row.get(0)?, row.get::<_, Json<_>>(1)?.0)))
            .optional()?
            .unwrap_or_default())
    }

    /// The one that the page showed: an error when it is another one by now.
    pub fn profile_at(&self, user: i64, revision: i64) -> Result<Profile, AppError> {
        let (stored, profile) = self.profile(user)?;
        if stored == revision {
            Ok(profile)
        } else {
            Err(AppError::stale())
        }
    }

    /// To be run atomically.
    pub fn set_profile(&self, user: i64, revision: i64, profile: &Profile) -> Result<(), AppError> {
        let old = self.profile_at(user, revision)?;
        profile.check()?;
        self.db.execute(
            "INSERT INTO profile (user_id, revision, data) VALUES (?1, 1, ?2)
             ON CONFLICT DO UPDATE SET revision = revision + 1, data = excluded.data",
            params![user, Json(&profile.instead_of(&old))],
        )?;
        Ok(())
    }

    pub fn energy_choice(&self, user: i64) -> Result<EnergyChoice, AppError> {
        Ok(self
            .db
            .query_row(
                "SELECT quiet_until, counts_from FROM energy_choice WHERE user_id = ?1",
                [user],
                |row| {
                    let day = |column| {
                        let day: Option<Word<Date>> = row.get(column)?;
                        Ok::<_, rusqlite::Error>(day.map(|Word(day)| day))
                    };
                    Ok(EnergyChoice {
                        quiet_until: day(0)?,
                        counts_from: day(1)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }

    pub fn pause_energy(&self, user: i64, until: Date) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO energy_choice (user_id, quiet_until) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET quiet_until = excluded.quiet_until",
            params![user, Word(until)],
        )?;
        Ok(())
    }

    pub fn count_energy_from(&self, user: i64, day: Date) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO energy_choice (user_id, counts_from) VALUES (?1, ?2)
             ON CONFLICT DO UPDATE SET counts_from = excluded.counts_from",
            params![user, Word(day)],
        )?;
        Ok(())
    }

    pub fn weights(&self, user: i64, from: Date, to: Date) -> Result<Vec<Weight>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT date, kg FROM weight WHERE user_id = ?1 AND date BETWEEN ?2 AND ?3
                 ORDER BY date",
            )?
            .query_map(params![user, Word(from), Word(to)], |row| {
                Ok(Weight {
                    date: row.get::<_, Word<_>>(0)?.0,
                    kg: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// The weight known on that day, or else the first one after it.
    pub fn weight_on(&self, user: i64, date: Date) -> Result<Option<f64>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT kg FROM weight WHERE user_id = ?1
                 ORDER BY date > ?2, CASE WHEN date > ?2 THEN date END, date DESC LIMIT 1",
            )?
            .query_row(params![user, Word(date)], |row| row.get(0))
            .optional()?)
    }

    /// One weight a day; the last one stays. `false` when a page that says what
    /// it knew sends the one that is there already. To be run atomically.
    pub fn set_weight(
        &self,
        user: i64,
        date: Date,
        kg: f64,
        known: KnownWeight,
    ) -> Result<bool, AppError> {
        if !(20.0..=400.0).contains(&kg) || !(2000..=2100).contains(&date.year()) {
            return Err(AppError::invalid("Váha musí být 20 až 400 kg."));
        }
        let kg = tenths(kg);
        if self.is_weight(user, date, Some(kg), known)? {
            return Ok(false);
        }
        self.db.execute(
            "INSERT OR REPLACE INTO weight (user_id, date, kg) VALUES (?1, ?2, ?3)",
            params![user, Word(date), kg],
        )?;
        Ok(true)
    }

    /// Is the weight of the day `wanted` already? An error when it is neither
    /// that nor what the page knew.
    fn is_weight(
        &self,
        user: i64,
        date: Date,
        wanted: Option<f64>,
        known: KnownWeight,
    ) -> Result<bool, AppError> {
        let known = match known {
            KnownWeight::Untold => return Ok(false),
            KnownWeight::Nothing => None,
            KnownWeight::Kg(kg) => Some(tenths(kg)),
        };
        let stored: Option<f64> = self
            .db
            .prepare_cached("SELECT kg FROM weight WHERE user_id = ?1 AND date = ?2")?
            .query_row(params![user, Word(date)], |row| row.get(0))
            .optional()?;
        if stored == wanted {
            Ok(true)
        } else if stored == known {
            Ok(false)
        } else {
            Err(AppError::WeightChanged(stored))
        }
    }

    /// To be run atomically.
    pub fn remove_weight(&self, user: i64, date: Date, known: KnownWeight) -> Result<(), AppError> {
        if self.is_weight(user, date, None, known)? {
            return Ok(());
        }
        self.db.execute(
            "DELETE FROM weight WHERE user_id = ?1 AND date = ?2",
            params![user, Word(date)],
        )?;
        Ok(())
    }
}
