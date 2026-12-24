//! The waist, a number that nobody has to write down, and what it says next to
//! the height.

use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::tenths;
use crate::store::{Store, Waist};
use crate::text::decimal;
use crate::trend;

/// Further than this from the last one it is rather a mistake, in cm: the tape
/// was read from its other side, or it is another number.
const UNUSUAL_CM: f64 = 10.0;

#[derive(Debug, Serialize)]
pub struct Waists {
    points: Vec<Waist>,
    ratio: Option<Ratio>,
}

/// The last waist of the period next to the height.
#[derive(Debug, Serialize)]
struct Ratio {
    /// Of the height.
    share: f64,
    /// A half of the height, in cm.
    half: f64,
}

/// A question to ask before `cm` is stored, when it is far from the last one
/// before that day, or else from the first one after it. The only one of all is
/// compared with what it replaces.
pub fn doubt(store: &Store, user: i64, date: Date, cm: f64) -> Result<Option<String>, AppError> {
    let waists = store.waists(user, Date::MIN, Date::MAX)?;
    let before = waists.iter().rfind(|waist| waist.date < date);
    let nearest = before
        .or_else(|| waists.iter().find(|waist| waist.date > date))
        .or_else(|| waists.first());
    let Some(off) = nearest.map(|waist| tenths(cm - waist.cm)) else {
        return Ok(None);
    };
    if off.abs() <= UNUSUAL_CM {
        return Ok(None);
    }
    let than = if off > 0.0 { "víc" } else { "míň" };
    Ok(Some(format!(
        "{} cm je o {} cm {than} než naposledy. Je to správně?",
        decimal(cm),
        decimal(off.abs())
    )))
}

pub fn waists(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Waists, AppError> {
    let points = store.waists(user, from, to)?;
    let (_, profile) = store.profile(user)?;
    let weight = trend::weight_on(store, user, today)?;
    let height = profile.height_for_waist(weight, today);
    let ratio = points.last().zip(height).map(|(last, height)| Ratio {
        share: (last.cm / height * 100.0).round() / 100.0,
        half: tenths(height / 2.0),
    });
    Ok(Waists { points, ratio })
}
