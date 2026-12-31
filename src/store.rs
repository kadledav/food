//! Everything the app remembers, in one SQLite file. The only module with
//! SQL. Whatever belongs to a user is found only with the id of that user.

mod amendments;
mod analyses;
mod answers;
mod by_hand;
mod claim;
mod cleanup;
mod columns;
mod corrections;
mod drafts;
mod entries;
mod fiber;
mod foods;
mod google;
mod keepings;
mod keys;
mod known;
mod meals;
mod model_calls;
mod notes;
mod personal_keys;
mod photos;
mod products;
mod profiles;
mod queries;
mod second_steps;
mod troubles;
mod users;
mod waists;

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};

use crate::error::AppError;

pub use amendments::BeforeCorrection;
pub use analyses::{AnalysisView, Budget, FailureView, Input, Job, JobId, Next, Restart, State};
pub use answers::{ModelAnswer, ModelAnswers};
pub use claim::Claim;
pub use corrections::{Correction, ProposalView};
pub use drafts::Draft;
pub use entries::{
    Content, DayValues, Days, Eaten, EatenItem, Entry, EntryPlace, FatSource, LabelDecision,
    MAX_ENTRIES_A_DAY, RecentItem, When,
};
pub use fiber::SilentFood;
pub use foods::{Food, NewFood};
pub use google::GoogleLink;
pub use keepings::Kept;
pub use known::Known;
pub use meals::{Helping, NewMeal, OwnMeal, YieldChange};
pub use model_calls::{CallResult, Calls, EndedCall, kept_from};
pub use notes::{Note, OnNote};
pub use personal_keys::{KeyHolder, KeyKind, NewPersonalKey, PersonalKey};
pub use photos::PhotoView;
pub use products::{FlagsFrom, StoredProduct};
pub use profiles::Weight;
pub use queries::{Dish, Query, Question};
pub use second_steps::SecondStep;
pub use troubles::{About, STRONGEST, Trouble};
pub use users::{Account, Credentials, MOST_ANALYSES, Role, Session, name_key};
pub use waists::Waist;

/// Each step makes the next version of the schema from the one before it, the
/// first one from nothing. A released step never changes: whatever the schema
/// needs later is a new step, which must take every database of the version
/// before.
const STEPS: [&str; 16] = [
    include_str!("store/schema.sql"),
    include_str!("store/schema-2.sql"),
    include_str!("store/schema-3.sql"),
    include_str!("store/schema-4.sql"),
    include_str!("store/schema-5.sql"),
    include_str!("store/schema-6.sql"),
    include_str!("store/schema-7.sql"),
    include_str!("store/schema-8.sql"),
    include_str!("store/schema-9.sql"),
    include_str!("store/schema-10.sql"),
    include_str!("store/schema-11.sql"),
    include_str!("store/schema-12.sql"),
    include_str!("store/schema-13.sql"),
    include_str!("store/schema-14.sql"),
    include_str!("store/schema-15.sql"),
    include_str!("store/schema-16.sql"),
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
        Self::create(path)?;
        Self::connect(path)
    }

    /// Makes the file if there is none, private from the first byte on; SQLite
    /// gives its other files the same permissions. Nothing else in the
    /// directory is ours, and who owns it is not our business.
    ///
    /// The file is closed again before SQLite opens it, and nothing but SQLite
    /// may open the database, its log or its index in this process later:
    /// closing any descriptor of a file drops all locks the process has on it.
    /// Another program would then take itself for the last user and delete the
    /// log with everything written into it.
    fn create(path: &Path) -> Result<(), AppError> {
        let created = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map(drop);
        match created {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                Err(unusable(path, &error.to_string()))
            }
            _ => Ok(()),
        }
    }

    fn connect(path: &Path) -> Result<Self, AppError> {
        let opened = Connection::open(path).map_err(AppError::from);
        opened.and_then(Self::prepare).map_err(|error| match error {
            // The write-ahead log beside the database may be the problem too.
            AppError::Db(error) if may_be_permissions(&error) => unusable(path, &error.to_string()),
            error => error,
        })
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
        store.atomically(Self::make_schema)?;
        Ok(store)
    }

    /// Brings the database to the last version. To be run atomically.
    fn make_schema(&self) -> Result<(), AppError> {
        let version: u32 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let last = STEPS.len();
        let missing = STEPS.get(version as usize..).ok_or_else(|| {
            AppError::Internal(format!(
                "the database has version {version}, this app knows only {last}: use a newer \
                 app, or the backup made before the update"
            ))
        })?;
        if missing.is_empty() {
            return Ok(());
        }
        if version > 0 {
            tracing::info!("updating the database from version {version} to {last}");
        }
        for step in missing {
            self.db.execute_batch(step)?;
        }
        self.db
            .execute_batch(&format!("PRAGMA user_version = {last}"))?;
        Ok(())
    }

    /// How large the database is, in bytes, without its log.
    pub fn size(&self) -> Result<i64, AppError> {
        let number = |name: &str| {
            self.db
                .query_row(&format!("PRAGMA {name}"), [], |row| row.get::<_, i64>(0))
        };
        Ok(number("page_count")? * number("page_size")?)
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

    /// How a query would be answered, for tests of indexes.
    #[cfg(test)]
    fn plan(&self, query: &str) -> String {
        let mut plan = self
            .db
            .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
            .expect("a query");
        // What the parameters are does not change it.
        let steps = plan.raw_query().mapped(|row| row.get::<_, String>(3));
        let steps: Vec<_> = steps.collect::<Result<_, _>>().expect("a plan");
        steps.join("; ")
    }
}

