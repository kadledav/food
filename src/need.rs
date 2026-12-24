//! How much energy the user really needs, as the diary and the weight tell,
//! and a new target from it. Nothing changes until the user agrees.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::nutrition::Values;
use crate::store::Store;
use crate::target::{Bound, Energy, KCAL_PER_KG};
use crate::trend::{self, Course};
use crate::week::complete;

/// How far back it looks. Over fewer weeks water in the body hides the change.
const DAYS: i32 = 42;
/// The least to tell anything.
const NEEDED: Needed = Needed {
    days: 21,
    complete: 14,
    weights: 6,
};
/// A need that may be wrong by more is not known, in kcal.
const MAX_ERROR: f64 = 250.0;
/// A smaller difference is not worth a change.
const MIN_CHANGE: f64 = 50.0;
/// At once, so that a wrong estimate does no harm.
const MAX_STEP: f64 = 150.0;
/// Days without another proposal. Weight follows energy slowly.
const PAUSE_AFTER_ACCEPTING: i32 = 14;
const PAUSE_AFTER_REFUSING: i32 = 21;

#[derive(Debug, Serialize)]
pub struct Need {
    proposal: Option<Proposal>,
    reason: Option<Reason>,
    data: Data,
}

#[derive(Debug, PartialEq, Serialize)]
struct Proposal {
    kcal: f64,
    present: f64,
    need: f64,
    eaten: f64,
    per_week: f64,
    bound: Option<Bound>,
}

