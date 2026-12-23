//! Everything the app remembers, in one SQLite file. The only module with
//! SQL. Whatever belongs to a user is found only with the id of that user.

mod analyses;
mod cleanup;
mod columns;
mod entries;
mod foods;
mod keys;
mod photos;
mod profiles;
mod queries;
mod users;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::AppError;

pub use analyses::{AnalysisView, Budget, Input, Job, Restart};
pub use entries::{Content, DayValues, Entry, Recent, When};
pub use foods::Food;
pub use profiles::Weight;
pub use queries::{Dish, Query};
pub use users::{Account, Credentials, Role, Session, name_key};

const SCHEMA_VERSION: i64 = 1;
/// How long to wait for another process that has the database locked. Short,
/// because the only thread waits with it.
const BUSY_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub struct Store {
    db: Connection,
}

/// The store as the handlers and the background tasks share it. Queries take
/// well under a millisecond, so they run directly on the only thread instead
/// of paying for a pool of blocking threads.
#[derive(Debug, Clone)]
pub struct SharedStore(Arc<Mutex<Store>>);

impl SharedStore {
    pub fn new(store: Store) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }

    pub fn lock(&self) -> Result<MutexGuard<'_, Store>, AppError> {
        self.0
            .lock()
            .map_err(|_| AppError::internal("the store is poisoned"))
    }
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        Self::prepare(Connection::open(path)?)
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, AppError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self, AppError> {
        db.busy_timeout(BUSY_TIMEOUT)?;
        // A small page cache keeps the memory use low. Everything committed
        // is on the disk: a paid request must never look like a waiting one.
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             PRAGMA cache_size = -512;",
        )?;
        let store = Self { db };
        store.atomically(Self::create_schema)?;
        Ok(store)
    }

    fn create_schema(&self) -> Result<(), AppError> {
        let version: i64 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        match version {
            0 => Ok(self.db.execute_batch(&format!(
                "{} PRAGMA user_version = {SCHEMA_VERSION};",
                include_str!("schema.sql")
            ))?),
            SCHEMA_VERSION => Ok(()),
            newer => Err(AppError::Internal(format!(
                "database version {newer} is newer than this app"
            ))),
        }
    }

    /// Runs `work` so that either all its changes are kept or none. Nobody
    /// else can write from its first read on.
    pub fn atomically<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let transaction = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let result = work(self)?;
        transaction.commit()?;
        Ok(result)
    }
}
