//! What repeats before troubles: counts to look at, not causes.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::Sum;
use std::ops::Add;

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::chance::{Chance, Draws, level_of_each};
use crate::error::AppError;
use crate::meal::Meal;
use crate::nutrition::{Flag, tenths};
use crate::store::{Eaten, Store};
use crate::text::food_key;
use crate::trouble::{Troubles, WINDOW_HOURS};

/// Fewer may well be a coincidence.
const MIN_TROUBLES: usize = 3;
/// How many times as often as other meals it has to be before a trouble.
const TIMES_AS_OFTEN: u64 = 2;
/// How often a diary with troubles that have nothing to do with food may show
/// something: fat, which is the first to think of, and all the rest together.
const CHANCE_OF_FAT: f64 = 0.01;
const CHANCE_OF_REST: f64 = 0.04;
/// The same food again after so many days is likely what was left of it, also
/// when two things are eaten in turn.
const NEAR_DAYS: usize = 2;
const LISTED: usize = 10;

#[derive(Debug, Serialize)]
pub struct Patterns {
    from: Date,
    to: Date,
    troubles: usize,
    window_hours: i64,
    minimum: usize,
    all: Count,
    fat: Option<Fat>,
    meals: Vec<Named>,
    items: Vec<Named>,
    flags: Vec<Flagged>,
}

/// How often something was eaten and how many of these times before a trouble.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
struct Count {
    times: u32,
    before: u32,
}

#[derive(Debug, Serialize)]
struct Named {
    name: String,
    #[serde(flatten)]
    compared: Compared,
}

#[derive(Debug, Serialize)]
struct Flagged {
    flag: Flag,
    #[serde(flatten)]
    compared: Compared,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
struct Compared {
    #[serde(flatten)]
    count: Count,
    /// Meals of the same kinds without it.
    others: Count,
}

#[derive(Debug, Serialize)]
struct Fat {
    limit: f64,
    over: Count,
    within: Count,
    average_before: Option<f64>,
    average_others: Option<f64>,
    stands_out: bool,
}

impl Count {
    fn note(&mut self, before: bool) {
        self.times += 1;
        self.before += u32::from(before);
    }

    fn take(&mut self, before: bool) {
        self.times -= 1;
        self.before -= u32::from(before);
    }

    /// Before a trouble so many times as often as `others`?
    fn is_more_often(self, others: Self) -> bool {
        let share = |a: Self, b: Self| u64::from(a.before) * u64::from(b.times);
        self.before > 0 && share(self, others) >= share(others, self) * TIMES_AS_OFTEN
    }
}

impl Add for Count {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            times: self.times + other.times,
            before: self.before + other.before,
        }
    }
}

impl Compared {
    fn draws(&self) -> Draws {
        Draws {
            all: self.count.times + self.others.times,
            marked: self.count.before + self.others.before,
            drawn: self.count.times,
        }
    }
}

impl Sum for Compared {
    fn sum<I: Iterator<Item = Self>>(kinds: I) -> Self {
        kinds.fold(Self::default(), |sum, kind| Self {
            count: sum.count + kind.count,
            others: sum.others + kind.others,
        })
    }
}

/// All that was eaten at one kind of meal of a day, however many entries it
/// has.
struct Sitting {
    kind: Meal,
    before: bool,
    fat: f64,
    /// Are the flags of all of it known?
    flags_known: bool,
    /// Those of the same kind up to `NEAR_DAYS` before and after.
    before_it: [Option<usize>; NEAR_DAYS],
    after_it: [Option<usize>; NEAR_DAYS],
    /// Those of `before_it` with the same food.
    same: [Option<usize>; NEAR_DAYS],
}

impl Sitting {
    fn repeats(&self) -> bool {
        self.same.iter().any(Option::is_some)
    }
}

/// All sittings by kind, and those that do not repeat the days before.
#[derive(Default)]
struct Totals {
    only_flagged: bool,
    meals: BTreeMap<Meal, Count>,
    cases: BTreeMap<Meal, Count>,
}

struct Cases {
    /// For each kind of meal.
    draws: Vec<Draws>,
    /// Different ones, after the thing.
    troubles: usize,
}

impl Cases {
    fn count(&self) -> u32 {
        self.draws.iter().map(|draws| draws.drawn).sum()
    }
}

/// What may be behind troubles. Fat is before all others.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Thing {
    Fat,
    Meal(String),
    Item(String),
    Flag(Flag),
}

