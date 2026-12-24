//! The waist, a number that nobody has to write down, and what it says next to
//! the height.

use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::tenths;
use crate::store::{Store, Waist};
use crate::trend;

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
