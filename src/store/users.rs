//! Accounts, their sessions and the devices they were used on.

use jiff::civil::Date;
use rusqlite::{ErrorCode, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::{Json, Word};
use crate::error::AppError;
use crate::models::Setting;

/// The highest daily limit of an account: far more than anybody eats, and still
/// no great harm to who pays for it.
pub const MOST_ANALYSES: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    User,
}

#[derive(Debug, Clone, Serialize)]
pub struct Account {
    pub id: i64,
    pub revision: i64,
    pub name: String,
    pub role: Role,
    pub blocked: bool,
    /// Its own daily limit of requests to the model; without one the default
    /// holds.
    pub daily_analyses: Option<u32>,
}

/// Which models work for an account.
#[derive(Debug)]
pub struct Models {
    /// Of the account.
    pub revision: i64,
    pub setting: Setting,
    /// Something in what was set is not offered any more, so the default holds.
    pub lost: bool,
}

// No `Debug`: the hash must not end up in a log.
pub struct Credentials {
    pub account: Account,
    pub password: String,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub account: Account,
    pub digest: String,
    pub expires: i64,
}

const ACCOUNT: &str =
    "user.id, user.revision, user.name, user.role, user.blocked, user.daily_analyses";
/// How many columns `read_account` reads.
const ACCOUNT_COLUMNS: usize = 6;

fn read_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        revision: row.get(1)?,
        name: row.get(2)?,
        role: row.get::<_, Word<_>>(3)?.0,
        blocked: row.get(4)?,
        daily_analyses: row.get(5)?,
    })
}

/// Names that differ only in case are the same name.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

fn name_taken(error: rusqlite::Error) -> AppError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => {
            AppError::conflict("Účet s tímhle jménem už existuje.")
        }
        _ => error.into(),
    }
}

impl Store {
    pub fn has_accounts(&self) -> Result<bool, AppError> {
        Ok(self
            .db
            .query_row("SELECT EXISTS (SELECT 1 FROM user)", [], |row| row.get(0))?)
    }

    /// The first account of all, an administrator. One statement, so of two
    /// attempts at once only one wins.
    pub fn add_first_admin(&self, name: &str, password: &str, now: i64) -> Result<i64, AppError> {
        self.db
            .query_row(
                "INSERT INTO user (name, name_key, password, role, created)
                 SELECT ?1, ?2, ?3, 'admin', ?4 WHERE NOT EXISTS (SELECT 1 FROM user)
                 RETURNING id",
                params![name, name_key(name), password, now],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::conflict("První účet už existuje. Přihlas se."))
    }

    pub fn add_account(
        &self,
        name: &str,
        role: Role,
        password: &str,
        now: i64,
    ) -> Result<Account, AppError> {
        self.db
            .execute(
                "INSERT INTO user (name, name_key, password, role, created)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![name, name_key(name), password, Word(role), now],
            )
            .map_err(name_taken)?;
        self.account(self.db.last_insert_rowid())
    }