impl Thing {
    fn is_flag(&self) -> bool {
        matches!(self, Self::Flag(_))
    }
}

/// One thing among the meals.
#[derive(Default)]
struct Group {
    /// As it was written last.
    name: String,
    /// The sittings it was eaten at, with the trouble that came.
    at: BTreeMap<usize, Option<i64>>,
}

impl Group {
    fn add(&mut self, sitting: usize, trouble: Option<i64>) {
        let known = self.at.entry(sitting).or_default();
        *known = known.or(trouble);
    }
}

/// A thing that stands out, with how likely it is by chance.
struct Finding {
    thing: Thing,
    group: Group,
    compared: Compared,
    chance: f64,
}

/// The meals of a period as they are compared: only with others of the same
/// kind, because a trouble in the evening comes after every dinner.
#[derive(Default)]
struct Meals {
    sittings: Vec<Sitting>,
    places: BTreeMap<(Date, Meal), usize>,
    groups: BTreeMap<Thing, Group>,
}

impl Meals {
    fn add(&mut self, meal: Eaten, trouble: Option<i64>) {
        let place = (meal.when.date(), meal.when.meal());
        let at = *self.places.entry(place).or_insert_with(|| {
            self.sittings.push(Sitting {
                kind: meal.when.meal(),
                before: false,
                fat: 0.0,
                flags_known: true,
                before_it: [None; NEAR_DAYS],
                after_it: [None; NEAR_DAYS],
                same: [None; NEAR_DAYS],
            });
            self.sittings.len() - 1
        });
        let sitting = &mut self.sittings[at];
        sitting.before |= trouble.is_some();
        sitting.fat += meal.values.fat_high;
        sitting.flags_known &= meal.flags.is_some();
        let items = meal.names.into_iter();
        let items = items.map(|name| (Thing::Item(food_key(&name)), name));
        let title = (Thing::Meal(food_key(&meal.title)), meal.title);
        let flags = meal.flags.into_iter().flatten();
        let flags = flags.map(|flag| (Thing::Flag(flag), String::new()));
        for (thing, name) in items.chain([title]).chain(flags) {
            // A name without a word says nothing.
            if matches!(&thing, Thing::Item(key) | Thing::Meal(key) if key.is_empty()) {
                continue;
            }
            let group = self.groups.entry(thing).or_default();
            group.add(at, trouble);
            group.name = name;
        }
    }

    /// Tells which sittings only repeat the days before.
    fn link_days(&mut self) {
        let mut foods = vec![Vec::new(); self.sittings.len()];
        let eaten = self.groups.iter().filter(|(thing, _)| !thing.is_flag());
        for (number, (_, group)) in eaten.enumerate() {
            for at in group.at.keys() {
                foods[*at].push(number);
            }
        }
        for ((date, kind), at) in &self.places {
            for (place, days) in (1..=NEAR_DAYS as i64).enumerate() {
                let earlier = (date.saturating_sub(days.days()), *kind);
                if let Some(earlier) = self.places.get(&earlier) {
                    let is_same = foods[*at] == foods[*earlier];
                    self.sittings[*at].before_it[place] = Some(*earlier);
                    self.sittings[*at].same[place] = is_same.then_some(*earlier);
                    self.sittings[*earlier].after_it[place] = Some(*at);
                }
            }
        }
    }

    fn is_known(&self, at: usize, only_flagged: bool) -> bool {
        !only_flagged || self.sittings[at].flags_known
    }

    /// What `thing` is compared with, but not where `except` was eaten.
    fn totals(&self, only_flagged: bool, except: Option<&Group>) -> Totals {
        let mut totals = Totals {
            only_flagged,
            ..Totals::default()
        };
        for (at, sitting) in self.sittings.iter().enumerate() {
            let is_left_out = except.is_some_and(|other| other.at.contains_key(&at));
            if is_left_out || !self.is_known(at, only_flagged) {
                continue;
            }
            let all = totals.meals.entry(sitting.kind).or_default();
            all.note(sitting.before);
            if !sitting.repeats() {
                let cases = totals.cases.entry(sitting.kind).or_default();
                cases.note(sitting.before);
            }
        }
        totals
    }

