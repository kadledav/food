//! Some days in a row, looked at together: a week, a month, a quarter. The one
//! place that says what the diary knows of them, so that a hole in it never
//! looks like less fat.

use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{ENOUGH, average, complete, is_finished, last_finished, over, total};
use crate::nutrition::{Values, tenths};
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
    /// Written days over the limit of the diet, `None` without it. Those that
    /// are not complete are there too: the rest of them would only add to it.
    over: Option<usize>,
    /// Of the complete days. The others have less in them than was eaten, so
    /// they would make it look better than it is.
    average: Option<Values>,
    /// Of the complete days together: what one or two of them had is told
    /// instead of an average.
    total: Option<Values>,
}

/// How the averages differ from those of an earlier stretch.
#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    fat: f64,
    energy: f64,
}

impl Stretch {
    /// `written` are the days with an entry, in their order, maybe also others
    /// than those from `from` to `to`.
    pub fn new(
        written: &[DayValues],
        (from, to): (Date, Date),
        today: Date,
        allowance: &Allowance,
    ) -> Self {
        let first = written.partition_point(|day| day.date < from);
        let end = written.partition_point(|day| day.date <= to);
        let written = &written[first..end];
        let whole = complete(written, today);
        let finished = || written.iter().filter(|day| is_finished(day, today));
        Self {
            from,
            to,
            days: ((to.min(last_finished(today)) - from).get_days() + 1).max(0),
            written: finished().count(),
            complete: whole.len(),
            enough: whole.len() >= ENOUGH,
            over: allowance.limits.and_then(|_| over(finished(), allowance)),
            average: average(&whole),
            total: total(&whole),
        }
    }

    /// `None` when a written day of either is not complete: with the rest of it
    /// the change could be another one, even the opposite.
    pub fn change_since(&self, earlier: &Self, allowance: &Allowance) -> Option<Change> {
        let (now, before) = (self.sure_average()?, earlier.sure_average()?);
        Some(Change {
            fat: tenths(allowance.fat_of(now) - allowance.fat_of(before)),
            energy: now.kcal - before.kcal,
        })
    }

    /// The average when it is of all the written days and there are enough of them.
    fn sure_average(&self) -> Option<&Values> {
        let is_sure = self.enough && self.complete == self.written;
        self.average.as_ref().filter(|_| is_sure)
    }
}
