//! A quarter of a year by weeks: where the fat and the energy went over
//! months, and on how many days that stands.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{ENOUGH, average, complete, is_finished, last_finished};
use crate::error::AppError;
use crate::nutrition::Values;
use crate::store::{DayValues, FatSource, Store};
use crate::target::Target;

const WEEKS: i32 = 13;
const DAYS_OF_WEEK: i32 = 7;

#[derive(Debug, Serialize)]
pub struct Quarter {
    from: Date,
    to: Date,
    all: Part,
    /// From the earliest one, also those with nothing written.
    weeks: Vec<Part>,
    fat_sources: Vec<FatSource>,
    target: Option<Target>,
    fat_limit: Option<f64>,
}

/// Some days in a row, looked at together.
#[derive(Debug, Serialize)]
struct Part {
    from: Date,
    to: Date,
    /// How many of them are over; the other numbers are of these only.
    days: i32,
    written: usize,
    complete: usize,
    /// Are there enough complete ones to say something?
    enough: bool,
    /// Written days over the limit, `None` without one. Those that are not
    /// complete are there too: the rest of them would only add to it.
    over: Option<usize>,
    /// Of the complete days. The others have less in them than was eaten, so
    /// they would make it look better than it is.
    average: Option<Values>,
}

impl Part {
    /// `written` are the days with an entry, in their order, maybe also others
    /// than those from `from` to `to`.
    fn new(
        written: &[DayValues],
        (from, to): (Date, Date),
        today: Date,
        limit: Option<f64>,
    ) -> Self {
        let first = written.partition_point(|day| day.date < from);
        let end = written.partition_point(|day| day.date <= to);
        let written = &written[first..end];
        let whole = complete(written, today);
        let finished = || written.iter().filter(|day| is_finished(day, today));
        let over = |limit| finished().filter(|day| day.values.fat_high > limit).count();
        Self {
            from,
            to,
            days: (to.min(last_finished(today)) - from).get_days() + 1,
            written: finished().count(),
            complete: whole.len(),
            enough: whole.len() >= ENOUGH,
            over: limit.map(over),
            average: average(&whole),
        }
    }
}

/// The weeks end on the same day of the week as the quarter, so all of them
/// are whole. It ends today at the latest.
pub fn quarter(store: &Store, user: i64, date: Date, today: Date) -> Result<Quarter, AppError> {
    let to = date.min(today);
    let from = to.saturating_sub((WEEKS * DAYS_OF_WEEK - 1).days());
    let allowance = Allowance::new(store, user, to)?;
    let limit = allowance.limits.map(|limits| limits.day);
    let written = store.days(user, from, to)?;
    let part = |from, to| Part::new(&written, (from, to), today, limit);
    let weeks = (0..WEEKS).map(|week| {
        let first = from.saturating_add((week * DAYS_OF_WEEK).days());
        part(first, first.saturating_add((DAYS_OF_WEEK - 1).days()))
    });
    Ok(Quarter {
        from,
        to,
        all: part(from, to),
        weeks: weeks.collect(),
        fat_sources: store.fat_sources(user, from, to)?,
        target: allowance.target,
        fat_limit: limit,
    })
}
