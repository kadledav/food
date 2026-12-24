//! The second step of logging in: the shared secret of each account and the
//! digests of its recovery codes.

use rusqlite::{OptionalExtension, params};

use super::Store;
use crate::error::AppError;
use crate::totp::{SECRET_BYTES, Secret};

/// No `Debug`: the secret must not end up in a log.
pub struct SecondStep {
    pub secret: Secret,
    /// Is it asked for? Else it still waits for its first right code.
    pub active: bool,
    /// Since when it is on; before that when the secret was given out.
    pub started: i64,
    /// The last step of time whose code was used.
    pub used: i64,
    pub recovery_left: u32,
    /// The number of the present set of recovery codes.
    pub recovery_set: u32,
    /// Has somebody said that they have them?
    pub recovery_seen: bool,
}

impl Store {
    pub fn second_step(&self, user: i64) -> Result<Option<SecondStep>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT secret, active, used,
                        (SELECT count(*) FROM recovery_code WHERE user_id = ?1), recovery_set,
                        started, recovery_seen
                 FROM second_step WHERE user_id = ?1",
            )?
            .query_row([user], |row| {
                Ok(SecondStep {
                    secret: Secret::from_bytes(row.get::<_, [u8; SECRET_BYTES]>(0)?),
                    active: row.get(1)?,
                    used: row.get(2)?,
                    recovery_left: row.get(3)?,
                    recovery_set: row.get(4)?,
                    started: row.get(5)?,
                    recovery_seen: row.get(6)?,
                })
            })
            .optional()?)
    }

    /// Keeps a secret that waits for its first code, instead of any before.
    pub fn start_second_step(&self, user: i64, secret: &Secret, now: i64) -> Result<(), AppError> {
        self.remove_second_step(user)?;
        self.db.execute(
            "INSERT INTO second_step (user_id, secret, started) VALUES (?1, ?2, ?3)",
            params![user, secret.bytes(), now],
        )?;
        Ok(())
    }

    /// Whose is on?
    pub fn users_with_second_step(&self) -> Result<Vec<i64>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT user_id FROM second_step WHERE active = 1")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    pub fn activate_second_step(&self, user: i64, now: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE second_step SET active = 1, started = ?2 WHERE user_id = ?1",
            [user, now],
        )?;
        Ok(())
    }

    /// Uses up the code of a step of time and all before it; false when that
    /// has happened already.
    pub fn use_step(&self, user: i64, step: i64) -> Result<bool, AppError> {
        let used = self.db.execute(
            "UPDATE second_step SET used = ?2 WHERE user_id = ?1 AND used < ?2",
            params![user, step],
        )?;
        Ok(used == 1)
    }

    /// Uses up a recovery code; false when there is none like that. Whoever has
    /// one has seen them.
    pub fn use_recovery_code(&self, user: i64, digest: &str) -> Result<bool, AppError> {
        let used = self.db.execute(
            "DELETE FROM recovery_code WHERE user_id = ?1 AND digest = ?2",
            params![user, digest],
        )?;
        if used == 1 {
            self.db.execute(
                "UPDATE second_step SET recovery_seen = 1 WHERE user_id = ?1",
                [user],
            )?;
        }
        Ok(used == 1)
    }

    /// Somebody has the recovery codes of this set; false when it is not the
    /// present one.
    pub fn see_recovery_codes(&self, user: i64, set: u32) -> Result<bool, AppError> {
        let seen = self.db.execute(
            "UPDATE second_step SET recovery_seen = 1
             WHERE user_id = ?1 AND recovery_set = ?2 AND active = 1",
            params![user, set],
        )?;
        Ok(seen == 1)
    }

    /// Those from before are gone, and nobody has seen the new ones yet. Returns
    /// the number of the set. To be run atomically.
    pub fn set_recovery_codes(&self, user: i64, digests: &[String]) -> Result<u32, AppError> {
        self.db
            .execute("DELETE FROM recovery_code WHERE user_id = ?1", [user])?;
        let set = self.db.query_row(
            "UPDATE second_step SET recovery_set = recovery_set + 1, recovery_seen = 0
             WHERE user_id = ?1 RETURNING recovery_set",
            [user],
            |row| row.get(0),
        )?;
        for digest in digests {
            self.db.execute(
                "INSERT INTO recovery_code (user_id, digest) VALUES (?1, ?2)",
                params![user, digest],
            )?;
        }
        Ok(set)
    }

    /// Whoever began to turn it on has to begin again; one that is on stays.
    pub(super) fn end_started_second_step(&self, user: i64) -> Result<(), AppError> {
        self.db.execute(
            "DELETE FROM second_step WHERE user_id = ?1 AND active = 0",
            [user],
        )?;
        Ok(())
    }

    /// The password is enough again. Recovery codes go with it.
    pub fn remove_second_step(&self, user: i64) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM second_step WHERE user_id = ?1", [user])?;
        Ok(())
    }
}
