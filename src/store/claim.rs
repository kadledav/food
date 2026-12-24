//! One server over a database. Two of them would send the same photos to the
//! model twice, and each would take the work of the other for interrupted.

use std::fs::{File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::{Store, unusable};
use crate::error::AppError;

/// The right to be the server of a database, as long as this lives. The system
/// ends it with the process, however that ends; the file that stays means
/// nothing. Other programs, such as `food reset-password`, do not need it.
#[derive(Debug)]
pub struct Claim {
    /// `None` where the file system knows no locks.
    _locked: Option<File>,
}

impl Claim {
    /// To be taken before the database is opened: this closes the file of the
    /// database, which must not happen later, see `Store::create`.
    pub fn take(database: &Path) -> Result<Self, AppError> {
        // Where the database cannot be written, nothing new is left behind.
        Store::create(database)?;
        let writable = OpenOptions::new().write(true).open(database).map(drop);
        writable.map_err(|error| unusable(database, &error.to_string()))?;

        let mut path = database.as_os_str().to_owned();
        path.push("-lock");
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(|error| unusable(Path::new(&path), &error.to_string()))?;
        match file.try_lock() {
            Ok(()) => Ok(Self {
                _locked: Some(file),
            }),
            Err(TryLockError::WouldBlock) => Err(AppError::Internal(format!(
                "another server already runs over the database {}: stop it first, two at once \
                 would pay for the same photos twice",
                database.display()
            ))),
            Err(TryLockError::Error(error)) => {
                tracing::warn!(%error, "no lock: nothing stops a second server over this database");
                Ok(Self { _locked: None })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_has_one_server_at_a_time() {
        let directory = std::env::temp_dir().join(format!("food-claim-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let path = directory.join("food.sqlite");
        let first = Claim::take(&path).expect("nobody else");
        let error = Claim::take(&path).expect_err("a second one").to_string();
        assert!(error.contains("another server"), "{error}");
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert!(Claim::take(&directory.join("other.sqlite")).is_ok());
        drop(first);
        // The file is still there and stops nobody.
        assert!(directory.join("food.sqlite-lock").exists());
        Claim::take(&path).expect("nobody else again");
        std::fs::remove_dir_all(&directory).expect("cleaned");
    }
}