    pub fn accounts(&self) -> Result<Vec<Account>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!("SELECT {ACCOUNT} FROM user ORDER BY name_key"))?
            .query_map([], read_account)?
            .collect::<Result<_, _>>()?)
    }

    pub fn account(&self, id: i64) -> Result<Account, AppError> {
        self.db
            .prepare_cached(&format!("SELECT {ACCOUNT} FROM user WHERE id = ?1"))?
            .query_row([id], read_account)
            .optional()?
            .ok_or(AppError::NotFound)
    }

    pub fn credentials(&self, name: &str) -> Result<Option<Credentials>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {ACCOUNT}, password FROM user WHERE name_key = ?1"
            ))?
            .query_row([name_key(name)], |row| {
                Ok(Credentials {
                    account: read_account(row)?,
                    password: row.get(ACCOUNT_COLUMNS)?,
                })
            })
            .optional()?)
    }

    /// Changes the role and blocking; a blocked account is logged out
    /// everywhere and loses its keys for shortcuts. An active administrator must
    /// remain. To be run atomically.
    pub fn change_account(
        &self,
        id: i64,
        revision: i64,
        role: Role,
        blocked: bool,
    ) -> Result<Account, AppError> {
        let changed = self.db.execute(
            "UPDATE user SET role = ?3, blocked = ?4, revision = revision + 1
             WHERE id = ?1 AND revision = ?2",
            params![id, revision, Word(role), blocked],
        )?;
        let account = self.account(id)?;
        if changed == 0 {
            return Err(AppError::stale());
        }
        let has_admin: bool = self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM user WHERE role = 'admin' AND blocked = 0)",
            [],
            |row| row.get(0),
        )?;
        if !has_admin {
            return Err(AppError::invalid(
                "Poslední aktivní správce musí zůstat správcem.",
            ));
        }
        if blocked {
            self.shut_out(id, None)?;
        }
        Ok(account)
    }

    /// Sets how many requests to the model the account may make in a day; `None`
    /// is the default. It holds at once, also for today. To be run atomically.
    pub fn set_daily_analyses(
        &self,
        id: i64,
        revision: i64,
        limit: Option<u32>,
    ) -> Result<Account, AppError> {
        if limit.is_some_and(|limit| limit > MOST_ANALYSES) {
            return Err(AppError::invalid(format!(
                "Denní limit může být 0 až {MOST_ANALYSES} rozborů."
            )));
        }
        let changed = self.db.execute(
            "UPDATE user SET daily_analyses = ?3, revision = revision + 1
             WHERE id = ?1 AND revision = ?2",
            params![id, revision, limit],
        )?;
        let account = self.account(id)?;
        if changed == 0 {
            return Err(AppError::stale());
        }
        Ok(account)
    }

    /// Which models work for the account.
    pub fn models(&self, id: i64) -> Result<Models, AppError> {
        let (revision, stored): (i64, Option<String>) = self
            .db
            .prepare_cached("SELECT revision, models FROM user WHERE id = ?1")?
            .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?
            .ok_or(AppError::NotFound)?;
        let setting = stored.as_deref().map(Setting::stored);
        Ok(Models {
            revision,
            lost: setting == Some(None),
            setting: setting.flatten().unwrap_or_default(),
        })
    }

    /// Chooses them, for all that is sent from now on. To be run atomically.
    pub fn set_models(
        &self,
        id: i64,
        revision: i64,
        setting: &Setting,
    ) -> Result<Account, AppError> {
        setting.check()?;
        // The default may change with a new version, so it is not written down.
        let stored = Some(setting).filter(|setting| **setting != Setting::default());
        let changed = self.db.execute(
            "UPDATE user SET models = ?3, revision = revision + 1
             WHERE id = ?1 AND revision = ?2",
            params![id, revision, stored.map(Json)],
        )?;
        let account = self.account(id)?;
        if changed == 0 {
            return Err(AppError::stale());
        }
        Ok(account)
    }

    /// Notes the last day when the account was used. Written only once a day:
    /// reading should not write to the disk each time.
    pub fn note_use(&self, id: i64, day: Date) -> Result<(), AppError> {
        if self.used_on(id)? != Some(day) {
            self.db.execute(
                "UPDATE user SET used_on = ?2 WHERE id = ?1",
                params![id, Word(day)],
            )?;
        }
        Ok(())
    }

    /// `None` when not since it is written down.
    pub fn used_on(&self, id: i64) -> Result<Option<Date>, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT used_on FROM user WHERE id = ?1")?
            .query_row([id], |row| row.get::<_, Option<Word<_>>>(0))?
            .map(|Word(day)| day))
    }

    /// Lets the account in again, with `is_admin` also as an administrator. For
    /// whoever looks after the server. To be run atomically.
    pub fn restore_account(&self, id: i64, is_admin: bool) -> Result<Account, AppError> {
        self.db.execute(
            "UPDATE user SET blocked = 0, revision = revision + 1,
                             role = CASE WHEN ?2 THEN 'admin' ELSE role END
             WHERE id = ?1 AND (blocked = 1 OR ?2 AND role <> 'admin')",
            params![id, is_admin],
        )?;
        self.account(id)
    }

    /// Sets a new password and logs the account out, except the session
    /// `keep`. Keys for shortcuts end too, and so does a second step that was only
    /// begun, maybe by somebody else. To be run atomically.
    pub fn set_password(
        &self,
        id: i64,
        password: &str,
        keep: Option<&str>,
    ) -> Result<(), AppError> {
        let changed = self.db.execute(
            "UPDATE user SET password = ?2 WHERE id = ?1",
            params![id, password],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        self.end_started_second_step(id)?;
        self.shut_out(id, keep)
    }

    /// Ends all its sessions but `keep`, and forgets its devices. Its keys for
    /// shortcuts stay.
    pub fn log_out(&self, id: i64, keep: Option<&str>) -> Result<(), AppError> {
        self.db.execute(
            "DELETE FROM session WHERE user_id = ?1 AND digest IS NOT ?2",
            params![id, keep],
        )?;
        self.db
            .execute("DELETE FROM device WHERE user_id = ?1", [id])?;
        Ok(())
    }

    /// Ends whatever anybody may have got from the account: its sessions but
    /// `keep`, its devices and its keys for shortcuts.
    pub fn shut_out(&self, id: i64, keep: Option<&str>) -> Result<(), AppError> {
        self.log_out(id, keep)?;
        self.remove_shortcut_keys(id)
    }

    /// Fails when the password changed or the account was blocked since the
    /// credentials were read.
    pub fn add_session(
        &self,
        credentials: &Credentials,
        digest: &str,
        expires: i64,
    ) -> Result<(), AppError> {
        let added = self.db.execute(
            "INSERT INTO session (digest, user_id, expires)
             SELECT ?1, id, ?2 FROM user WHERE id = ?3 AND password = ?4 AND blocked = 0",
            params![
                digest,
                expires,
                credentials.account.id,
                credentials.password
            ],
        )?;
        if added == 0 {
            return Err(AppError::stale());
        }
        Ok(())
    }

    pub fn session(&self, digest: &str, now: i64) -> Result<Option<Session>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {ACCOUNT}, digest, expires FROM session JOIN user ON user.id = user_id
                 WHERE digest = ?1 AND expires > ?2 AND blocked = 0"
            ))?
            .query_row(params![digest, now], |row| {
                Ok(Session {
                    account: read_account(row)?,
                    digest: row.get(ACCOUNT_COLUMNS)?,
                    expires: row.get(ACCOUNT_COLUMNS + 1)?,
                })
            })
            .optional()?)
    }

    pub fn prolong_session(&self, digest: &str, expires: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE session SET expires = ?2 WHERE digest = ?1",
            params![digest, expires],
        )?;
        Ok(())
    }

    pub fn remove_session(&self, digest: &str) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM session WHERE digest = ?1", [digest])?;
        Ok(())
    }

    pub fn add_device(&self, user: i64, digest: &str, expires: i64) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO device (digest, user_id, expires) VALUES (?1, ?2, ?3)",
            params![digest, user, expires],
        )?;
        Ok(())
    }

    /// Was anybody logged in on the device?
    pub fn is_device(&self, digest: &str, now: i64) -> Result<bool, AppError> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM device WHERE digest = ?1 AND expires > ?2)",
            params![digest, now],
            |row| row.get(0),
        )?)
    }

    /// Was somebody logged in to the account of this name on the device?
    pub fn knows_device(&self, name: &str, digest: &str, now: i64) -> Result<bool, AppError> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM device JOIN user ON user.id = user_id
             WHERE digest = ?1 AND name_key = ?2 AND expires > ?3)",
            params![digest, name_key(name), now],
            |row| row.get(0),
        )?)
    }
}
