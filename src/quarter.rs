//! A quarter of a year by weeks: where the fat and the energy went over
//! months, and on how many days that stands.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::error::AppError;
use crate::store::{FatSource, Store};
use crate::stretch::Stretch;
use crate::target::Target;

const WEEKS: i32 = 13;
const DAYS_OF_WEEK: i32 = 7;

#[derive(Debug, Serialize)]
pub struct Quarter {
    from: Date,
    to: Date,
    all: Stretch,
    /// From the earliest one, also those with nothing written.
    weeks: Vec<Stretch>,
    fat_sources: Vec<FatSource>,
    target: Option<Target>,
    fat_limit: Option<f64>,
}

/// The weeks end on the same day of the week as the quarter, so all of them
/// are whole. It ends today at the latest.
pub fn quarter(store: &Store, user: i64, date: Date, today: Date) -> Result<Quarter, AppError> {
    let to = date.min(today);
    let from = to.saturating_sub((WEEKS * DAYS_OF_WEEK - 1).days());
    let allowance = Allowance::new(store, user, to)?;
    let limit = allowance.limits.map(|limits| limits.day);
    let written = store.days(user, from, to)?;
    let stretch = |from, to| Stretch::new(&written, (from, to), today, &allowance);
    let weeks = (0..WEEKS).map(|week| {
        let first = from.saturating_add((week * DAYS_OF_WEEK).days());
        stretch(first, first.saturating_add((DAYS_OF_WEEK - 1).days()))
    });
    Ok(Quarter {
        from,
        to,
        all: stretch(from, to),
        weeks: weeks.collect(),
        fat_sources: store.fat_sources(user, from, to)?,
        target: allowance.target,
        fat_limit: limit,
    })
}
