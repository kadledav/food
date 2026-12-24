//! When old data may be deleted. That cannot be undone, and only the clock of
//! the server says what is old. A clock that is suddenly far ahead may be
//! wrong, so then the cleaning waits until the server has run for a day:
//! enough to notice it and to put it right.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// How often to ask, in seconds.
pub const EVERY: u64 = 3600;
/// The longest time without a cleaning that is not suspicious.
const LONGEST_BREAK: i64 = 14 * 24 * 3600;
/// So many rounds of `EVERY` have to pass after a longer one.
const ROUNDS: u32 = 24;

/// What is known about the cleaning, kept in a file beside the database, so
/// that a restart does not make a wrong clock right.
pub struct Cleaning {
    path: PathBuf,
    /// Seconds since 1970; `None` before the first one.
    last: Option<i64>,
    /// How many times the server has run for `EVERY` since the clock is in
    /// doubt, in all its runs.
    rounds: u32,
}

impl Cleaning {
    pub fn new(database: &Path) -> Self {
        let mut path = database.as_os_str().to_owned();
        path.push("-cleaned");
        let path = PathBuf::from(path);
        // Without the file, or with nonsense in it, nothing is suspicious.
        let known = fs::read_to_string(&path).unwrap_or_default();
        let mut known = known.split_whitespace();
        let last = known.next().and_then(|last| last.parse().ok());
        let rounds = known.next().and_then(|rounds| rounds.parse().ok());
        Self {
            path,
            last,
            rounds: rounds.unwrap_or(0),
        }
    }

    /// May old data be deleted by this clock? `has_run` says that the server
    /// has run for `EVERY` since the last question.
    pub fn is_due(&mut self, now: i64, has_run: bool) -> bool {
        let Some(days) = self.break_in_days(now) else {
            self.rounds = 0;
            return true;
        };
        if has_run {
            self.rounds += 1;
            self.keep();
        } else {
            tracing::warn!(
                "the clock is {days} days after the last cleaning: if it is right, nothing needs \
                 to be done, old data are deleted once the server has run for a day"
            );
        }
        self.rounds >= ROUNDS
    }

    /// Remembers that old data were deleted.
    pub fn done(&mut self, now: i64) {
        (self.last, self.rounds) = (Some(now), 0);
        self.keep();
    }

    /// How long nothing was deleted, when it is suspiciously long.
    fn break_in_days(&self, now: i64) -> Option<i64> {
        let since = now - self.last?;
        (since > LONGEST_BREAK).then_some(since / (24 * 3600))
    }

    fn keep(&self) {
        if let Err(error) = self.write() {
            tracing::warn!(%error, "the time of the last cleaning was not kept");
        }
    }

    /// Whole or not at all: half of it would forget the last time.
    fn write(&self) -> io::Result<()> {
        let Some(last) = self.last else {
            return Ok(());
        };
        let mut new = self.path.clone().into_os_string();
        new.push("-new");
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&new)?;
        writeln!(file, "{last} {}", self.rounds)?;
        file.sync_all()?;
        fs::rename(&new, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const DAY: i64 = 24 * 3600;

    #[test]
    fn a_clock_far_ahead_deletes_nothing_for_a_day() {
        let directory = std::env::temp_dir().join(format!("food-cleaning-{}", std::process::id()));
        fs::create_dir_all(&directory).expect("a directory");
        let database = directory.join("food.sqlite");
        let start = || Cleaning::new(&database);

        // Nothing is known at first, then it goes on every hour.
        let mut cleaning = start();
        assert!(cleaning.is_due(NOW, false));
        cleaning.done(NOW);
        assert!(cleaning.is_due(NOW + 3600, true));
        // Not after a restart, nor after a short holiday.
        assert!(start().is_due(NOW + 60, false));
        assert!(start().is_due(NOW + 14 * DAY, false));

        // Restarts do not make a wrong clock right, and a right one is fine.
        let wrong = NOW + 400 * DAY;
        for _ in 0..50 {
            assert!(!start().is_due(wrong, false));
        }
        assert!(!cleaning.is_due(wrong, true), "also while it runs");
        assert!(start().is_due(NOW + DAY, false));

        // After a long holiday it is only later, whatever the restarts.
        let mut waited = 1;
        while !start().is_due(wrong + i64::from(waited) * 3600, true) {
            waited += 1;
        }
        assert_eq!(waited + 1, 24);
        start().done(wrong + DAY);
        assert!(start().is_due(wrong + 2 * DAY, false));

        fs::write(directory.join("food.sqlite-cleaned"), "?").expect("nonsense");
        assert!(start().is_due(NOW, false));
        fs::remove_dir_all(&directory).expect("cleaned");
    }
}