    /// The meals with it, before a trouble only when it was itself, and those
    /// of the same kinds without. The totals are without `except` too.
    fn compared(&self, group: &Group, totals: &Totals, except: Option<&Group>) -> Compared {
        let mut kinds: BTreeMap<_, Compared> = BTreeMap::new();
        for (at, trouble) in &group.at {
            let is_left_out = except.is_some_and(|other| other.at.contains_key(at));
            if is_left_out || !self.is_known(*at, totals.only_flagged) {
                continue;
            }
            let sitting = &self.sittings[*at];
            let kind = kinds.entry(sitting.kind).or_insert_with(|| Compared {
                count: Count::default(),
                others: totals.meals[&sitting.kind],
            });
            kind.count.note(trouble.is_some());
            kind.others.take(sitting.before);
        }
        kinds.into_values().sum()
    }

    /// The same for the test, where days near each other with the thing are one
    /// case, as are those without it and with the same food: what was cooked for
    /// three days was chosen once, and troubles come in rows of days too.
    /// The first day speaks for all of them. If any of them did, what is eaten
    /// often would look worse only for its longer rows.
    fn cases(&self, group: &Group, totals: &Totals) -> Cases {
        let mut kinds: BTreeMap<_, Compared> = BTreeMap::new();
        let mut troubles: BTreeSet<i64> = BTreeSet::new();
        let has = |at: &usize| group.at.contains_key(at);
        for (at, trouble) in &group.at {
            if !self.is_known(*at, totals.only_flagged) {
                continue;
            }
            let sitting = &self.sittings[*at];
            let kind = kinds.entry(sitting.kind).or_insert_with(|| Compared {
                count: Count::default(),
                others: totals.cases.get(&sitting.kind).copied().unwrap_or_default(),
            });
            if !sitting.before_it.iter().flatten().any(has) {
                kind.count.note(trouble.is_some());
                troubles.extend(trouble);
            }
            if !sitting.repeats() {
                kind.others.take(sitting.before);
            }
            // The same food can have another flag or more fat another day.
            for next in sitting.after_it.iter().flatten() {
                let repeated = &self.sittings[*next];
                let first = repeated.same.iter().flatten().find(|earlier| has(earlier));
                if first == Some(at)
                    && !has(next)
                    && repeated.same.iter().flatten().all(has)
                    && self.is_known(*next, totals.only_flagged)
                {
                    kind.others.note(repeated.before);
                }
            }
        }
        Cases {
            draws: kinds.values().map(Compared::draws).collect(),
            troubles: troubles.len(),
        }
    }

    /// Whatever stands out more than chance would do it, from the most
    /// unlikely, but the fat first.
    fn findings(mut self, limit: f64) -> (Vec<Finding>, Self) {
        let mut fat = Group::default();
        for (at, sitting) in self.sittings.iter().enumerate() {
            if sitting.fat > limit {
                // Which trouble it was does not matter for what is a sitting.
                fat.add(at, sitting.before.then_some(at as i64));
            }
        }
        self.link_days();
        let chance = Chance::up_to(self.sittings.len() as u32);
        let (all, flagged) = (self.totals(false, None), self.totals(true, None));
        let groups = std::mem::take(&mut self.groups);
        let groups = groups.into_iter().chain([(Thing::Fat, fat)]);
        let tested: Vec<_> = groups
            .map(|(thing, group)| {
                let totals = if thing.is_flag() { &flagged } else { &all };
                (self.cases(&group, totals), totals, thing, group)
            })
            // Whatever happened after it, it would be too little.
            .filter(|(cases, ..)| cases.count() as usize >= MIN_TROUBLES)
            .collect();
        let rest = tested.iter().filter(|(.., thing, _)| *thing != Thing::Fat);
        let rest: Vec<_> = rest.map(|(cases, ..)| chance.least(&cases.draws)).collect();
        let of_rest = level_of_each(CHANCE_OF_REST, &rest);

        let mut findings: Vec<_> = tested
            .into_iter()
            .filter(|(cases, ..)| cases.troubles >= MIN_TROUBLES)
            .filter_map(|(cases, totals, thing, group)| {
                let compared = self.compared(&group, totals, None);
                let chance = chance.at_least(cases.troubles as u32, &cases.draws);
                let is_fat = thing == Thing::Fat;
                let enough = if is_fat { CHANCE_OF_FAT } else { of_rest };
                let stands_out = chance <= enough && compared.count.is_more_often(compared.others);
                stands_out.then_some(Finding {
                    thing,
                    group,
                    compared,
                    chance,
                })
            })
            .collect();
        findings.sort_by(|a, b| {
            let first = |finding: &Finding| finding.thing != Thing::Fat;
            (first(a).cmp(&first(b)))
                .then(a.chance.total_cmp(&b.chance))
                .then_with(|| a.thing.cmp(&b.thing))
        });
        let mut kept: Vec<Finding> = Vec::new();
        for finding in findings {
            if !kept.iter().any(|other| self.is_only_with(&finding, other)) {
                kept.push(finding);
            }
        }
        (kept, self)
    }

