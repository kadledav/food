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

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::AppError;

pub use analyses::{AnalysisView, Budget, Input, Job, Restart};
pub use entries::{Content, DayValues, Entry, FatSource, Recent, When};
pub use foods::{Food, NewFood};
pub use profiles::Weight;
pub use queries::{Dish, Query};
pub use users::{Account, Credentials, Role, Session, name_key};

/// What makes each version of the schema from the one before. Never change
/// one that a released app has used.
const SCHEMA: [&str; 2] = [
    include_str!("store/schema.sql"),
    include_str!("store/schema-2.sql"),
];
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
        // Private from the first byte on; SQLite gives its other files the
        // same permissions.
        let created = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path);
        match created {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(AppError::Internal(
                format!("cannot create the database {}: {error}", path.display()),
            )),
            _ => Self::prepare(Connection::open(path)?),
        }
    }

    #[cfg(test)]
    fn in_memory() -> Result<Self, AppError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self, AppError> {
        db.busy_timeout(BUSY_TIMEOUT)?;
        // A small page cache keeps the memory use low. Everything committed
        // is on the disk: a paid request must never look like a waiting one.
        // What is deleted is overwritten, not only forgotten.
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             PRAGMA secure_delete = ON;
             PRAGMA cache_size = -512;",
        )?;
        let store = Self { db };
        store.atomically(|store| store.update_schema(&SCHEMA))?;
        Ok(store)
    }

    fn update_schema(&self, steps: &[&str]) -> Result<(), AppError> {
        let version: u32 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let missing = steps.get(version as usize..).ok_or_else(|| {
            AppError::Internal(format!("database version {version} is newer than this app"))
        })?;
        for step in missing {
            self.db.execute_batch(step)?;
        }
        self.db
            .execute_batch(&format!("PRAGMA user_version = {};", steps.len()))?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn an_older_database_is_updated() {
        let old = Store {
            db: Connection::open_in_memory().expect("a database"),
        };
        old.update_schema(&SCHEMA[..1]).expect("version 1");
        old.db
            .execute_batch(
                "INSERT INTO user (name, name_key, password, role, created)
                 VALUES ('eva', 'eva', '-', 'admin', 0);
                 INSERT INTO food (user_id, name, name_key, kcal, protein, carbs, fat, fat_high,
                    fiber) VALUES (1, 'Sýr', 'sýr', 300, 20, 1, 24, 24, 0);
                 INSERT INTO entry (user_id, date, time, meal, title, flags) VALUES
                    (1, '2026-03-01', '12:00', 'lunch', 'Kaše', '[]'),
                    (1, '2026-03-01', '18:00', 'dinner', 'Řízek', '[\"fried\"]');",
            )
            .expect("data");
        old.update_schema(&SCHEMA).expect("the present version");
        // In version 1 nobody can tell "none" from "not asked".
        assert_eq!(old.entry(1, 1).expect("an entry").flags, None);
        assert!(old.entry(1, 2).expect("an entry").flags.is_some());
        assert_eq!(old.food(1, 1).expect("a food").flags, None);
        old.update_schema(&SCHEMA).expect("nothing to do");
        assert!(old.update_schema(&SCHEMA[..1]).is_err());
    }

    #[test]
    fn files_are_private_and_deleted_data_are_gone() {
        let directory = std::env::temp_dir().join(format!("food-store-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let path = directory.join("food.sqlite");
        let store = Store::open(&path).expect("a store");
        store
            .add_first_admin("nezapomenutelna", "-", 0)
            .expect("a user");
        for file in std::fs::read_dir(&directory).expect("files") {
            let file = file.expect("a file");
            let mode = file.metadata().expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{:?}", file.file_name());
        }
        let found = || {
            store
                .db
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .expect("a checkpoint");
            let bytes = std::fs::read(&path).expect("the database");
            bytes.windows(15).any(|part| part == b"nezapomenutelna")
        };
        assert!(found());
        store.db.execute("DELETE FROM user", []).expect("deleted");
        assert!(!found());
        drop(store);
        std::fs::remove_dir_all(&directory).expect("cleaned");
    }
}
