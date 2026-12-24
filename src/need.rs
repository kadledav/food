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
use crate::summary;
use crate::target::{Body, Bound, Energy, KCAL_PER_KG, is_over_target};
use crate::trend;
use crate::week::was_low;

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
/// Errors that the need may well be off by. The target fits only when it
/// would be right within `CLOSE` even then, in kcal: that is a quarter of a
/// kilogram a week.
const FIT_ERRORS: f64 = 1.5;
const CLOSE: f64 = 250.0;
/// Fewer days of waiting are not worth a word.
const WORTH_WAITING: i32 = 7;
/// At once, so that a wrong estimate does no harm.
const MAX_STEP: f64 = 150.0;
/// A target less than this under the need changes the weight so little, in
/// kcal, that nobody sees it for weeks.
const HARDLY: f64 = 150.0;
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
    /// What keeps the weight; without a bound `kcal` is this and what the goal
    /// takes or adds.
    need: f64,
    eaten: f64,
    per_week: f64,
    /// Where the need and the goal lead in the end.
    wanted: f64,
    /// Why `kcal` is not just the need with what the goal takes or adds.
    bound: Option<Bound>,
    /// Who wants to lose hardly will: `bound` is the lowest target that there
    /// is, and it is near the need.
    still: bool,
}

/// Why there is no proposal.
#[derive(Debug, Serialize)]
struct Reason {
    code: Code,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<Date>,
    /// With `NotSure`: for so many more days of writing and weighing it gets
    /// surer. That it will be sure then nobody can promise.
    #[serde(skip_serializing_if = "Option::is_none")]
    days: Option<i32>,
    /// When clearly more is eaten than the target.
    #[serde(skip_serializing_if = "Option::is_none")]
    over: Option<Over>,
}

