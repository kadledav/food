//! What repeats before troubles: counts to look at, not causes.

use std::cmp::Reverse;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::iter::Sum;
use std::ops::Add;

use jiff::civil::Date;
use serde::Serialize;

use crate::chance::{Chance, Draws, level_of_each};
use crate::error::AppError;
use crate::meal::Meal;
use crate::nutrition::{Flag, tenths};
use crate::room::Room;
use crate::sitting::Sittings;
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
const NEAR_DAYS: i32 = 2;
/// But nobody eats leftovers longer than this: what goes on is a new case.
/// Without an end a food of every other day would be one case for ever. See the
/// simulation in the tests.
const CASE_DAYS: i32 = 6;
const LISTED: usize = 10;
/// What a thing takes in memory besides its name and its key, and what every
/// meal it was eaten at takes, both in bytes with what the maps leave free.
const THING_BYTES: usize = 500;
const PLACE_BYTES: usize = 70;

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
    always: Always,
}

/// What was before enough troubles, but is eaten at (nearly) all meals of its
/// kind, so that there is nothing to compare it with.
#[derive(Debug, Default, Serialize)]
struct Always {
    /// Is it the fat over the limit of a meal?
    fat: bool,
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

/// All that was eaten at one meal, however many entries it has.
struct Sitting {
    date: Date,
    kind: Meal,
    /// The trouble that came.
    trouble: Option<i64>,
    fat: f64,
    /// Are the flags of all of it known?
    flags_known: bool,
    /// Is it known whether the fat is over the limit? Not when something in it
    /// has unknown values, unless the rest is enough.
    fat_known: bool,
    /// The same number means the same food.
    food: usize,
}

impl Sitting {
    fn is_before(&self) -> bool {
        self.trouble.is_some()
    }
}

/// The sittings among which a thing is looked for: others would count as
/// those without it, though nobody knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Among {
    All,
    FlagsKnown,
    FatKnown,
}

/// Those sittings by kind.
struct Totals {
    among: Among,
    meals: BTreeMap<Meal, Count>,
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
    /// Of the key, in bytes.
    fn length(&self) -> usize {
        match self {
            Self::Meal(key) | Self::Item(key) => key.len(),
            Self::Fat | Self::Flag(_) => 0,
        }
    }

    fn is_food(&self) -> bool {
        matches!(self, Self::Meal(_) | Self::Item(_))
    }

