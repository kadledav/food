//! Failed logins in the log of the app, for whoever looks after the server;
//! a refused return from Google and a wrong key of a shortcut are too, and so is a failed proof of who does
//! what an open phone is not enough for, a new password of one's own included.
//!
//! The line never says which name, password or key was tried, and a flood of
//! guesses cannot fill the disk with it: `count` is how many there were since
//! the line before. Other programs read it, so its words must not change.

use std::sync::{Mutex, PoisonError};

/// At most one line in so many seconds.
const PAUSE_SECONDS: i64 = 10;

#[derive(Default)]
pub struct Refusals(Mutex<State>);

#[derive(Default)]
struct State {
    /// When the last line was written.
    said: Option<i64>,
    unsaid: u64,
}

impl Refusals {
    pub fn note(&self, now: i64) {
        if let Some(count) = self.due(now) {
            tracing::warn!(count, "login failed");
        }
    }

    /// How many to write about, when it is time to.
    fn due(&self, now: i64) -> Option<u64> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.unsaid += 1;
        // A clock set back must not silence it.
        let silent = |said: i64| (0..PAUSE_SECONDS).contains(&(now - said));
        if state.said.is_some_and(silent) {
            return None;
        }
        state.said = Some(now);
        Some(std::mem::take(&mut state.unsaid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_is_a_line_in_ten_seconds() {
        let refusals = Refusals::default();
        assert_eq!(refusals.due(100), Some(1));
        for _ in 0..500 {
            assert_eq!(refusals.due(109), None);
        }
        assert_eq!(refusals.due(110), Some(501));
        assert_eq!(refusals.due(50), Some(1));
    }
}
