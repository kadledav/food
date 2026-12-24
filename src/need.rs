//! How much energy the user really needs, as the diary and the weight tell,
//! and a new target from it. Nothing changes until the user agrees.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{complete, last_finished};
use crate::error::AppError;
use crate::nutrition::Values;
use crate::profile::Profile;
use crate::store::{DayValues, Store, Weight};
use crate::target::{Body, Bound, KCAL_PER_KG};
use crate::trend;

/// How far back it looks. Over fewer weeks water in the body hides the change,
/// over more of them the need itself changes.
const DAYS: i32 = 56;
/// The least to tell anything.
const NEEDED: Needed = Needed {
    days: 21,
    complete: 14,
    weights: 6,
};
/// So many days may pass between two complete ones, or since the last one.
/// During a longer gap the weight followed food that nobody knows.
const MAX_GAP: i32 = 4;
/// A need that may be wrong by more is not known, in kcal.
const MAX_ERROR: f64 = 250.0;
/// A smaller difference is not worth a change.
const MIN_CHANGE: f64 = 50.0;
/// Errors that the difference has to be over. It is looked at every day, so
/// sooner or later chance gets over two. Over three it gets once in more than
/// a year, see the simulation in the tests.
const ERRORS: f64 = 3.0;
/// At once, so that a wrong estimate does no harm.
const MAX_STEP: f64 = 150.0;
/// Days without another proposal. Weight follows energy slowly.
const PAUSE: i32 = 21;

#[derive(Debug, Serialize)]
pub struct Need {
    proposal: Option<Proposal>,
    reason: Option<Reason>,
    data: Data,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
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
    NotLess,
    Waiting,
}

/// The days it follows from, without a long gap among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Data {
    /// From the first weighing to the last one.
    days: i32,
    complete: usize,
    weights: usize,
    needed: Needed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
                "Zatím je málo celých dní nebo vážení. Stačí tři týdny bez delší mezery zapisovat \
                 a občas se zvážit."
            }
            Self::Unclear => "Váha teď moc kolísá, potřeba energie z ní nejde poznat.",
            Self::Fits => "Zápisy a váha nic jasně jiného než současný cíl neříkají.",
            // Not that less would come out: nobody is to be led there.
            Self::NotLess => {
                "Ze zápisů a váhy nový cíl navrhnout nejde. Zkontroluj, jestli v zápisech nic \
                 nechybí."
            }
            Self::Waiting => "Další návrh přijde, až bude vidět, co udělal ten minulý.",
        }
    }
}

/// What the user wrote lately.
struct Evidence {
    data: Data,
    /// A day on average, in kcal.
    eaten: f64,
    /// What the body took from its stores or put there, in kcal a day, and
    /// how much of it may well be wrong.
    stored: f64,
    error: f64,
}

impl Evidence {
    /// `days` and `weights` in their order, up to yesterday and today.
    fn new(days: &[DayValues], weights: &[Weight], today: Date) -> Self {
        let whole = complete(days, today);
        let mut next = today;
        let gapless = whole.iter().rev().take_while(|day| {
            let near = (next - day.date).get_days() <= MAX_GAP;
            next = day.date;
            near
        });
        let whole = &whole[whole.len() - gapless.count()..];
        let span = whole.first().zip(whole.last());
        // The weight in the morning is the end of the day before.
        let of_span = |weight: &&Weight| {
            span.is_some_and(|(first, last)| {
                (first.date..=last.date.saturating_add(1.day())).contains(&weight.date)
            })
        };
        let weights: Vec<_> = weights.iter().filter(of_span).copied().collect();
        let course = trend::course(&weights);
        // Only what was eaten between the first weighing and the last one can
        // explain the change.
        let ends = weights.first().zip(weights.last());
        let explains = |day: &&&DayValues| {
            ends.is_some_and(|(first, last)| (first.date..last.date).contains(&day.date))
        };
        let eaten: Vec<_> = whole.iter().filter(explains).collect();
        let sum: Values = eaten.iter().map(|day| day.values).sum();
        Self {
            data: Data {
                days: course.map_or(0, |course| course.days),
                complete: eaten.len(),
                weights: weights.len(),
                needed: NEEDED,
            },
            eaten: (sum.kcal / eaten.len().max(1) as f64).round(),
            stored: course.map_or(0.0, |course| course.per_day * KCAL_PER_KG),
            error: course.map_or(f64::MAX, |course| course.error * KCAL_PER_KG),
        }
    }

