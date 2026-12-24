//! Counts who is doing something, so that neither one user nor all of them
//! together do too much of it at once.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Crowd {
    /// How many places each user has.
    users: Mutex<HashMap<i64, usize>>,
    of_user: usize,
    of_all: usize,
}

/// Taken as long as this lives.
pub struct Place<'a> {
    crowd: &'a Crowd,
    user: i64,
}

impl Crowd {
    pub fn new(of_user: usize, of_all: usize) -> Self {
        Self {
            users: Mutex::default(),
            of_user,
            of_all,
        }
    }

    fn users(&self) -> MutexGuard<'_, HashMap<i64, usize>> {
        self.users.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` when there is no place for this user.
    pub fn enter(&self, user: i64) -> Option<Place<'_>> {
        let mut users = self.users();
        if users.values().sum::<usize>() >= self.of_all {
            return None;
        }
        let count = users.entry(user).or_default();
        if *count >= self.of_user {
            return None;
        }
        *count += 1;
        Some(Place { crowd: self, user })
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut users = self.crowd.users();
        if let Some(count) = users.get_mut(&self.user) {
            *count -= 1;
            if *count == 0 {
                users.remove(&self.user);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_and_all_together_have_so_many_places() {
        let crowd = Crowd::new(3, 5);
        let mut first: Vec<_> = (0..3).map(|_| crowd.enter(1)).collect();
        assert!(first.iter().all(Option::is_some));
        assert!(crowd.enter(1).is_none());
        let second = [crowd.enter(2), crowd.enter(2)];
        assert!(second.iter().all(Option::is_some));
        assert!(crowd.enter(2).is_none() && crowd.enter(3).is_none());
        first.pop();
        assert!(crowd.enter(3).is_some());
        drop((first, second));
        assert!(crowd.users().is_empty());
    }
}
