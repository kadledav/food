//! What repeats before troubles: counts to look at, not causes.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::Sum;
use std::ops::Add;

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
}

/// What may be behind troubles. Fat is before all others.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Thing {
    Fat,
    Meal(String),
    Item(String),
    Flag(Flag),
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

    fn troubles(&self) -> usize {
        let troubles: BTreeSet<_> = self.at.values().flatten().collect();
        troubles.len()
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

    /// Each kind of meal it was eaten at: the sittings with it, before a
    /// trouble only when it was itself, and those without. `except` leaves out
    /// the sittings of another thing.
    fn kinds(&self, thing: &Thing, group: &Group, except: Option<&Group>) -> Vec<Compared> {
        let mut kinds: BTreeMap<_, Compared> = BTreeMap::new();
        for (at, sitting) in self.sittings.iter().enumerate() {
            let known = sitting.flags_known || !matches!(thing, Thing::Flag(_));
            if !known || except.is_some_and(|other| other.at.contains_key(&at)) {
                continue;
            }
            let kind = kinds.entry(sitting.kind).or_default();
            match group.at.get(&at) {
                Some(trouble) => kind.count.note(trouble.is_some()),
                None => kind.others.note(sitting.before),
            }
        }
        let kinds = kinds.into_values();
        kinds.filter(|kind| kind.count.times > 0).collect()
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
        let chance = Chance::up_to(self.sittings.len() as u32);
        let groups = std::mem::take(&mut self.groups);
        let groups = groups.into_iter().chain([(Thing::Fat, fat)]);
        let tested: Vec<_> = groups
            .map(|(thing, group)| {
                let kinds = self.kinds(&thing, &group, None);
                let draws: Vec<_> = kinds.iter().map(Compared::draws).collect();
                let least = chance.least(&draws);
                (thing, group, kinds, draws, least)
            })
            .collect();
        let rest = tested.iter().filter(|(thing, ..)| *thing != Thing::Fat);
        let rest: Vec<_> = rest.map(|(.., least)| *least).collect();
        let of_rest = level_of_each(CHANCE_OF_REST, &rest);

        let mut findings: Vec<_> = tested
            .into_iter()
            .filter_map(|(thing, group, kinds, draws, _)| {
                let compared: Compared = kinds.into_iter().sum();
                // One trouble after two meals of a day is one case.
                let troubles = group.troubles();
                let chance = chance.at_least(troubles as u32, &draws);
                let is_fat = thing == Thing::Fat;
                let enough = if is_fat { CHANCE_OF_FAT } else { of_rest };
                let stands_out = troubles >= MIN_TROUBLES
                    && compared.count.is_more_often(compared.others)
                    && chance <= enough;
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
        let alone = self.kinds(&finding.thing, &finding.group, Some(&other.group));
        let Compared { count, others } = alone.into_iter().sum();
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