    fn is_enough(&self) -> bool {
        let Data {
            days,
            complete,
            weights,
            needed,
        } = self.data;
        days >= needed.days
            && complete >= needed.complete
            // Two of three days, also over more weeks.
            && complete as f64 * f64::from(needed.days) >= f64::from(days) * needed.complete as f64
            && weights >= needed.weights
    }

    fn need(&self) -> f64 {
        self.eaten - self.stored
    }

    /// Less than now is proposed only to who eats enough and does not get
    /// where they want: a diary with holes looks like a small need.
    fn allows_less(&self, body: &Body, low_energy: f64) -> bool {
        body.may_eat_less() && self.eaten >= low_energy && self.stored > body.wanted_change()
    }
}

/// `low_energy` is what far too little for a day begins under.
fn propose(
    evidence: &Evidence,
    profile: &Profile,
    weight_kg: Option<f64>,
    low_energy: f64,
    today: Date,
) -> Result<Proposal, Code> {
    let target = |profile: &Profile| profile.target(weight_kg, today).map(|target| target.kcal);
    let known = profile.body(weight_kg, today).zip(target(profile));
    let (body, present) = known.ok_or(Code::NoProfile)?;
    if !evidence.is_enough() {
        return Err(Code::FewData);
    }
    if evidence.error > MAX_ERROR {
        return Err(Code::Unclear);
    }
    let need = evidence.need();
    let wanted = body.energy(need);
    let change = wanted.kcal - present;
    let clear = MIN_CHANGE.max(evidence.error * ERRORS);
    if change.abs() < clear {
        let is_less = change - wanted.ignored <= -clear;
        return Err(if is_less { Code::NotLess } else { Code::Fits });
    }
    if change < 0.0 && !evidence.allows_less(&body, low_energy) {
        return Err(Code::NotLess);
    }
    let step = present + change.clamp(-MAX_STEP, MAX_STEP);
    let step = ((step / 10.0).round() * 10.0).max(wanted.least);
    // What accepting will really give.
    let mut next = profile.clone();
    next.set_energy(weight_kg, today, step);
    let kcal = target(&next).unwrap_or(present);
    if (kcal - present).abs() < MIN_CHANGE {
        return Err(Code::Fits);
    }
    Ok(Proposal {
        kcal,
        present,
        need: (need / 10.0).round() * 10.0,
        eaten: evidence.eaten,
        per_week: (evidence.stored / KCAL_PER_KG * 700.0).round() / 100.0,
        bound: wanted.bound.filter(|_| kcal == wanted.kcal),
    })
}

pub fn need(store: &Store, user: i64, today: Date) -> Result<Need, AppError> {
    let choice = store.energy_choice(user)?;
    let yesterday = last_finished(today);
    let from = yesterday.saturating_sub((DAYS - 1).days());
    let from = choice.counts_from.map_or(from, |since| from.max(since));
    let evidence = Evidence::new(
        &store.days(user, from, yesterday)?,
        &store.weights(user, from, today)?,
        today,
    );
    let (_, profile) = store.profile(user)?;
    let weight = trend::weight_on(store, user, today)?;
    let low_energy = Allowance::new(store, user, today)?.low_energy();
    let until = choice.quiet_until.filter(|until| *until > today);
    let proposal = match propose(&evidence, &profile, weight, low_energy, today) {
        Err(Code::NoProfile) => Err(Code::NoProfile),
        _ if until.is_some() => Err(Code::Waiting),
        proposal => proposal,
    };
    Ok(Need {
        reason: proposal.as_ref().err().map(|code| Reason {
            code: *code,
            message: code.message(),
            until: until.filter(|_| *code == Code::Waiting),
        }),
        proposal: proposal.ok(),
        data: evidence.data,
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
    // The same days would push it further and further.
    store.count_energy_from(user, today)?;
    pause(store, user, today)
}

pub fn refuse(store: &Store, user: i64, today: Date) -> Result<(), AppError> {
    pause(store, user, today)
}

fn pause(store: &Store, user: i64, today: Date) -> Result<(), AppError> {
    store.pause_energy(user, today.saturating_add(PAUSE.days()))
}

/// Days with another activity say nothing about the need with this one.
pub fn activity_changed(store: &Store, user: i64, today: Date) -> Result<(), AppError> {
    store.count_energy_from(user, today)
}

#[cfg(test)]
mod tests;
