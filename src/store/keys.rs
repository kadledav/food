//! Keys of requests that make something: sent again, they make it once.

use rusqlite::{OptionalExtension, params};

use super::Store;
use crate::error::AppError;

/// Longest key, in bytes. A UUID has 36.
const MAX_KEY_BYTES: usize = 64;

/// Keys of one user that were taken back before their request came. A phone
/// needs a few in a week without a signal.
const MAX_RESERVED: u32 = 200;

/// What a request made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    Entry(i64),
    /// Several by one request, those that are still there.
    Entries(Vec<i64>),
    Query(i64),
    /// A recipe to be confirmed.
    Draft(i64),
    /// An own meal.
    Meal(i64),
    /// A trouble, with a meal or without.
    Trouble(i64),
}

/// What became of the request with a key.
enum Fate {
    /// Nobody has seen the key.
    Unknown,
    Done(Made),
    /// What it made was deleted, or it was taken back before it came.
    Gone,
}

/// The key was used for a thing of another kind.
pub fn key_taken() -> AppError {
    AppError::conflict("Tenhle klíč už patří něčemu jinému.")
}

/// Is it such as our pages make for their requests?
pub fn check_request_key(key: &str) -> Result<(), AppError> {
    let valid = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if !(8..=MAX_KEY_BYTES).contains(&key.len()) || !key.bytes().all(valid) {
        return Err(AppError::invalid("Požadavek nemá platný klíč."));
    }
    Ok(())
}

impl Store {
    fn fate(&self, user: i64, key: &str) -> Result<Fate, AppError> {
        check_request_key(key)?;
        let made = self
            .db
            .prepare_cached(
                "SELECT entry_id, query_id, meal_id, trouble_id, draft_id FROM request_key
                 WHERE user_id = ?1 AND key = ?2",
            )?
            .query_row(params![user, key], |row| {
                let entry = row.get::<_, Option<i64>>(0)?.map(Made::Entry);
                let query = row.get::<_, Option<i64>>(1)?.map(Made::Query);
                let meal = row.get::<_, Option<i64>>(2)?.map(Made::Meal);
                let trouble = row.get::<_, Option<i64>>(3)?.map(Made::Trouble);
                let draft = row.get::<_, Option<i64>>(4)?.map(Made::Draft);
                Ok(entry.or(query).or(meal).or(trouble).or(draft))
            })
            .optional()?;
        match made {
            None => Ok(Fate::Unknown),
            Some(Some(made)) => Ok(Fate::Done(made)),
            Some(None) => match self.copies_made_by(user, key)? {
                copies if copies.is_empty() => Ok(Fate::Gone),
                copies => Ok(Fate::Done(Made::Entries(copies))),
            },
        }
    }

    /// Finds what an earlier request with this key made. Fails when that was
    /// deleted since, or the request taken back.
    pub fn made_by(&self, user: i64, key: &str) -> Result<Option<Made>, AppError> {
        match self.fate(user, key)? {
            Fate::Unknown => Ok(None),
            Fate::Done(made) => Ok(Some(made)),
            Fate::Gone => Err(AppError::conflict("Tohle už bylo smazané.")),
        }
    }

    /// The last key that begins so, was used since `since` and whose thing is
    /// still there.
    pub fn recent_key(
        &self,
        user: i64,
        beginning: &str,
        since: i64,
    ) -> Result<Option<String>, AppError> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT key FROM request_key
                 WHERE user_id = ?1 AND substr(key, 1, length(?2)) = ?2 AND created >= ?3
                    AND coalesce(entry_id, query_id) IS NOT NULL
                 ORDER BY created DESC LIMIT 1",
            )?
            .query_row(params![user, beginning, since], |row| row.get(0))
            .optional()?)
    }

    /// Runs `make`, which gives an entry, unless a request with this key did
    /// before. To be run atomically, like all that follow.
    pub fn make_entry_once(
        &self,
        user: i64,
        key: &str,
        now: i64,
        make: impl FnOnce() -> Result<i64, AppError>,
    ) -> Result<i64, AppError> {
        if let Some(id) = self.entry_made_by(user, key)? {
            return Ok(id);
        }
        let id = make()?;
        self.remember_key(user, key, Made::Entry(id), now)?;
        Ok(id)
    }

    /// Deletes what the request with this key made. Afterwards it can make
    /// nothing, also when it did not come yet.
    pub fn take_back(&self, user: i64, key: &str, now: i64) -> Result<(), AppError> {
        match self.fate(user, key)? {
            Fate::Gone => Ok(()),
            Fate::Unknown => self.reserve_key(user, key, now),
            Fate::Done(Made::Entry(id)) => self.remove_entry(user, id, None),
            Fate::Done(Made::Entries(ids)) => ids
                .into_iter()
                .try_for_each(|id| self.remove_entry(user, id, None)),
            Fate::Done(Made::Query(id)) => self.remove_query(user, id),
            Fate::Done(Made::Draft(id)) => self.remove_draft(user, id),
            Fate::Done(Made::Meal(id)) => self.remove_meal(user, id),
            Fate::Done(Made::Trouble(id)) => self.remove_trouble(user, id),
        }
    }

    fn reserve_key(&self, user: i64, key: &str, now: i64) -> Result<(), AppError> {
        let reserved: u32 = self.db.query_row(
            "SELECT count(*) FROM request_key WHERE user_id = ?1 AND reserved",
            [user],
            |row| row.get(0),
        )?;
        if reserved >= MAX_RESERVED {
            return Err(AppError::TooMany(
                "Zrušených požadavků je moc. Smaž jídlo přímo v deníku.".to_owned(),
            ));
        }
        self.db.execute(
            "INSERT INTO request_key (user_id, key, created, reserved) VALUES (?1, ?2, ?3, 1)",
            params![user, key, now],
        )?;
        Ok(())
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
        let (mut entry, mut query, mut meal) = (None, None, None);
        let (mut trouble, mut draft) = (None, None);
        let mut copies = Vec::new();
        match made {
            Made::Entry(id) => entry = Some(id),
            Made::Query(id) => query = Some(id),
            Made::Draft(id) => draft = Some(id),
            Made::Meal(id) => meal = Some(id),
            Made::Trouble(id) => trouble = Some(id),
            Made::Entries(ids) => copies = ids,
        }
        self.db.execute(
            "INSERT INTO request_key
                (user_id, key, created, entry_id, query_id, meal_id, trouble_id, draft_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![user, key, now, entry, query, meal, trouble, draft],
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
