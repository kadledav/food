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
    /// The last step of time whose code was used.
    pub used: i64,
    pub recovery_left: u32,
    /// The number of the present set of recovery codes.
    pub recovery_set: u32,
}

impl Store {
    pub fn second_step(&self, user: i64) -> Result<Option<SecondStep>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT secret, active, used,
                        (SELECT count(*) FROM recovery_code WHERE user_id = ?1), recovery_set
                 FROM second_step WHERE user_id = ?1",
            )?
            .query_row([user], |row| {
                Ok(SecondStep {
                    secret: Secret::from_bytes(row.get::<_, [u8; SECRET_BYTES]>(0)?),
                    active: row.get(1)?,
                    used: row.get(2)?,
                    recovery_left: row.get(3)?,
                    recovery_set: row.get(4)?,
                })
            })
            .optional()?)
    }

    /// Keeps a secret that waits for its first code, instead of any before.
    pub fn start_second_step(&self, user: i64, secret: &Secret) -> Result<(), AppError> {
        self.remove_second_step(user)?;
        self.db.execute(
            "INSERT INTO second_step (user_id, secret) VALUES (?1, ?2)",
            params![user, secret.bytes()],
        )?;
        Ok(())
    }

    pub fn activate_second_step(&self, user: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE second_step SET active = 1 WHERE user_id = ?1",
            [user],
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

    /// Uses up a recovery code; false when there is none like that.
    pub fn use_recovery_code(&self, user: i64, digest: &str) -> Result<bool, AppError> {
        let used = self.db.execute(
            "DELETE FROM recovery_code WHERE user_id = ?1 AND digest = ?2",
            params![user, digest],
        )?;
        Ok(used == 1)
    }

    /// Those from before are gone. To be run atomically.
    pub fn set_recovery_codes(&self, user: i64, digests: &[String]) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM recovery_code WHERE user_id = ?1", [user])?;
        self.db.execute(
            "UPDATE second_step SET recovery_set = recovery_set + 1 WHERE user_id = ?1",
            [user],
        )?;
        for digest in digests {
            self.db.execute(
                "INSERT INTO recovery_code (user_id, digest) VALUES (?1, ?2)",
                params![user, digest],
            )?;
        }
        Ok(())
    }

    /// The password is enough again. Recovery codes go with it.
    pub fn remove_second_step(&self, user: i64) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM second_step WHERE user_id = ?1", [user])?;
        Ok(())
    }
}