fn may_be_permissions(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::CannotOpen | ErrorCode::ReadOnly | ErrorCode::PermissionDenied)
    )
}

/// Says what an administrator needs to put it right.
fn unusable(path: &Path, error: &str) -> AppError {
    let path = path.display();
    let user = user().unwrap_or_else(|| "the user of this app".to_owned());
    AppError::Internal(format!(
        "cannot write the database {path}: {error}. The directory must exist and {user} must be \
         able to write to it and to the files of the database in it"
    ))
}

/// Who runs the app, as Linux tells.
fn user() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let effective = |name: &str| {
        let line = status.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().nth(1)
    };
    let (uid, gid) = (effective("Uid:")?, effective("Gid:")?);
    Some(format!("uid {uid} (gid {gid})"))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn a_database_of_another_version_is_refused() {
        let store = Store::in_memory().expect("a store");
        store.make_schema().expect("nothing to do");
        let next = format!("PRAGMA user_version = {}", STEPS.len() + 1);
        store.db.execute_batch(&next).expect("another version");
        assert!(store.make_schema().is_err());
    }

    #[tokio::test]
    async fn a_full_disk_is_said_and_loses_nothing() {
        use axum::response::IntoResponse;
        use http_body_util::BodyExt;

        let store = Store::in_memory().expect("a store");
        let user = store.add_first_admin("eva", "-", 0).expect("a user");
        let pages = |most: &str| {
            let limit = format!("PRAGMA max_page_count = {most}");
            let set = store.db.query_row(&limit, [], |row| row.get::<_, i64>(0));
            set.expect("a limit");
        };
        // No page may be added.
        pages("1");
        let day = jiff::civil::Date::constant(2026, 3, 1);
        let written = |note: String| {
            let input = Input {
                note,
                photos: Vec::new(),
            };
            let budget = Budget { day, limit: 1000 };
            store.atomically(|store| {
                store.add_analysis(user, crate::estimate::Task::Meal, &input, budget, 0)
            })
        };
        let error = (0..1000).find_map(|n| written(format!("{n} {}", "x".repeat(400))).err());
        let answer = error.expect("a full disk").into_response();
        assert_eq!(answer.status(), 507);
        let body = answer.into_body().collect().await.expect("a body");
        let body = String::from_utf8(body.to_bytes().to_vec()).expect("a text");
        assert!(body.contains("Na serveru došlo místo na disku."), "{body}");
        // It goes on where it stopped as soon as there is some.
        pages("100000");
        assert!(written("polévka".to_owned()).is_ok());
    }

    #[test]
    fn says_which_directory_cannot_be_written() {
        let directory = std::env::temp_dir().join(format!("food-closed-{}", std::process::id()));
        let path = directory.join("food.sqlite");
        let refused = |why: &str| {
            let error = Store::open(&path).expect_err(why).to_string();
            assert!(error.contains(&path.display().to_string()), "{error}");
            assert!(error.contains("must be able to write"), "{error}");
        };
        refused("no directory");
        std::fs::create_dir_all(&directory).expect("a directory");
        let foreign = directory.join("foreign.txt");
        std::fs::write(&foreign, "not ours").expect("a foreign file");
        let mode = |mode: u32| {
            let permissions = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&directory, permissions).expect("permissions");
        };
        mode(0o555);
        // Nothing stops root.
        let root = std::fs::write(directory.join("probe"), "").is_ok();
        if !root {
            refused("not writable");
        }
        mode(0o755);
        drop(Store::open(&path).expect("a store"));
        mode(0o555);
        if !root {
            refused("no place for the write-ahead log");
        }
        mode(0o755);
        assert_eq!(std::fs::read(&foreign).expect("the file"), b"not ours");
        std::fs::remove_dir_all(&directory).expect("cleaned");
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
            // In another process: here it would drop the locks, see `create`.
            let read = std::process::Command::new("cat").arg(&path).output();
            let bytes = read.expect("the database").stdout;
            bytes.windows(15).any(|part| part == b"nezapomenutelna")
        };
        assert!(found());
        store.db.execute("DELETE FROM user", []).expect("deleted");
        assert!(!found());
        drop(store);
        std::fs::remove_dir_all(&directory).expect("cleaned");
    }
}
