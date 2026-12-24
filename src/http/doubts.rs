//! How many unusual weights each key of a shortcut sent today. Somebody with a
//! key could else send falling ones until one is usual, and so find out what
//! the owner weighs.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use jiff::civil::Date;

use crate::error::AppError;
use crate::notice;
use crate::store::KeyHolder;

/// Of one key in a day. Then it may send no weight at all: also "stored" and
/// "there is one" would tell something.
const MOST: u32 = 3;

/// Only in memory: whoever has a key cannot restart the server.
#[derive(Default)]
pub struct Doubts(Mutex<Today>);

#[derive(Default)]
struct Today {
    day: Date,
    keys: HashMap<KeyHolder, u32>,
}

impl Doubts {
    /// Does `weigh`, unless the key had its unusual weights of `day` already.
    /// One at a time, so those sent at once count too.
    pub fn limited<T>(
        &self,
        holder: KeyHolder,
        day: Date,
        weigh: impl FnOnce() -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut today = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if today.day != day {
            *today = Today {
                day,
                keys: HashMap::new(),
            };
        }
        if today.keys.get(&holder).is_some_and(|count| *count >= MOST) {
            return Err(AppError::TooMany(notice::TOO_MANY_UNUSUAL.to_owned()));
        }
        let result = weigh();
        if matches!(result, Err(AppError::Doubt { .. })) {
            *today.keys.entry(holder).or_default() += 1;
        }
        result
    }
}
