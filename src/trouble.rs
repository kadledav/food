//! Which meals were eaten before a trouble. Not which ones caused it.

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};

use crate::error::AppError;
use crate::store::{Eaten, Store, Trouble};

/// So long before a trouble without a meal it counts. Fat is digested for
/// some hours, and earlier meals would only blur the picture.
pub const WINDOW_HOURS: i64 = 6;

/// Troubles that nobody gave a meal to, in the order they came.
pub struct Troubles(Vec<(DateTime, i64)>);

impl Troubles {
    /// Times with ids, in their order.
    pub fn new(came: Vec<(DateTime, i64)>) -> Self {
        Self(came)
    }

    /// For meals eaten in these days.
    pub fn after_meals(store: &Store, user: i64, from: Date, to: Date) -> Result<Self, AppError> {
        // The window may reach over midnight.
        let to = to.saturating_add(1.day());
        let troubles = store.troubles_without_meal(user, from, to, None, u32::MAX)?;
        let times = troubles.iter().map(|trouble| (trouble.at(), trouble.id));
        Ok(Self::new(times.collect()))
    }

    /// The trouble that the meal was marked with, or else the first one that
    /// came soon after it.
    pub fn of(&self, meal: &Eaten) -> Option<i64> {
        meal.trouble.or_else(|| {
            let eaten = meal.when.at();
            let next = self.0.partition_point(|(came, _)| *came < eaten);
            let (came, id) = self.0.get(next)?;
            is_soon(eaten, *came).then_some(*id)
        })
    }
}

/// Is `trouble` about this meal, or soon after it when it is about none?
pub fn is_before(meal: &Eaten, trouble: &Trouble) -> bool {
    match trouble.entry_id {
        Some(marked) => marked == meal.id,
        None => is_soon(meal.when.at(), trouble.at()),
    }
}

fn is_soon(eaten: DateTime, came: DateTime) -> bool {
    eaten <= came && came <= eaten.saturating_add(WINDOW_HOURS.hours())
}
