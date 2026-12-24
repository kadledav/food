//! Puts entries, targets and the diet together the way the pages show them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::diet::{Limits, Verdict, verdict, verdict_on_fat};
use crate::error::AppError;
use crate::estimate::{Confidence, Label};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Values, tenths, total};
use crate::store::{AnalysisView, DayValues, Dish, Entry, FatSource, Query, Store};
use crate::target::Target;

/// More entries than anybody eats in a day.
const MAX_ENTRIES: u32 = 500;

#[derive(Debug, Serialize)]
pub struct EntryView {
    id: i64,
    revision: i64,
    date: Date,
    time: Clock,
    meal: Meal,
    title: String,
    items: Vec<Item>,
    totals: Values,
    portion: f64,
    flags: Option<Flags>,
    confidence: Option<Confidence>,
    label: Option<Label>,
    /// Only with the diet, and when there is something to judge.
    verdict: Option<Verdict>,
    /// Only with something to count.
    after: Option<Left>,
    analysis: Option<AnalysisView>,
}

#[derive(Debug, Serialize)]
pub struct DayView {
    date: Date,
    target: Option<Target>,
    totals: Values,
    /// Entries that are not in the totals because nobody knows their values.
    missing: usize,
    diet: Option<FatView>,
    energy: Option<EnergyView>,
    /// Kinds that have an entry, in the order of the day.
    meals: Vec<MealView>,
    entries: Vec<EntryView>,
}

/// All entries of one kind of meal together.
#[derive(Debug, Serialize)]
pub struct MealView {
    meal: Meal,
    fat_high: f64,
    /// Entries without values.
    missing: usize,
    /// Only of the fat, against the limit of a meal.
    verdict: Option<Verdict>,
}

/// Fat of a day against its limits, by the upper estimates.
#[derive(Debug, Serialize)]
pub struct FatView {
    limits: Limits,
    eaten: f64,
    /// Never below zero.
    left: f64,
    /// Entries of the day whose fat nobody knows.
    missing: usize,
}

/// Energy of a day against its target.
#[derive(Debug, Serialize)]
pub struct EnergyView {
    target: f64,
    eaten: f64,
    /// Never below zero.
    left: f64,
    /// Entries of the day whose energy nobody knows.
    missing: usize,
}

/// What is left of a day after something was eaten, never below zero.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Left {
    /// Only with the diet.
    fat: Option<f64>,
    /// Only with a target.
    kcal: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct QueryView {
    id: i64,
    revision: i64,
    /// Seconds since 1970.
    created: i64,
    diet: Option<FatView>,
    energy: Option<EnergyView>,
    /// From the most suitable one with the diet, else as they came.
    dishes: Vec<DishView>,
    analysis: AnalysisView,
}

#[derive(Debug, Serialize)]
pub struct DishView {
    /// Names the dish within its query.
    position: i64,
    title: String,
    items: Vec<Item>,
    totals: Values,
    flags: Option<Flags>,
    tip: Option<String>,
    typical: bool,
    /// This and `after` are about what was written, once it was.
    verdict: Option<Verdict>,
    after: Left,
    entry_id: Option<i64>,
    written: Option<Written>,
}

/// How a dish got to the diary.
#[derive(Debug, Serialize)]
struct Written {
    portion: f64,
    totals: Values,
}

#[derive(Debug, Serialize)]
pub struct Statistics {
    /// Only days with an entry; the averages are over those with values.
    days: Vec<DayValues>,
    average: Option<Values>,
    /// Entries of the period without values.
    missing: u32,
    fat_sources: Vec<FatSource>,
    target: Option<Target>,
    fat_limit: Option<f64>,
}

/// What a user may eat in a day.
struct Allowance {
    /// Of the diet.
    limits: Option<Limits>,
    target: Option<Target>,
}

impl Allowance {
    fn new(store: &Store, user: i64, day: Date) -> Result<Self, AppError> {
        let (_, profile) = store.profile(user)?;
        Ok(Self {
            limits: profile.limits(),
            target: profile.target(store.weight_on(user, day)?, day),
        })
    }

