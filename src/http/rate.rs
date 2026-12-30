//! How many requests one user may send in a minute, for what a program asks
//! and no person waits for.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::error::AppError;

const MINUTE: i64 = 60;

pub struct Rate {
    most: u32,
    minute: Mutex<Minute>,
}

#[derive(Default)]
struct Minute {
    number: i64,
    users: HashMap<i64, u32>,
}

impl Rate {
    pub fn new(most: u32) -> Self {
        Self {
            most,
            minute: Mutex::default(),
        }
    }

    /// Counts one more request, or says how long to wait.
    pub fn count(&self, user: i64, now: i64) -> Result<(), AppError> {
        let mut minute = self.minute.lock().unwrap_or_else(PoisonError::into_inner);
        let number = now.div_euclid(MINUTE);
        if minute.number != number {
            *minute = Minute {
                number,
                users: HashMap::new(),
            };
        }
        let count = minute.users.entry(user).or_default();
        if *count >= self.most {
            return Err(AppError::Wait(MINUTE - now.rem_euclid(MINUTE)));
        }
        *count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_minute_begins_from_nothing() {
        let rate = Rate::new(2);
        let counted = |user, now| rate.count(user, now).map_err(|error| error.to_string());
        assert_eq!((counted(1, 600), counted(1, 610)), (Ok(()), Ok(())));
        assert_eq!(counted(1, 615), Err(AppError::Wait(45).to_string()));
        assert_eq!(counted(2, 615), Ok(()));
        assert_eq!(counted(1, 660), Ok(()));
    }
}
