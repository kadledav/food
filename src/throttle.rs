//! Slows down guessing of passwords without locking anybody out for long.
//!
//! Every attempt counts as a failure from its start, so parallel ones cannot
//! get around it; a success forgets them. After a few free failures an
//! account has to pause between attempts, at most a minute. All accounts
//! together share a budget, which also limits the work with hashing.
//! A device that has already been logged in to the account is counted alone:
//! somebody else's guessing never stops its owner.

use std::collections::HashMap;

use crate::store::KeyKind;

/// Failures in a row that cost nothing.
const FREE_FAILURES: u32 = 5;
/// Pause after the last free failure; it doubles with every further one.
const FIRST_PAUSE_SECONDS: i64 = 5;
const MAX_PAUSE_SECONDS: i64 = 60;
/// After this long without a failure they are forgotten.
const FORGET_SECONDS: i64 = 15 * 60;
/// Most sources remembered at once.
const MAX_SOURCES: usize = 500;
/// The shared budget: attempts at once, and seconds until one comes back.
const BUDGET: i64 = 30;
const REFILL_SECONDS: i64 = 2;

/// Who tries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// Anybody, for the account of this name, whether it exists or not.
    Account(String),
    /// A device known to the account, by the digest of its token.
    Device(String),
    /// Somebody logged in who proves the password again.
    User(i64),
    /// Somebody logged in who proves who they are, with a code of the second
    /// step when that is on. Apart from `User`, where a right password alone
    /// ends the pauses.
    Proof(i64),
    /// Setup of the first account.
    Setup,
    /// Anybody with a wrong personal key of this kind. A right one is never
    /// counted, so nobody's guessing stops its owner.
    Key(KeyKind),
}

#[derive(Default)]
pub struct Throttle {
    sources: HashMap<Source, Failures>,
    /// When the whole shared budget is available again.
    full_at: i64,
}

#[derive(Default)]
struct Failures {
    count: u32,
    last: i64,
}

impl Failures {
    /// Seconds until the next attempt is allowed; 0 when it is.
    fn wait(&self, now: i64) -> i64 {
        let Some(paid) = self.count.checked_sub(FREE_FAILURES) else {
            return 0;
        };
        let pause = (FIRST_PAUSE_SECONDS << paid.min(10)).min(MAX_PAUSE_SECONDS);
        let since = now - self.last;
        // A clock set back must not lock anybody out until it catches up.
        if (0..pause).contains(&since) {
            pause - since
        } else {
            0
        }
    }

    fn is_forgotten(&self, now: i64) -> bool {
        now - self.last >= FORGET_SECONDS
    }
}

impl Throttle {
    /// Starts an attempt, or says how many seconds to wait for one.
    pub fn attempt(&mut self, source: &Source, now: i64) -> Result<(), i64> {
        self.sources
            .retain(|_, failures| !failures.is_forgotten(now));
        let wait = self
            .sources
            .get(source)
            .map_or(0, |failures| failures.wait(now));
        if wait > 0 {
            return Err(wait);
        }
        // The budget is for logging in: an old key in a shortcut that runs by
        // itself must not use it up.
        if !matches!(
            source,
            Source::Device(_) | Source::User(_) | Source::Proof(_) | Source::Key(_)
        ) {
            self.spend(now)?;
        }
        if self.sources.len() >= MAX_SOURCES && !self.sources.contains_key(source) {
            self.forget_oldest();
        }
        let failures = self.sources.entry(source.clone()).or_default();
        failures.count = failures.count.saturating_add(1);
        failures.last = now;
        Ok(())
    }

    /// The attempt was right after all.
    pub fn succeeded(&mut self, source: &Source) {
        self.sources.remove(source);
    }

    fn spend(&mut self, now: i64) -> Result<(), i64> {
        // Also when the clock was set back.
        let begin = if (now..=now + BUDGET * REFILL_SECONDS).contains(&self.full_at) {
            self.full_at
        } else {
            now
        };
        let after = begin + REFILL_SECONDS;
        let over = after - (now + BUDGET * REFILL_SECONDS);
        if over > 0 {
            return Err(over);
        }
        self.full_at = after;
        Ok(())
    }

