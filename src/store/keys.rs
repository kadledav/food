//! Keys of requests that make something: sent again, they make it once.

use rusqlite::{OptionalExtension, params};

use super::Store;
use crate::error::AppError;

/// Longest key, in bytes. A UUID has 36.
const MAX_KEY_BYTES: usize = 64;

/// What a request made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    Entry(i64),
    /// Several by one request, those that are still there.
    Entries(Vec<i64>),
    Query(i64),
}

/// The key was used for a thing of another kind.
pub fn key_taken() -> AppError {
    AppError::conflict("Tenhle klíč už patří něčemu jinému.")
}

impl Store {
    /// Finds what an earlier request with this key made. Fails when that was
    /// deleted since.
    pub fn made_by(&self, user: i64, key: &str) -> Result<Option<Made>, AppError> {
        let valid = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if !(8..=MAX_KEY_BYTES).contains(&key.len()) || !key.bytes().all(valid) {
            return Err(AppError::invalid("Požadavek nemá platný klíč."));
        }
        let made = self
            .db
            .prepare_cached(
                "SELECT entry_id, query_id FROM request_key WHERE user_id = ?1 AND key = ?2",
            )?
            .query_row(params![user, key], |row| {
                Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, Option<i64>>(1)?))
            })
            .optional()?;
        match made {
            None => Ok(None),
            Some((Some(entry), _)) => Ok(Some(Made::Entry(entry))),
            Some((_, Some(query))) => Ok(Some(Made::Query(query))),
            Some((None, None)) => match self.copies_made_by(user, key)? {
                copies if copies.is_empty() => Err(AppError::conflict("Tohle už bylo smazané.")),
                copies => Ok(Some(Made::Entries(copies))),
            },
        }
    }

    fn copies_made_by(&self, user: i64, key: &str) -> Result<Vec<i64>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT entry_id FROM request_copy WHERE user_id = ?1 AND key = ?2
                 ORDER BY entry_id",
            )?
            .query_map(params![user, key], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    pub(super) fn remember_key(
        &self,
        user: i64,
        key: &str,
        made: Made,
        now: i64,
    ) -> Result<(), AppError> {
        let (entry, query, copies) = match made {
            Made::Entry(id) => (Some(id), None, Vec::new()),
            Made::Query(id) => (None, Some(id), Vec::new()),
            Made::Entries(ids) => (None, None, ids),
        };
        self.db.execute(
            "INSERT INTO request_key (user_id, key, created, entry_id, query_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user, key, now, entry, query],
        )?;
        for copy in copies {
            self.db.execute(
                "INSERT INTO request_copy (user_id, key, entry_id) VALUES (?1, ?2, ?3)",
                params![user, key, copy],
            )?;
        }
        Ok(())
    }
}
