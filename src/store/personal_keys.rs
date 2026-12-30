//! Personal keys, by their digests: what a person gives to something that
//! cannot log in.

use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::Store;
use super::keys::check_request_key;
use crate::error::AppError;

/// The time of the last use is written at most this often, in seconds: reading
/// one sentence should not write to the disk each time.
const USED_STEP: i64 = 60;

/// What a key is for. Each kind has a table of its own, so a key is found only
/// by who asks for its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyKind {
    /// For shortcuts of a phone.
    Shortcut,
    /// For a program that reads the diary.
    Reading,
}

impl KeyKind {
    const ALL: [Self; 2] = [Self::Shortcut, Self::Reading];

    fn table(self) -> &'static str {
        match self {
            Self::Shortcut => "shortcut_key",
            Self::Reading => "reading_key",
        }
    }

    /// How many of them an account may have.
    fn most(self) -> u32 {
        match self {
            Self::Shortcut => 5,
            Self::Reading => 3,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PersonalKey {
    id: i64,
    name: String,
    /// Seconds since 1970, like `used` and `ends`.
    created: i64,
    used: Option<i64>,
    /// Missing when it never ends by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    ends: Option<i64>,
    /// By which request of the page it was made, when that said so.
    attempt: Option<String>,
}

/// A key to be made.
pub struct NewPersonalKey<'a> {
    pub name: &'a str,
    pub digest: &'a str,
    pub ends: Option<i64>,
    pub attempt: Option<&'a str>,
}

/// Whom a valid key belongs to, and which one it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyHolder {
    pub user: i64,
    kind: KeyKind,
    key: i64,
}

const KEY: &str = "id, name, created, used, ends, attempt";
const VALID: &str = "(ends IS NULL OR ends > ?2)";

fn read_key(row: &Row<'_>) -> rusqlite::Result<PersonalKey> {
    Ok(PersonalKey {
        id: row.get(0)?,
        name: row.get(1)?,
        created: row.get(2)?,
        used: row.get(3)?,
        ends: row.get(4)?,
        attempt: row.get(5)?,
    })
}

impl Store {
    /// Also those that have ended, so that their owner sees why they do not work.
    pub fn personal_keys(&self, kind: KeyKind, user: i64) -> Result<Vec<PersonalKey>, AppError> {
        let table = kind.table();
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT {KEY} FROM {table} WHERE user_id = ?1 ORDER BY id"
            ))?
            .query_map([user], read_key)?
            .collect::<Result<_, _>>()?)
    }

    /// The ones that have ended make room for it. To be run atomically.
    pub fn add_personal_key(
        &self,
        kind: KeyKind,
        user: i64,
        new: &NewPersonalKey<'_>,
        now: i64,
    ) -> Result<PersonalKey, AppError> {
        new.attempt.map(check_request_key).transpose()?;
        let (table, most) = (kind.table(), kind.most());
        self.db.execute(
            &format!("DELETE FROM {table} WHERE user_id = ?1 AND NOT {VALID}"),
            [user, now],
        )?;
        self.db
            .query_row(
                &format!(
                    "INSERT INTO {table} (user_id, name, digest, created, ends, attempt)
                     SELECT ?1, ?2, ?3, ?4, ?5, ?7
                     WHERE (SELECT count(*) FROM {table} WHERE user_id = ?1) < ?6
                     RETURNING {KEY}"
                ),
                params![user, new.name, new.digest, now, new.ends, most, new.attempt],
                read_key,
            )
            .optional()?
            .ok_or_else(|| {
                AppError::invalid(format!(
                    "Klíčů může být nejvýš {most}. Nejdřív nějaký zruš."
                ))
            })
    }

    pub fn remove_personal_key(&self, kind: KeyKind, user: i64, id: i64) -> Result<(), AppError> {
        let removed = self.db.execute(
            &format!(
                "DELETE FROM {} WHERE id = ?1 AND user_id = ?2",
                kind.table()
            ),
            [id, user],
        )?;
        if removed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    /// Of all kinds.
    pub(super) fn remove_personal_keys(&self, user: i64) -> Result<(), AppError> {
        for kind in KeyKind::ALL {
            let remove = format!("DELETE FROM {} WHERE user_id = ?1", kind.table());
            self.db.execute(&remove, [user])?;
        }
        Ok(())
    }

    /// Finds the key and notes that it was used.
    pub fn use_personal_key(
        &self,
        kind: KeyKind,
        digest: &str,
        now: i64,
    ) -> Result<Option<KeyHolder>, AppError> {
        let table = kind.table();
        let found = self
            .db
            .prepare_cached(&format!(
                "SELECT user_id, {table}.id, used FROM {table}
                 JOIN user ON user.id = user_id WHERE digest = ?1 AND {VALID} AND blocked = 0"
            ))?
            .query_row(params![digest, now], |row| {
                let holder = KeyHolder {
                    user: row.get(0)?,
                    kind,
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
                &format!("UPDATE {table} SET used = ?2 WHERE id = ?1"),
                [holder.key, now],
            )?;
        }
        Ok(Some(holder))
    }

    /// Is the key still there? A request may take minutes.
    pub fn holds_personal_key(&self, holder: &KeyHolder, now: i64) -> Result<bool, AppError> {
        let table = holder.kind.table();
        Ok(self
            .db
            .prepare_cached(&format!(
                "SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1 AND {VALID})"
            ))?
            .query_row([holder.key, now], |row| row.get(0))?)
    }
}