/// Why there is no proposal.
#[derive(Debug, Serialize)]
struct Reason {
    code: Code,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<Date>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Code {
    NoProfile,
    FewData,
    Unclear,
    Fits,
    Waiting,
}

#[derive(Debug, Serialize)]
struct Data {
    /// From the first to the last complete day.
    days: i32,
    complete: usize,
    weights: usize,
    needed: Needed,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Needed {
    days: i32,
    complete: usize,
    weights: usize,
}

impl Code {
    fn message(self) -> &'static str {
        match self {
            Self::NoProfile => {
                "Doplň v profilu výšku, rok narození, pohlaví, aktivitu, záměr a váhu."
            }
            Self::FewData => {
                "Zatím je málo celých dní nebo vážení. Stačí tři týdny zapisovat a občas se zvážit."
            }
            Self::Unclear => "Váha teď moc kolísá, potřeba energie z ní nejde poznat.",
            Self::Fits => "Současný cíl odpovídá tomu, co se s váhou děje.",
            Self::Waiting => "Další návrh přijde, až bude vidět, co udělal ten minulý.",
        }
    }
}

/// `energy` gives the target for a need, `present` is the one there is.
fn propose(
    eaten: f64,
    course: &Course,
    present: f64,
    energy: impl Fn(f64) -> Energy,
) -> Result<Proposal, Code> {
    let error = course.error * KCAL_PER_KG;
    if error > MAX_ERROR {
        return Err(Code::Unclear);
    }
    let need = eaten - course.per_day * KCAL_PER_KG;
    let wanted = energy(need);
    let change = wanted.kcal - present;
    if change.abs() < MIN_CHANGE.max(error) {
        return Err(Code::Fits);
    }
    let step = present + change.clamp(-MAX_STEP, MAX_STEP);
    let kcal = ((step / 10.0).round() * 10.0).max(wanted.least);
    Ok(Proposal {
        kcal,
        present,
        need: (need / 10.0).round() * 10.0,
        eaten,
        per_week: (course.per_day * 700.0).round() / 100.0,
        bound: wanted.bound.filter(|_| kcal == wanted.kcal),
    })
}

pub fn need(store: &Store, user: i64, today: Date) -> Result<Need, AppError> {
    let to = today.saturating_sub(1.day());
    let days = store.days(user, to.saturating_sub((DAYS - 1).days()), to)?;
    let whole = complete(&days);
    let span = whole.first().zip(whole.last());
    let course = trend::course(store, user, today, DAYS)?;
    let data = Data {
        days: span.map_or(0, |(first, last)| (last.date - first.date).get_days() + 1),
        complete: whole.len(),
        weights: course.as_ref().map_or(0, |course| course.weights),
        needed: NEEDED,
    };
    let enough = |course: &Course| {
        data.days >= NEEDED.days
            && data.complete >= NEEDED.complete
            && course.weights >= NEEDED.weights
            && course.days >= NEEDED.days - 1
    };

    let (_, profile) = store.profile(user)?;
    let weight = trend::weight_on(store, user, today)?;
    let present = profile.target(weight, today).map(|target| target.kcal);
    let known = present.zip(profile.energy(weight, today));
    let until = store.energy_pause(user)?.filter(|until| *until > today);
    let sum: Values = whole.iter().map(|day| day.values).sum();
    let proposal = match (known, course.filter(enough)) {
        (None, _) => Err(Code::NoProfile),
        _ if until.is_some() => Err(Code::Waiting),
        (_, None) => Err(Code::FewData),
        (Some((present, energy)), Some(course)) => {
            let eaten = (sum.kcal / whole.len() as f64).round();
            propose(eaten, &course, present, energy)
        }
    };
    Ok(Need {
        reason: proposal.as_ref().err().map(|code| Reason {
            code: *code,
            message: code.message(),
            until: until.filter(|_| *code == Code::Waiting),
        }),
        proposal: proposal.ok(),
        data,
    })
}

/// Makes the proposed energy the target, when it is still the one that the
/// user saw. To be run atomically.
pub fn accept(
    store: &Store,
    user: i64,
    revision: i64,
    kcal: f64,
    today: Date,
) -> Result<(), AppError> {
    let proposed = need(store, user, today)?.proposal;
    if proposed.is_none_or(|proposal| proposal.kcal != kcal) {
        return Err(AppError::stale());
    }
    let weight = trend::weight_on(store, user, today)?;
    let (_, mut profile) = store.profile(user)?;
    profile.set_energy(weight, today, kcal);
    store.set_profile(user, revision, &profile)?;
    pause(store, user, today, PAUSE_AFTER_ACCEPTING)
}

pub fn refuse(store: &Store, user: i64, today: Date) -> Result<(), AppError> {
    pause(store, user, today, PAUSE_AFTER_REFUSING)
}

fn pause(store: &Store, user: i64, today: Date, days: i32) -> Result<(), AppError> {
    store.pause_energy(user, today.saturating_add(days.days()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn course(per_day: f64, error: f64) -> Course {
        Course {
            per_day,
            error,
            weights: 28,
            days: 27,
        }
    }

    /// Losing 0.25 kg a week with at least 1700 kcal.
    fn energy(need: f64) -> Energy {
        let kcal = need - 275.0;
        Energy {
            kcal: kcal.max(1700.0),
            least: 1700.0,
            bound: (kcal < 1700.0).then_some(Bound::Resting),
        }
    }

    #[test]
    fn the_target_moves_in_small_steps_to_the_real_need() {
        // Eats 2000 kcal and the weight stands still.
        let propose =
            |per_day, error, present| propose(2000.0, &course(per_day, error), present, energy);
        let kcal =
            |per_day, present| propose(per_day, 0.01, present).map(|p| (p.kcal, p.need, p.bound));
        assert_eq!(kcal(0.0, 2000.0), Ok((1850.0, 2000.0, None)));
        assert_eq!(kcal(0.0, 1850.0), Ok((1730.0, 2000.0, None)));
        assert_eq!(kcal(0.0, 1730.0), Err(Code::Fits));
        assert_eq!(kcal(0.0, 1660.0), Err(Code::Fits), "within the error");
        // Loses half a kilogram a week: needs 550 kcal more.
        assert_eq!(kcal(-0.5 / 7.0, 1730.0), Ok((1880.0, 2550.0, None)));
        assert_eq!(propose(0.0, 0.04, 1500.0), Err(Code::Unclear));
    }

    #[test]
    fn no_step_goes_under_the_floor() {
        let gaining = course(0.05, 0.01);
        let at = |present| propose(1900.0, &gaining, present, energy).map(|p| (p.kcal, p.bound));
        assert_eq!(at(1800.0), Ok((1700.0, Some(Bound::Resting))));
        assert_eq!(at(1700.0), Err(Code::Fits));
        // By hand it may be too low already.
        assert_eq!(at(1200.0), Ok((1700.0, Some(Bound::Resting))));
    }
}
