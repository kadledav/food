//! Which Google account opens which account of the app.

use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::Serialize;

use super::{Account, Store};
use crate::error::AppError;

/// What an account has. No `Debug`: the address belongs to a person.
#[derive(Clone, Serialize)]
pub struct GoogleLink {
    pub email: String,
    /// Somebody has logged in with it; else it is an invitation.
    pub used: bool,
}

fn read_link(row: &Row<'_>) -> rusqlite::Result<GoogleLink> {
    Ok(GoogleLink {
        email: row.get(0)?,
        used: row.get(1)?,
    })
}

fn taken(error: rusqlite::Error) -> AppError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => {
            AppError::conflict("Tenhle účet Googlu už patří k jinému účtu.")
        }
        _ => error.into(),
    }
}

impl Store {
    pub fn google_of(&self, user: i64) -> Result<Option<GoogleLink>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT email, sub IS NOT NULL FROM google WHERE user_id = ?1")?
            .query_row([user], read_link)
            .optional()?)
    }

    pub fn accounts_with_google(&self) -> Result<Vec<(Account, Option<GoogleLink>)>, AppError> {
        let accounts = self.accounts()?;
        let with = |account: Account| {
            let google = self.google_of(account.id)?;
            Ok((account, google))
        };
        accounts.into_iter().map(with).collect()
    }

    /// Whom this Google account opens.
    pub fn user_of_google(&self, sub: &str) -> Result<Option<i64>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT user_id FROM google WHERE sub = ?1")?
            .query_row([sub], |row| row.get(0))
            .optional()?)
    }

    /// Who was invited by this address and has not come yet.
    pub fn invited_by_google(&self, email: &str) -> Result<Option<i64>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT user_id FROM google WHERE email = ?1 AND sub IS NULL")?
            .query_row([email], |row| row.get(0))
            .optional()?)
    }

    pub fn is_google_of(&self, user: i64, sub: &str) -> Result<bool, AppError> {
        Ok(self.user_of_google(sub)? == Some(user))
    }

    /// Instead of whatever the account has; `sub` is `None` for an invitation.
    pub fn set_google(
        &self,
        user: i64,
        sub: Option<&str>,
        email: &str,
        now: i64,
    ) -> Result<(), AppError> {
        self.db
            .execute(
                "INSERT INTO google (user_id, sub, email, created) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (user_id) DO UPDATE
                 SET sub = excluded.sub, email = excluded.email, created = excluded.created",
                params![user, sub, email, now],
            )
            .map_err(taken)?;
        Ok(())
    }

    /// False when it had none.
    pub fn remove_google(&self, user: i64) -> Result<bool, AppError> {
        let removed = self
            .db
            .execute("DELETE FROM google WHERE user_id = ?1", [user])?;
        Ok(removed == 1)
    }

    /// Can an administrator log in by Google?
    pub fn has_google_admin(&self) -> Result<bool, AppError> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM google JOIN user ON user.id = user_id
             WHERE role = 'admin' AND blocked = 0)",
            [],
            |row| row.get(0),
        )?)
    }
}