    fn among(&self) -> Among {
        match self {
            Self::Meal(_) | Self::Item(_) => Among::All,
            Self::Flag(_) => Among::FlagsKnown,
            Self::Fat => Among::FatKnown,
        }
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

    /// How many bytes it takes more with such a name and at this sitting too.
    fn growth(&self, sitting: usize, name: &str) -> usize {
        let is_there = self.at.contains_key(&sitting);
        let place = if is_there { 0 } else { PLACE_BYTES };
        place + name.len().saturating_sub(self.name.len())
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
    /// In the order they were eaten.
    sittings: Vec<Sitting>,
    numbers: Sittings,
    groups: BTreeMap<Thing, Group>,
    /// For the groups.
    room: Room,
}

impl Meals {
    /// Without room it keeps nothing more, and then `room` says so.
    fn add(&mut self, meal: Eaten, trouble: Option<i64>) {
        let at = self.numbers.number(&meal.when);
        if at == self.sittings.len() {
            self.sittings.push(Sitting {
                date: meal.when.date(),
                kind: meal.when.meal(),
                trouble: None,
                fat: 0.0,
                flags_known: true,
                fat_known: true,
                food: 0,
            });
        }
        let sitting = &mut self.sittings[at];
        sitting.trouble = sitting.trouble.or(trouble);
        sitting.fat += meal.values.fat_high;
        sitting.flags_known &= meal.flags.is_some();
        sitting.fat_known &= !meal.incomplete;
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
            let entry = self.groups.entry(thing);
            let new = match &entry {
                Entry::Vacant(free) => THING_BYTES + free.key().length(),
                Entry::Occupied(_) => 0,
            };
            let group = entry.or_default();
            if !self.room.take(new + group.growth(at, &name)) {
                return;
            }
            group.add(at, trouble);
            group.name = name;
        }
    }

    /// Tells which sittings had the same food.
    fn compare_foods(&mut self) {
        let mut foods = vec![Vec::new(); self.sittings.len()];
        let eaten = self.groups.iter().filter(|(thing, _)| thing.is_food());
        for (number, (_, group)) in eaten.enumerate() {
            for at in group.at.keys() {
                foods[*at].push(number);
            }
        }
        let mut known = BTreeMap::new();
        for (sitting, food) in self.sittings.iter_mut().zip(foods) {
            let next = known.len();
            sitting.food = *known.entry(food).or_insert(next);
        }
    }

    fn is_among(&self, at: usize, among: Among) -> bool {
        match among {
            Among::All => true,
            Among::FlagsKnown => self.sittings[at].flags_known,
            Among::FatKnown => self.sittings[at].fat_known,
        }
    }

    /// What `thing` is compared with, but not where `except` was eaten.
    fn totals(&self, among: Among, except: Option<&Group>) -> Totals {
        let mut totals = Totals {
            among,
            meals: BTreeMap::new(),
        };
        for (at, sitting) in self.sittings.iter().enumerate() {
            let is_left_out = except.is_some_and(|other| other.at.contains_key(&at));
            if is_left_out || !self.is_among(at, among) {
                continue;
            }
            let all = totals.meals.entry(sitting.kind).or_default();
            all.note(sitting.is_before());
        }
        totals
    }

    /// Of each kind of meal those with it, before a trouble only when it was
    /// itself, and those without. The totals are without `except` too.
    fn by_kind(
        &self,
        group: &Group,
        totals: &Totals,
        except: Option<&Group>,
    ) -> BTreeMap<Meal, Compared> {
        let mut kinds: BTreeMap<_, Compared> = BTreeMap::new();
        for (at, trouble) in &group.at {
            let is_left_out = except.is_some_and(|other| other.at.contains_key(at));
            if is_left_out || !self.is_among(*at, totals.among) {
                continue;
            }
            let sitting = &self.sittings[*at];
            let kind = kinds.entry(sitting.kind).or_insert_with(|| Compared {
                count: Count::default(),
                others: totals.meals[&sitting.kind],
            });
            kind.count.note(trouble.is_some());
            kind.others.take(sitting.is_before());
        }
        kinds
    }

    fn compared(&self, group: &Group, totals: &Totals, except: Option<&Group>) -> Compared {
        self.by_kind(group, totals, except).into_values().sum()
    }

    /// The same for the test, where days near each other with the thing are one
    /// case, as are those without it and with the same food: what was cooked for
    /// three days was chosen once, and troubles come in rows of days too.
    /// The first day speaks for all of them. If any of them did, what is eaten
    /// often would look worse only for its longer rows.
    fn cases(&self, group: &Group, among: Among) -> Cases {
        /// The last sittings of one kind: when, the food, `None` for the
        /// thing, and when its case began.
        type Lately = VecDeque<(Date, Option<usize>, Date)>;
        let mut kinds: BTreeMap<Meal, (Lately, Compared)> = BTreeMap::new();
        for at in group.at.keys() {
            kinds.entry(self.sittings[*at].kind).or_default();
        }
        let mut troubles: BTreeSet<i64> = BTreeSet::new();
        for (at, sitting) in self.sittings.iter().enumerate() {
            let Some((lately, kind)) = kinds.get_mut(&sitting.kind) else {
                continue;
            };
            if !self.is_among(at, among) {
                continue;
            }
            let days_since = |day: Date| (sitting.date - day).get_days();
            while lately
                .front()
                .is_some_and(|(day, ..)| days_since(*day) > NEAR_DAYS)
            {
                lately.pop_front();
            }
            let with_it = group.at.get(&at);
            let food = with_it.is_none().then_some(sitting.food);
            let same = lately.iter().rev().find(|(_, other, _)| *other == food);
            let begun = same.map(|(.., begun)| *begun);
            let begun = begun.filter(|begun| days_since(*begun) < CASE_DAYS);
            lately.push_back((sitting.date, food, begun.unwrap_or(sitting.date)));
            if begun.is_some() {
                continue;
            }
            match with_it {
                Some(trouble) => {
                    kind.count.note(trouble.is_some());
                    troubles.extend(trouble);
                }
                None => kind.others.note(sitting.is_before()),
            }
        }
        Cases {
            draws: kinds.values().map(|(_, kind)| kind.draws()).collect(),
            troubles: troubles.len(),
        }
    }

    /// Is it before enough troubles, but always there?
    fn is_always(&self, group: &Group, totals: &Totals) -> Option<Compared> {
        let troubles: BTreeSet<_> = group.at.values().flatten().collect();
        let kinds = self.by_kind(group, totals, None).into_values();
        let all: Compared = kinds.filter(|kind| kind.count.before > 0).sum();
        let is_always =
            troubles.len() >= MIN_TROUBLES && (all.others.times as usize) < MIN_TROUBLES;
        is_always.then_some(all)
    }

    /// Whatever stands out more than chance would do it, from the most
    /// unlikely, but the fat first.
    fn findings(mut self, limit: f64) -> (Vec<Finding>, Vec<Finding>, Self) {
        let mut fat = Group::default();
        for (at, sitting) in self.sittings.iter_mut().enumerate() {
            if sitting.fat > limit {
                sitting.fat_known = true;
                fat.add(at, sitting.trouble);
            }
        }
        self.compare_foods();
        let chance = Chance::up_to(self.sittings.len() as u32);
        let totals = [Among::All, Among::FlagsKnown, Among::FatKnown];
        let [all, flagged, with_fat] = totals.map(|among| self.totals(among, None));
        let groups = std::mem::take(&mut self.groups);
        let groups = groups.into_iter().chain([(Thing::Fat, fat)]);
        let judged: Vec<_> = groups
            // Whatever happened after it, it would be too little.
            .filter(|(_, group)| group.at.len() >= MIN_TROUBLES)
            .map(|(thing, group)| {
                let totals = match thing.among() {
                    Among::All => &all,
                    Among::FlagsKnown => &flagged,
                    Among::FatKnown => &with_fat,
                };
                (self.cases(&group, totals.among), totals, thing, group)
            })
            .collect();
        let rest = judged.iter().filter(|(cases, _, thing, _)| {
            *thing != Thing::Fat && cases.count() as usize >= MIN_TROUBLES
        });
        let rest: Vec<_> = rest.map(|(cases, ..)| chance.least(&cases.draws)).collect();
        let of_rest = level_of_each(CHANCE_OF_REST, &rest);

        let (mut findings, mut always) = (Vec::new(), Vec::new());
        for (cases, totals, thing, group) in judged {
            let compared = self.compared(&group, totals, None);
            let chance = chance.at_least(cases.troubles as u32, &cases.draws);
            let enough = if thing == Thing::Fat {
                CHANCE_OF_FAT
            } else {
                of_rest
            };
            let stands_out = cases.troubles >= MIN_TROUBLES
                && chance <= enough
                && compared.count.is_more_often(compared.others);
            let (list, compared) = if stands_out {
                (&mut findings, Some(compared))
            } else {
                (&mut always, self.is_always(&group, totals))
            };
            if let Some(compared) = compared {
                list.push(Finding {
                    thing,
                    group,
                    compared,
                    chance,
                });
            }
        }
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
        always.sort_by_key(|one| Reverse(one.compared.count.before));
        (without_ingredients(kept), without_ingredients(always), self)
    }

    /// Does it stand out only for being eaten with `other`, like the bread
    /// with the cheese?
    fn is_only_with(&self, finding: &Finding, other: &Finding) -> bool {
        let except = Some(&other.group);
        let totals = self.totals(finding.thing.among(), except);
        let Compared { count, others } = self.compared(&finding.group, &totals, except);
        // Never without it: then nobody can tell them apart.
        count.times >= MIN_TROUBLES as u32 && !count.is_more_often(others)
    }

    fn count(&self) -> Count {
        let mut count = Count::default();
        for sitting in &self.sittings {
            count.note(sitting.is_before());
        }
        count
    }

    /// `None` when there is nothing to compare: no meal is over the limit, or
    /// all of them are.
    fn fat(&self, limit: f64, stands_out: bool) -> Option<Fat> {
        let mut kinds: BTreeMap<_, (Average, Average)> = BTreeMap::new();
        let (mut over, mut within) = (Count::default(), Count::default());
        for sitting in self.sittings.iter().filter(|sitting| sitting.fat_known) {
            let count = if sitting.fat > limit {
                &mut over
            } else {
                &mut within
            };
            count.note(sitting.is_before());
            let (before, others) = kinds.entry(sitting.kind).or_default();
            let average = if sitting.is_before() { before } else { others };
            average.add(sitting.fat);
        }
        if over.times == 0 || within.times == 0 {
            return None;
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
        Some(Fat {
            limit,
            over,
            within,
            average_before: average(sum_before),
            average_others: average(sum_others),
            stands_out,
        })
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
    meals.room.check()?;
    Ok(show(meals, from, to, came.len(), limit))
}

fn show(meals: Meals, from: Date, to: Date, troubles: usize, limit: f64) -> Patterns {
    let (findings, always, meals) = meals.findings(limit);
    let fat = findings.iter().any(|finding| finding.thing == Thing::Fat);
    let mut shown = Patterns {
        from,
        to,
        troubles,
        window_hours: WINDOW_HOURS,
        minimum: MIN_TROUBLES,
        all: meals.count(),
        fat: meals.fat(limit, fat).filter(|_| troubles >= MIN_TROUBLES),
        meals: Vec::new(),
        items: Vec::new(),
        flags: Vec::new(),
        always: Always {
            fat: always.iter().any(|one| one.thing == Thing::Fat),
            ..Always::default()
        },
    };
    let Always {
        meals,
        items,
        flags,
        ..
    } = &mut shown.always;
    sort_out(always, meals, items, flags);
    sort_out(
        findings,
        &mut shown.meals,
        &mut shown.items,
        &mut shown.flags,
    );
    shown
}

/// Of a dish and its ingredients that were eaten only in it the dish is enough:
/// they would say the same once more.
fn without_ingredients(findings: Vec<Finding>) -> Vec<Finding> {
    let is_dish = |one: &&Finding| matches!(one.thing, Thing::Meal(_));
    let dishes: Vec<_> = findings.iter().filter(is_dish).collect();
    let is_told = |one: &Finding| {
        let is_same = |dish: &&Finding| dish.group.at == one.group.at;
        matches!(one.thing, Thing::Item(_)) && dishes.iter().any(is_same)
    };
    let told: Vec<_> = findings.iter().map(is_told).collect();
    let findings = findings.into_iter().zip(told);
    let kept = findings.filter(|(_, is_told)| !is_told);
    kept.map(|(finding, _)| finding).collect()
}

fn sort_out(
    findings: Vec<Finding>,
    meals: &mut Vec<Named>,
    items: &mut Vec<Named>,
    flags: &mut Vec<Flagged>,
) {
    for finding in findings {
        let compared = finding.compared;
        let name = finding.group.name;
        match finding.thing {
            Thing::Fat => {}
            Thing::Meal(_) => meals.push(Named { name, compared }),
            Thing::Item(_) => items.push(Named { name, compared }),
            Thing::Flag(flag) => flags.push(Flagged { flag, compared }),
        }
    }
    meals.truncate(LISTED);
    items.truncate(LISTED);
}

#[cfg(test)]
mod simulation;
#[cfg(test)]
mod tests;
