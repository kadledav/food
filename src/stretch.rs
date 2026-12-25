//! Some days in a row, looked at together: a week, a month, a quarter. The one
//! place that says what the diary knows of them, so that a hole in it never
//! looks like less fat.

use jiff::civil::Date;
use serde::Serialize;

use crate::days::{ENOUGH, average, complete, is_finished, last_finished};
use crate::nutrition::Values;
use crate::store::DayValues;

#[derive(Debug, Serialize)]
pub struct Stretch {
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

impl Stretch {
    /// `written` are the days with an entry, in their order, maybe also others
    /// than those from `from` to `to`.
    pub fn new(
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
            days: ((to.min(last_finished(today)) - from).get_days() + 1).max(0),
            written: finished().count(),
            complete: whole.len(),
            enough: whole.len() >= ENOUGH,
            over: limit.map(over),
            average: average(&whole),
        }
    }
}