    fn forget_oldest(&mut self) {
        let oldest = self
            .sources
            .iter()
            .min_by_key(|(_, failures)| failures.last);
        if let Some(oldest) = oldest.map(|(source, _)| source.clone()) {
            self.sources.remove(&oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 1_800_000_000;

    fn account(name: &str) -> Source {
        Source::Account(name.to_owned())
    }

    #[test]
    fn pauses_grow_to_a_minute_and_no_further() {
        let mut throttle = Throttle::default();
        let who = account("alena");
        for _ in 0..FREE_FAILURES {
            assert_eq!(throttle.attempt(&who, START), Ok(()));
        }
        let mut now = START;
        for pause in [5, 10, 20, 40, 60, 60, 60] {
            assert_eq!(throttle.attempt(&who, now), Err(pause));
            assert_eq!(throttle.attempt(&who, now + pause - 1), Err(1));
            now += pause;
            assert_eq!(throttle.attempt(&who, now), Ok(()));
        }
        throttle.succeeded(&who);
        assert_eq!(throttle.attempt(&who, now), Ok(()));
    }

    #[test]
    fn a_known_device_is_not_stopped_by_a_guesser() {
        let mut throttle = Throttle::default();
        for second in 0..3600 {
            let _ = throttle.attempt(&account("alena"), START + second);
            let _ = throttle.attempt(&account(&format!("jmeno {second}")), START + second);
        }
        let now = START + 3599;
        assert!(throttle.attempt(&account("alena"), now).is_err());
        assert_eq!(
            throttle.attempt(&Source::Device("d".to_owned()), now),
            Ok(())
        );
    }

    /// What README.md says about guessing codes of the second step counts with it.
    #[test]
    fn a_day_of_guessing_has_one_attempt_a_minute() {
        let mut throttle = Throttle::default();
        let who = account("alena");
        let day = START..START + 86_400;
        let tried = day.filter(|now| throttle.attempt(&who, *now).is_ok());
        assert_eq!(tried.count(), 1447);
    }

    #[test]
    fn all_accounts_share_a_budget_that_refills() {
        let mut throttle = Throttle::default();
        let tried = |throttle: &mut Throttle, now| {
            let names = (0..100).map(|n| account(&format!("{now} {n}")));
            names
                .filter(|name| throttle.attempt(name, now).is_ok())
                .count()
        };
        assert_eq!(tried(&mut throttle, START), 30);
        assert_eq!(tried(&mut throttle, START + 1), 0);
        assert_eq!(tried(&mut throttle, START + 20), 10);
        assert_eq!(tried(&mut throttle, START + 1000), 30);
        // The clock was set back by a day.
        assert_eq!(tried(&mut throttle, START - 86_400), 30);
    }

    #[test]
    fn wrong_keys_of_shortcuts_leave_the_budget_to_accounts() {
        let mut throttle = Throttle::default();
        for _ in 0..FREE_FAILURES {
            assert_eq!(
                throttle.attempt(&Source::Key(KeyKind::Shortcut), START),
                Ok(())
            );
        }
        let names = (0..BUDGET).map(|n| account(&n.to_string()));
        for name in names {
            assert_eq!(throttle.attempt(&name, START), Ok(()));
        }
        assert!(throttle.attempt(&account("one more"), START).is_err());
    }

    #[test]
    fn remembers_a_limited_number_of_sources() {
        let mut throttle = Throttle::default();
        for n in 0..2000 {
            let _ = throttle.attempt(&Source::User(n), START);
        }
        assert_eq!(throttle.sources.len(), MAX_SOURCES);
    }

    #[test]
    fn failures_are_forgotten_after_a_quiet_time() {
        let mut throttle = Throttle::default();
        for _ in 0..FREE_FAILURES {
            let _ = throttle.attempt(&Source::Setup, START);
        }
        assert!(throttle.attempt(&Source::Setup, START).is_err());
        assert!(
            throttle
                .attempt(&Source::Setup, START + FORGET_SECONDS)
                .is_ok()
        );
        assert_eq!(throttle.sources[&Source::Setup].count, 1);
    }
}