/// A day on average against the present target.
#[derive(Debug, PartialEq, Serialize)]
struct Over {
    eaten: f64,
    target: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Code {
    NoProfile,
    FewData,
    NotSure,
    Unclear,
    Fits,
    NotLess,
    Lowest(#[serde(skip)] Lowest),
    Waiting,
}

/// About who wants to lose and does not get there, while the target is the
/// lowest already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lowest {
    /// The weight will hardly change with it; else it goes down slower.
    still: bool,
    /// Something may as well be missing in the diary.
    doubt: bool,
    /// Not near the lowest healthy weight, where nobody is to be led on.
    may_lose: bool,
}

/// Who writes every portion too small looks like one with a small need.
const PORTIONS: &str = "Zkontroluj i velikost porcí v zápisech.";

impl Lowest {
    fn message(self) -> String {
        let begin = if self.doubt {
            "Buď v zápisech něco chybí, nebo už cíl níž jít nemůže"
        } else {
            "Níž už cíl jít nemůže, jídla by bylo málo"
        };
        let then = if self.still {
            "Při současném pohybu se váha nejspíš skoro nezmění"
        } else {
            "Hubnutí proto půjde pomaleji"
        };
        match (self.doubt, self.may_lose) {
            (false, false) => format!("{begin}. {then}. {PORTIONS}"),
            (false, true) => {
                format!("{begin}. {then}, pomůže spíš víc pohybu než míň jídla. {PORTIONS}")
            }
            (true, false) => format!("{begin}."),
            (true, true) => format!("{begin} a pomůže spíš víc pohybu než míň jídla."),
        }
    }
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
    fn message(self) -> String {
        let message = match self {
            Self::Lowest(lowest) => return lowest.message(),
            Self::NoProfile => {
                "Doplň v profilu výšku, rok narození, pohlaví, aktivitu, záměr a váhu."
            }
            Self::FewData => {
                "Zatím je málo celých dní nebo vážení. Stačí tři týdny bez delší mezery zapisovat \
                 a občas se zvážit."
            }
            Self::Unclear => "Váha teď moc kolísá, potřeba energie z ní nejde poznat.",
            Self::NotSure => "Ze zápisů a váhy to zatím nejde říct jistě.",
            Self::Fits => "Podle zápisů a váhy cíl zhruba sedí.",
            // Not that less would come out: nobody is to be led there.
            Self::NotLess => {
                "Ze zápisů a váhy nový cíl navrhnout nejde. Zkontroluj, jestli v zápisech nic \
                 nechybí."
            }
            Self::Waiting => "Další návrh přijde, až bude vidět, co udělal ten minulý.",
        };
        message.to_owned()
    }
}

/// What the user is told about too little food.
#[derive(Debug, Clone, Copy)]
struct Little {
    /// Less is far too little for a day.
    under: f64,
    /// Does the summary of the last week say to eat more?
    in_summary: bool,
}

impl Little {
    /// Is it said now, or was it on any of `days` from `since` on?
    fn is_told(&self, days: &[DayValues], since: Date) -> bool {
        self.in_summary || was_low(days, since, self.under)
    }
}

/// What the user wrote lately.
struct Evidence {
    data: Data,
    /// The first day that counts.
    since: Option<Date>,
    /// A day on average, in kcal.
    eaten: f64,
    /// What the body took from its stores or put there, in kcal a day, and
    /// how much of it may well be wrong.
    stored: f64,
    error: f64,
}

impl Evidence {
    /// `days` and `weights` in their order, up to yesterday and today. Days
    /// with less energy than `least` do not count.
    fn new(days: &[DayValues], weights: &[Weight], today: Date, least: f64) -> Self {
        let mut whole = complete(days, today);
        whole.retain(|day| day.values.kcal >= least);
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
            since: span.map(|(first, _)| first.date),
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

    /// For how many days more of writing and weighing the answer gets surer:
    /// until they are as many as count. `None` when it is about that already.
    fn days_left(&self, today: Date) -> Option<i32> {
        let left = DAYS - (today - self.since?).get_days();
        (left >= WORTH_WAITING).then_some(left)
    }

    /// Less than now is proposed only to who eats enough and does not get
    /// where they want: a diary with holes looks like a small need. Nobody
    /// needs less than the `least` that is safe, which is what the body takes
    /// at rest or more.
    fn allows_less(&self, body: &Body, least: f64, low_energy: f64) -> bool {
        body.may_eat_less()
            && self.eaten >= low_energy
            && self.need() >= least
            && self.stored > body.wanted_change()
    }
}

/// The proposal and what it comes from. Days with far too little energy are
/// more likely holes in the diary than a small need, but nobody can tell. So
/// they count where that is careful: always when more is proposed, as without
/// them who really eats little on some days would seem to need more. Less is
/// proposed only when it follows from the other days too, and never when the
/// user is told about too little food, or was in that time: nobody is to read
/// both.
fn decide(
    days: &[DayValues],
    weights: &[Weight],
    profile: &Profile,
    weight_kg: Option<f64>,
    little: Little,
    today: Date,
) -> (Evidence, Result<Proposal, Code>) {
    let of = |least| {
        let evidence = Evidence::new(days, weights, today, least);
        let proposal = propose(&evidence, profile, weight_kg, little, today);
        (evidence, proposal)
    };
    let is_less = |proposal: &Result<Proposal, Code>| {
        let proposal = proposal.as_ref();
        proposal.is_ok_and(|proposal| proposal.kcal < proposal.present)
    };
    let (all, proposal) = of(0.0);
    let since = all.since.unwrap_or(today);
    let is_told = little.is_told(days, since);
    let (enough, less) = of(little.under);
    let proposal = match proposal {
        proposal if !is_less(&proposal) => proposal,
        _ if is_less(&less) && !is_told => return (enough, less),
        _ => Err(Code::NotLess),
    };
    // Do the small days make the need look small?
    let doubt = is_told || !enough.is_enough() || enough.need() - all.need() > MIN_CHANGE;
    let proposal = proposal.map_err(|code| {
        let compared = Compared::new(&all, profile, weight_kg, today);
        let lowest = compared.and_then(|compared| compared.lowest(&all, code, doubt));
        lowest.map_or(code, Code::Lowest)
    });
    (all, proposal)
}

/// What the evidence says against the present target.
struct Compared {
    body: Body,
    present: f64,
    wanted: Energy,
    /// From the present target to the wanted one, and further when that one
    /// is held up: it tells how sure a smaller need is.
    change: f64,
}

impl Compared {
    /// `None` with a profile that is not filled in.
    fn new(
        evidence: &Evidence,
        profile: &Profile,
        weight_kg: Option<f64>,
        today: Date,
    ) -> Option<Self> {
        let body = profile.body(weight_kg, today)?;
        let present = profile.target(weight_kg, today)?.kcal;
        let wanted = body.energy(evidence.need());
        Some(Self {
            body,
            present,
            wanted,
            change: wanted.kcal - present - wanted.held,
        })
    }

    /// Why nothing is proposed for a change that is not clear.
    fn unproven(&self, evidence: &Evidence, clear: f64) -> Code {
        if self.change - self.wanted.ignored <= -clear || evidence.need() < self.wanted.least {
            Code::NotLess
        } else if self.change.abs() + evidence.error * FIT_ERRORS <= CLOSE {
            Code::Fits
        } else {
            Code::NotSure
        }
    }