    /// Does it stand out only for being eaten with `other`, like the bread
    /// with the cheese?
    fn is_only_with(&self, finding: &Finding, other: &Finding) -> bool {
        let except = Some(&other.group);
        let totals = self.totals(finding.thing.is_flag(), except);
        let Compared { count, others } = self.compared(&finding.group, &totals, except);
        // Never without it: then nobody can tell them apart.
        count.times >= MIN_TROUBLES as u32 && !count.is_more_often(others)
    }

    fn count(&self) -> Count {
        let mut count = Count::default();
        for sitting in &self.sittings {
            count.note(sitting.before);
        }
        count
    }

    fn fat(&self, limit: f64, stands_out: bool) -> Fat {
        let mut kinds: BTreeMap<_, (Average, Average)> = BTreeMap::new();
        let (mut over, mut within) = (Count::default(), Count::default());
        for sitting in &self.sittings {
            let count = if sitting.fat > limit {
                &mut over
            } else {
                &mut within
            };
            count.note(sitting.before);
            let (before, others) = kinds.entry(sitting.kind).or_default();
            let average = if sitting.before { before } else { others };
            average.add(sitting.fat);
        }
        // As many of each kind among the others as before troubles: dinners
        // have more fat than snacks anyway.
        let (mut sum_before, mut sum_others, mut count) = (0.0, 0.0, 0.0);
        for (before, others) in kinds.values() {
            if before.count > 0.0 && others.count > 0.0 {
                sum_before += before.sum;
                sum_others += others.sum / others.count * before.count;
                count += before.count;
            }
        }
        let average = |sum: f64| (count > 0.0).then(|| tenths(sum / count));
        Fat {
            limit,
            over,
            within,
            average_before: average(sum_before),
            average_others: average(sum_others),
            stands_out,
        }
    }
}

#[derive(Default)]
struct Average {
    sum: f64,
    count: f64,
}

impl Average {
    fn add(&mut self, grams: f64) {
        self.sum += grams;
        self.count += 1.0;
    }
}

/// The troubles are those that came from `from` to `to`, as everywhere. Meals
/// before a later one are left out: they were not without one.
pub fn patterns(store: &Store, user: i64, from: Date, to: Date) -> Result<Patterns, AppError> {
    let limit = store.profile(user)?.1.diet.limits.meal;
    let came = store.troubles(user, from, to)?;
    let came: BTreeSet<_> = came.iter().map(|trouble| trouble.id).collect();
    let troubles = Troubles::after_meals(store, user, from, to)?;
    let mut meals = Meals::default();
    store.each_eaten(user, from, to, |meal| {
        let trouble = troubles.of(&meal);
        if trouble.is_none_or(|trouble| came.contains(&trouble)) {
            meals.add(meal, trouble);
        }
    })?;
    Ok(show(meals, from, to, came.len(), limit))
}

fn show(meals: Meals, from: Date, to: Date, troubles: usize, limit: f64) -> Patterns {
    let (findings, meals) = meals.findings(limit);
    let fat = findings.iter().any(|finding| finding.thing == Thing::Fat);
    let mut shown = Patterns {
        from,
        to,
        troubles,
        window_hours: WINDOW_HOURS,
        minimum: MIN_TROUBLES,
        all: meals.count(),
        fat: (troubles >= MIN_TROUBLES).then(|| meals.fat(limit, fat)),
        meals: Vec::new(),
        items: Vec::new(),
        flags: Vec::new(),
    };
    for finding in findings {
        let compared = finding.compared;
        let name = finding.group.name;
        match finding.thing {
            Thing::Fat => {}
            Thing::Meal(_) => shown.meals.push(Named { name, compared }),
            Thing::Item(_) => shown.items.push(Named { name, compared }),
            Thing::Flag(flag) => shown.flags.push(Flagged { flag, compared }),
        }
    }
    shown.meals.truncate(LISTED);
    shown.items.truncate(LISTED);
    shown
}

#[cfg(test)]
mod tests;