    fn left(&self, eaten: &Values) -> Left {
        let kcal = |target: Target| (target.kcal - eaten.kcal).max(0.0).round();
        Left {
            fat: self.limits.map(|limits| limits.left(eaten.fat_high)),
            kcal: self.target.map(kcal),
        }
    }

    fn fat(&self, eaten: &Values, missing: usize) -> Option<FatView> {
        self.limits.map(|limits| FatView {
            limits,
            eaten: tenths(eaten.fat_high),
            left: limits.left(eaten.fat_high),
            missing,
        })
    }

    fn energy(&self, eaten: &Values, missing: usize) -> Option<EnergyView> {
        let left = self.left(eaten).kcal?;
        Some(EnergyView {
            target: self.target?.kcal,
            eaten: eaten.kcal.round(),
            left,
            missing,
        })
    }
}

pub fn day(store: &Store, user: i64, date: Date) -> Result<DayView, AppError> {
    let allowance = Allowance::new(store, user, date)?;
    let limits = allowance.limits;
    let mut eaten = Values::default();
    let mut entries: Vec<_> = store
        .entries(user, date, date, None, MAX_ENTRIES)?
        .into_iter()
        .map(|entry| {
            let view = view(entry, limits, eaten.fat_high);
            eaten = eaten + view.totals;
            view
        })
        .collect();
    for entry in entries.iter_mut().filter(|e| !e.items.is_empty()) {
        entry.after = Some(allowance.left(&eaten));
    }
    let missing = entries.iter().filter(|e| e.items.is_empty()).count();
    Ok(DayView {
        date,
        target: allowance.target,
        totals: eaten.rounded(),
        missing,
        diet: allowance.fat(&eaten, missing),
        energy: allowance.energy(&eaten, missing),
        meals: meals(&entries, limits),
        entries,
    })
}

fn meals(entries: &[EntryView], limits: Option<Limits>) -> Vec<MealView> {
    let mut kinds: BTreeMap<Meal, Vec<&EntryView>> = BTreeMap::new();
    for entry in entries {
        kinds.entry(entry.meal).or_default().push(entry);
    }
    let sum_up = |(meal, entries): (Meal, Vec<&EntryView>)| {
        let sum = entries.iter().map(|e| e.totals).sum::<Values>().rounded();
        let missing = entries.iter().filter(|e| e.items.is_empty()).count();
        MealView {
            meal,
            fat_high: sum.fat_high,
            missing,
            verdict: limits
                .filter(|_| missing < entries.len())
                .map(|limits| verdict_on_fat(&limits, &sum)),
        }
    };
    kinds.into_iter().map(sum_up).collect()
}

/// An entry as its day shows it: the verdict counts what was eaten before.
pub fn entry(store: &Store, user: i64, id: i64) -> Result<EntryView, AppError> {
    let date = store.entry(user, id)?.when.date();
    day(store, user, date)?
        .entries
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or(AppError::NotFound)
}

/// Without `after`, which only the whole day tells.
fn view(entry: Entry, limits: Option<Limits>, eaten: f64) -> EntryView {
    let totals = total(&entry.items);
    let verdict = limits
        .filter(|_| !entry.items.is_empty())
        .map(|limits| verdict(&limits, &totals, entry.flags.as_ref(), eaten));
    EntryView {
        id: entry.id,
        revision: entry.revision,
        date: entry.when.date(),
        time: entry.when.time(),
        meal: entry.when.meal(),
        title: entry.title,
        items: entry.items,
        totals,
        portion: entry.portion,
        flags: entry.flags,
        confidence: entry.confidence,
        label: entry.label,
        verdict,
        after: None,
        analysis: entry.analysis,
    }
}

/// The dishes are judged as if eaten today, with today's limits.
pub fn query(store: &Store, user: i64, id: i64, today: Date) -> Result<QueryView, AppError> {
    let query = store.query(user, id)?;
    let judge = Judge::new(store, user, today)?;
    Ok(judge.query(query))
}

