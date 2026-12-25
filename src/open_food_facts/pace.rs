//! How often Open Food Facts may be asked, by all users of this server
//! together: they count the questions of one address.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;

use super::Refusal;

const PERIOD: Duration = Duration::from_secs(60);

/// At most so many questions in a minute.
pub struct Limits {
    pub of_all: usize,
    /// Of one user: the others can always ask something too.
    pub of_user: usize,
}

pub struct Pace {
    limits: Limits,
    /// Calls of the last `PERIOD` and who wanted them, the oldest first.
    calls: VecDeque<(Instant, i64)>,
    /// They said that it was too many.
    quiet_until: Option<Instant>,
}

impl Pace {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            calls: VecDeque::new(),
            quiet_until: None,
        }
    }

    /// Counts a call, or refuses it.
    pub fn call(&mut self, user: i64, now: Instant) -> Result<(), Refusal> {
        while let Some((first, _)) = self.calls.front()
            && now.duration_since(*first) >= PERIOD
        {
            self.calls.pop_front();
        }
        let quiet = self.quiet_until.is_some_and(|until| now < until);
        let own = self.calls.iter().filter(|(_, who)| *who == user).count();
        if quiet || self.calls.len() >= self.limits.of_all || own >= self.limits.of_user {
            return Err(Refusal::Busy);
        }
        self.calls.push_back((now, user));
        Ok(())
    }

    /// They want to be left alone for a while.
    pub fn pause(&mut self, now: Instant) {
        self.quiet_until = Some(now + PERIOD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_pace_is_limited() {
        let mut pace = Pace::new(Limits {
            of_all: 10,
            of_user: 6,
        });
        let now = Instant::now();
        let (eva, jan) = (1, 2);
        for _ in 0..6 {
            assert_eq!(pace.call(eva, now), Ok(()));
        }
        assert_eq!(pace.call(eva, now), Err(Refusal::Busy), "the rest is jan's");
        for _ in 6..10 {
            assert_eq!(pace.call(jan, now), Ok(()));
        }
        assert_eq!(pace.call(jan, now + PERIOD / 2), Err(Refusal::Busy));
        assert_eq!(pace.call(jan, now + PERIOD), Ok(()));
        pace.pause(now + PERIOD * 2);
        assert_eq!(pace.call(eva, now + PERIOD * 2), Err(Refusal::Busy));
        assert_eq!(pace.call(eva, now + PERIOD * 3), Ok(()));
    }
}
