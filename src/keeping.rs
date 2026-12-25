//! Keeping the weight once it is reached. It is offered once for each target
//! weight. Then the user is told when the trend goes away from it, once, and
//! again only after it came back.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::tenths;
use crate::profile::Profile;
use crate::store::{Kept, Store};
use crate::target::{Goal, lowest_healthy_weight};
use crate::trend;
use crate::week::is_fat_over_now;

/// Further than this the weight went away, in kg. An estimate: over the usual
/// jumps of water, and still little to put right slowly.
const AWAY_KG: f64 = 1.5;
/// So near it came back. Nearer than `AWAY_KG`, or a trend that stays around
/// that would be told about again and again.
const BACK_KG: f64 = 1.0;

#[derive(Debug, Serialize)]
pub struct Keeping {
    offer: Option<Offer>,
    kept: Option<KeptView>,
    away: Option<Away>,
}

/// To keep the weight, for who has reached the target one.
#[derive(Debug, Serialize)]
struct Offer {
    /// The target weight that was reached.
    reached: f64,
    /// What would be kept.
    kg: f64,
    /// The target of energy then and now, `None` without one.
    kcal: Option<f64>,
    present: Option<f64>,
}

#[derive(Debug, Serialize)]
struct KeptView {
    kg: f64,
    since: Date,
}

/// The trend is too far from the kept weight.
#[derive(Debug, PartialEq, Serialize)]
struct Away {
    /// By how much, negative when it is under it.
    by: f64,
    trend: f64,
    /// Of the last weighing: what is told belongs to it.
    date: Date,
    /// `None` when more food would be right, but not after so much fat.
    advice: Option<Advice>,
}

/// The one thing to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Advice {
    /// Never fast: weight that goes down quickly makes gallstones likely.
    LoseSlowly,
    EatMore,
    /// Under the healthy range.
    Doctor,
}

/// What to keep for who weighs `trend`: the wanted weight when it is near, else
/// the present one, but none under the healthy range. `None` for who is even
/// further under it: that is no weight to keep.
fn to_keep(profile: &Profile, trend: f64) -> Option<f64> {
    let is_near = |kg: &f64| (trend - kg).abs() <= AWAY_KG;
    let wanted = profile.target_weight_kg.filter(is_near);
    let least = profile.height_cm.map_or(0.0, lowest_healthy_weight);
    let kg = wanted.unwrap_or_else(|| tenths(trend)).max(least);
    Some(kg).filter(is_near)
}

/// A child is to grow.
fn is_for(profile: &Profile, today: Date) -> bool {
    !profile.is_minor(today)
}

pub fn keeping(store: &Store, user: i64, today: Date) -> Result<Keeping, AppError> {
    let (_, profile) = store.profile(user)?;
    let kept = store.kept_weight(user)?;
    let steady = trend::steady(store, user, today)?.filter(|_| is_for(&profile, today));
    let (offer, away) = match steady {
        Some((date, trend)) => (
            offer(store, user, &profile, trend, today)?,
            match kept {
                Some(kept) => away(store, user, &profile, kept, (date, trend), today)?,
                None => None,
            },
        ),
        None => (None, None),
    };
    Ok(Keeping {
        offer,
        kept: kept.map(|Kept { kg, since, .. }| KeptView { kg, since }),
        away,
    })
}

fn offer(
    store: &Store,
    user: i64,
    profile: &Profile,
    trend: f64,
    today: Date,
) -> Result<Option<Offer>, AppError> {
    let goal = profile.goal.filter(|goal| *goal != Goal::Keep);
    let Some((goal, reached)) = goal.zip(profile.target_weight_kg) else {
        return Ok(None);
    };
    if !trend::is_reached(trend, reached, Some(goal))
        || store.refused_keeping(user)? == Some(reached)
    {
        return Ok(None);
    }
    let weight = trend::weight_on(store, user, today)?;
    let kcal = |profile: &Profile| profile.target(weight, today).map(|target| target.kcal);
    Ok(to_keep(profile, trend).map(|kg| Offer {
        reached,
        kg,
        kcal: kcal(&profile.keeping(kg)),
        present: kcal(profile),
    }))
}

/// `None` also when the user knows about it already.
fn away(
    store: &Store,
    user: i64,
    profile: &Profile,
    kept: Kept,
    (date, trend): (Date, f64),
    today: Date,
) -> Result<Option<Away>, AppError> {
    let by = tenths(trend - kept.kg);
    if (trend - kept.kg).abs() <= AWAY_KG {
        return Ok(None);
    }
    if let Some(told) = kept.told {
        let since = trend::points(store, user, told.saturating_add(1.day()), date)?;
        let is_back = |point: &trend::Point| (point.trend - kept.kg).abs() <= BACK_KG;
        if !since.iter().any(is_back) {
            return Ok(None);
        }
    }
    let least = profile.height_cm.map_or(0.0, lowest_healthy_weight);
    let advice = if by > 0.0 {
        Some(Advice::LoseSlowly)
    } else if trend < least {
        Some(Advice::Doctor)
    } else {
        // That it was little is known from the weight, the diary only stops it.
        (!is_fat_over_now(store, user, today)?).then_some(Advice::EatMore)
    };
    Ok(Some(Away {
        by,
        trend,
        date,
        advice,
    }))
}

/// Makes keeping the weight the goal, when it is still the offer that the user
/// saw. The target of energy follows from the goal by itself. To be run
/// atomically.
pub fn accept(
    store: &Store,
    user: i64,
    revision: i64,
    kg: f64,
    today: Date,
) -> Result<(), AppError> {
    let offered = keeping(store, user, today)?.offer;
    if offered.is_none_or(|offer| offer.kg != kg) {
        return Err(AppError::stale());
    }
    let profile = store.profile_at(user, revision)?.keeping(kg);
    store.set_profile(user, revision, &profile)?;
    goal_changed(store, user, &profile, today)
}

/// Not to be asked again at this target weight.
pub fn refuse(store: &Store, user: i64, reached: f64) -> Result<(), AppError> {
    store.refuse_keeping(user, reached)
}

/// The user knows what the weighing of that day said.
pub fn told(store: &Store, user: i64, weighing: Date, today: Date) -> Result<(), AppError> {
    store.note_told(user, weighing.min(today))
}

/// `profile` has another goal than before. To be run atomically.
pub fn goal_changed(
    store: &Store,
    user: i64,
    profile: &Profile,
    today: Date,
) -> Result<(), AppError> {
    let present = trend::now(store, user, today)?.map(|(_, now)| now.trend);
    let kept = present
        .filter(|_| profile.goal == Some(Goal::Keep) && is_for(profile, today))
        .and_then(|trend| to_keep(profile, trend));
    match kept {
        Some(kg) => store.keep_weight(user, kg, today),
        None => store.stop_keeping(user),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_wanted_or_what_is_but_nothing_unhealthy() {
        // The least healthy weight of 170 cm is 53.5 kg.
        let of = |target: Option<f64>, trend: f64| {
            let profile = Profile {
                height_cm: Some(170.0),
                target_weight_kg: target,
                ..Profile::default()
            };
            to_keep(&profile, trend)
        };
        assert_eq!(of(Some(60.0), 60.2), Some(60.0));
        assert_eq!(of(Some(60.0), 58.5), Some(60.0));
        assert_eq!(of(Some(60.0), 57.04), Some(57.0));
        assert_eq!(of(None, 64.96), Some(65.0));
        assert_eq!(of(Some(53.5), 53.2), Some(53.5));
        assert_eq!(of(None, 52.4), Some(53.5));
        assert_eq!(of(Some(53.5), 51.9), None);
    }
}