    /// Is it rather that the target cannot go lower than what `code` says?
    fn lowest(&self, evidence: &Evidence, code: Code, doubt: bool) -> Option<Lowest> {
        let is_lowest = self.wanted.bound.is_some_and(Bound::is_lowest)
            && self.present - self.wanted.kcal < MIN_CHANGE
            && self.body.wanted_change() < 0.0;
        // Nobody needs less than the least: then it surely is the diary.
        let is_possible = evidence.need() >= self.wanted.least;
        let still = hardly_changes(evidence.need(), self.present);
        let is_reason = match code {
            Code::Fits => still,
            Code::NotLess => true,
            _ => false,
        };
        (is_lowest && is_possible && is_reason).then(|| Lowest {
            still,
            doubt,
            may_lose: self.body.may_eat_less(),
        })
    }
}

/// Does a target lead hardly anywhere down?
fn hardly_changes(need: f64, target: f64) -> bool {
    need - target < HARDLY
}

fn propose(
    evidence: &Evidence,
    profile: &Profile,
    weight_kg: Option<f64>,
    little: Little,
    today: Date,
) -> Result<Proposal, Code> {
    let compared = Compared::new(evidence, profile, weight_kg, today).ok_or(Code::NoProfile)?;
    if !evidence.is_enough() {
        return Err(Code::FewData);
    }
    if evidence.error > MAX_ERROR {
        // After three weeks it always is; in the end only when the weight jumps.
        let is_early = evidence.days_left(today).is_some();
        return Err(if is_early {
            Code::NotSure
        } else {
            Code::Unclear
        });
    }
    let clear = MIN_CHANGE.max(evidence.error * ERRORS);
    if compared.change.abs() < clear {
        return Err(compared.unproven(evidence, clear));
    }
    let need = evidence.need();
    let Compared {
        body,
        present,
        mut wanted,
        change,
    } = compared;
    if change < 0.0 {
        if !evidence.allows_less(&body, wanted.least, little.under) {
            return Err(Code::NotLess);
        }
        // With any goal, not only when losing.
        let least = body.least_lower_target();
        if wanted.kcal < least {
            wanted.kcal = least;
            wanted.bound = Some(Bound::TooLittle);
        }
        if present - wanted.kcal < MIN_CHANGE {
            return Err(Code::NotLess);
        }
    }
    let step = present + (wanted.kcal - present).clamp(-MAX_STEP, MAX_STEP);
    let step = ((step / 10.0).round() * 10.0).max(wanted.least);
    // What accepting will really give.
    let mut next = profile.clone();
    next.set_energy(weight_kg, today, step);
    let target = next.target(weight_kg, today);
    let kcal = target.map_or(present, |target| target.kcal);
    if (kcal - present).abs() < MIN_CHANGE {
        return Err(Code::NotLess);
    }
    let bound = if kcal == wanted.kcal {
        wanted.bound
    } else {
        Some(Bound::Step)
    };
    Ok(Proposal {
        kcal,
        present,
        need: (need / 10.0).round() * 10.0,
        eaten: evidence.eaten,
        per_week: (evidence.stored / KCAL_PER_KG * 700.0).round() / 100.0,
        wanted: wanted.kcal,
        bound,
        still: bound.is_some_and(Bound::is_lowest)
            && body.wanted_change() < 0.0
            && hardly_changes(need, kcal),
    })
}

pub fn need(store: &Store, user: i64, today: Date) -> Result<Need, AppError> {
    let choice = store.energy_choice(user)?;
    let yesterday = last_finished(today);
    let from = yesterday.saturating_sub((DAYS - 1).days());
    let from = choice.counts_from.map_or(from, |since| from.max(since));
    let days = store.days(user, from, yesterday)?;
    let weights = store.weights(user, from, today)?;
    let (_, profile) = store.profile(user)?;
    let weight = trend::weight_on(store, user, today)?;
    // As in the last 7 days, which end yesterday.
    let little = Little {
        under: Allowance::new(store, user, yesterday)?.low_energy(),
        in_summary: summary::says_too_little(store, user, today)?,
    };
    let until = choice.quiet_until.filter(|until| *until > today);
    let (evidence, proposal) = decide(&days, &weights, &profile, weight, little, today);
    let proposal = match proposal {
        Err(Code::NoProfile) => Err(Code::NoProfile),
        _ if until.is_some() => Err(Code::Waiting),
        proposal => proposal,
    };
    let compared = Compared::new(&evidence, &profile, weight, today);
    let reason = proposal.as_ref().err().map(|code| Reason {
        code: *code,
        message: code.message(),
        until: until.filter(|_| *code == Code::Waiting),
        days: evidence.days_left(today).filter(|_| *code == Code::NotSure),
        // Not to who was told in that time to eat more.
        over: compared
            .filter(|_| {
                matches!(
                    code,
                    Code::NotSure | Code::Unclear | Code::Fits | Code::Lowest(_)
                )
            })
            .filter(|compared| is_over_target(evidence.eaten, compared.present))
            .filter(|_| !little.is_told(&days, evidence.since.unwrap_or(today)))
            .map(|compared| Over {
                eaten: evidence.eaten,
                target: compared.present,
            }),
    });
    Ok(Need {
        reason,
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
