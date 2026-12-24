//! Personal keys for shortcuts of a phone, by their digests.

use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::Store;
use crate::error::AppError;

const MAX_KEYS: u32 = 5;
/// The time of the last use is written at most this often, in seconds: reading
/// one sentence should not write to the disk each time.
const USED_STEP: i64 = 60;

#[derive(Debug, Serialize)]
pub struct ShortcutKey {
    id: i64,
    name: String,
    /// Seconds since 1970, like `used`.
    created: i64,
    used: Option<i64>,
}

/// Whom a valid key belongs to, and which one it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyHolder {
    pub user: i64,
    key: i64,
}

const KEY: &str = "id, name, created, used";

fn read_key(row: &Row<'_>) -> rusqlite::Result<ShortcutKey> {
    Ok(ShortcutKey {
        id: row.get(0)?,
        name: row.get(1)?,
        created: row.get(2)?,
        used: row.get(3)?,
    })
}

impl Store {
    pub fn shortcut_keys(&self, user: i64) -> Result<Vec<ShortcutKey>, AppError> {
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {KEY} FROM shortcut_key WHERE user_id = ?1 ORDER BY id"
            ))?
            .query_map([user], read_key)?
            .collect::<Result<_, _>>()?)
    }

    /// One statement, so of two at once only one can be the last.
    pub fn add_shortcut_key(
        &self,
        user: i64,
        name: &str,
        digest: &str,
        now: i64,
    ) -> Result<ShortcutKey, AppError> {
        self.db
            .query_row(
                &format!(
                    "INSERT INTO shortcut_key (user_id, name, digest, created)
                     SELECT ?1, ?2, ?3, ?4
                     WHERE (SELECT count(*) FROM shortcut_key WHERE user_id = ?1) < ?5
                     RETURNING {KEY}"
                ),
                params![user, name, digest, now, MAX_KEYS],
                read_key,
            )
            .optional()?
            .ok_or_else(|| {
                AppError::invalid(format!(
                    "Klíčů může být nejvýš {MAX_KEYS}. Nejdřív nějaký zruš."
                ))
            })
    }

    pub fn remove_shortcut_key(&self, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            "DELETE FROM shortcut_key WHERE id = ?1 AND user_id = ?2",
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub(super) fn remove_shortcut_keys(&self, user: i64) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM shortcut_key WHERE user_id = ?1", [user])?;
        Ok(())
    }

    /// Finds the key and notes that it was used.
    pub fn use_shortcut_key(&self, digest: &str, now: i64) -> Result<Option<KeyHolder>, AppError> {
        let found = self
            .db
            .prepare_cached(
                "SELECT user_id, shortcut_key.id, used FROM shortcut_key
                 JOIN user ON user.id = user_id WHERE digest = ?1 AND blocked = 0",
            )?
            .query_row([digest], |row| {
                let holder = KeyHolder {
                    user: row.get(0)?,
                    key: row.get(1)?,
                };
                Ok((holder, row.get::<_, Option<i64>>(2)?))
            })
            .optional()?;
        let Some((holder, used)) = found else {
            return Ok(None);
        };
        // Also when the clock was set back.
        if used.is_none_or(|used| !(used..used + USED_STEP).contains(&now)) {
            self.db.execute(
                "UPDATE shortcut_key SET used = ?2 WHERE id = ?1",
                [holder.key, now],
            )?;
        }
        Ok(Some(holder))
    }

    /// Is the key still there? A request may take minutes.
    pub fn holds_shortcut_key(&self, holder: &KeyHolder) -> Result<bool, AppError> {
        Ok(self
            .db
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM shortcut_key WHERE id = ?1)")?
            .query_row([holder.key], |row| row.get(0))?)
    }
}