pub fn queries(
    store: &Store,
    user: i64,
    before: Option<i64>,
    limit: u32,
    today: Date,
) -> Result<Vec<QueryView>, AppError> {
    let judge = Judge::new(store, user, today)?;
    let queries = store.queries(user, before, limit)?;
    Ok(queries
        .into_iter()
        .map(|query| judge.query(query))
        .collect())
}

/// What the dishes of queries are judged by.
struct Judge {
    today: Date,
    allowance: Allowance,
    eaten: Values,
    missing: usize,
}

impl Judge {
    fn new(store: &Store, user: i64, today: Date) -> Result<Self, AppError> {
        let day = store.days(user, today, today)?.pop();
        Ok(Self {
            today,
            allowance: Allowance::new(store, user, today)?,
            eaten: day.as_ref().map(|day| day.values).unwrap_or_default(),
            missing: day.map_or(0, |day| day.missing as usize),
        })
    }

    fn query(&self, query: Query) -> QueryView {
        let mut dishes = query.dishes;
        if let Some(limits) = self.allowance.limits {
            // By the whole dishes, so that eating a part of one moves nothing.
            dishes.sort_by_cached_key(|dish| {
                let totals = total(&dish.items);
                let eaten = self.eaten_besides(dish).fat_high;
                let whole = verdict(&limits, &totals, dish.flags.as_ref(), eaten);
                // Tenths of a gram.
                (whole.level, (totals.fat_high * 10.0).round() as i64)
            });
        }
        let dishes = dishes.into_iter().map(|dish| self.dish(dish)).collect();
        QueryView {
            id: query.id,
            revision: query.revision,
            created: query.created,
            diet: self.allowance.fat(&self.eaten, self.missing),
            energy: self.allowance.energy(&self.eaten, self.missing),
            dishes,
            analysis: query.analysis,
        }
    }

    /// What was eaten today; a dish that is in the diary today is in the sum
    /// already.
    fn eaten_besides(&self, dish: &Dish) -> Values {
        match &dish.entry {
            Some(entry) if entry.when.date() == self.today => {
                self.eaten.without(&total(&entry.items))
            }
            _ => self.eaten,
        }
    }

    fn dish(&self, dish: Dish) -> DishView {
        let totals = total(&dish.items);
        let written = dish.entry.as_ref().map(|entry| Written {
            portion: entry.portion,
            totals: total(&entry.items),
        });
        let (amount, flags) = match (&written, &dish.entry) {
            (Some(written), Some(entry)) => (written.totals, entry.flags.as_ref()),
            _ => (totals, dish.flags.as_ref()),
        };
        let eaten = self.eaten_besides(&dish);
        let limits = self.allowance.limits;
        let verdict = limits.map(|limits| verdict(&limits, &amount, flags, eaten.fat_high));
        DishView {
            position: dish.position,
            title: dish.title,
            items: dish.items,
            totals,
            flags: dish.flags,
            tip: dish.tip,
            typical: dish.typical,
            verdict,
            after: self.allowance.left(&(eaten + amount)),
            entry_id: dish.entry.map(|entry| entry.id),
            written,
        }
    }
}

pub fn statistics(store: &Store, user: i64, from: Date, to: Date) -> Result<Statistics, AppError> {
    let days = store.days(user, from, to)?;
    let sum: Values = days.iter().map(|day| day.values).sum();
    let known = days.iter().filter(|day| day.known).count();
    let count = known as f64;
    let average = (known > 0).then(|| Values {
        kcal: (sum.kcal / count).round(),
        protein: tenths(sum.protein / count),
        carbs: tenths(sum.carbs / count),
        fat: tenths(sum.fat / count),
        fat_high: tenths(sum.fat_high / count),
        fiber: tenths(sum.fiber / count),
    });
    let allowance = Allowance::new(store, user, to)?;
    Ok(Statistics {
        average,
        missing: days.iter().map(|day| day.missing).sum(),
        fat_sources: store.fat_sources(user, from, to)?,
        days,
        target: allowance.target,
        fat_limit: allowance.limits.map(|limits| limits.day),
    })
}
