//! Puts entries, targets and the diet together the way the pages show them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::diet::{Level, Limits, Verdict, verdict, verdict_on_fat};
use crate::error::AppError;
use crate::estimate::{Confidence, Label};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Values, tenths, total};
use crate::store::{AnalysisView, DayValues, Dish, Entry, FatSource, Query, Store};
use crate::target::Target;

/// Longest period of statistics, in days.
const MAX_DAYS: i64 = 366;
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

#[derive(Debug, Serialize)]
pub struct QueryView {
    id: i64,
    revision: i64,
    /// Seconds since 1970.
    created: i64,
    diet: Option<FatView>,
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
    verdict: Option<Verdict>,
    entry_id: Option<i64>,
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

impl FatView {
    fn new(limits: Limits, eaten: f64, missing: usize) -> Self {
        Self {
            limits,
            eaten: tenths(eaten),
            left: limits.left(eaten),
            missing,
        }
    }
}

pub fn day(store: &Store, user: i64, date: Date) -> Result<DayView, AppError> {
    let (_, profile) = store.profile(user)?;
    let limits = profile.limits();
    let mut eaten = Values::default();
    let entries: Vec<_> = store
        .entries(user, date, date, None, MAX_ENTRIES)?
        .into_iter()
        .map(|entry| {
            let view = view(entry, limits, eaten.fat_high);
            eaten = eaten + view.totals;
            view
        })
        .collect();
    let missing = entries.iter().filter(|e| e.items.is_empty()).count();
    Ok(DayView {
        date,
        target: profile.target(store.weight_on(user, date)?, date),
        totals: eaten.rounded(),
        missing,
        diet: limits.map(|limits| FatView::new(limits, eaten.fat_high, missing)),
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
    limits: Option<Limits>,
    eaten: f64,
    missing: usize,
}

impl Judge {
    fn new(store: &Store, user: i64, today: Date) -> Result<Self, AppError> {
        let (_, profile) = store.profile(user)?;
        let day = store.days(user, today, today)?.pop();
        Ok(Self {
            today,
            limits: profile.limits(),
            eaten: day.as_ref().map_or(0.0, |day| day.values.fat_high),
            missing: day.map_or(0, |day| day.missing as usize),
        })
    }

    fn query(&self, query: Query) -> QueryView {
        let mut dishes: Vec<_> = query
            .dishes
            .into_iter()
            .map(|dish| self.dish(dish))
            .collect();
        if self.limits.is_some() {
            let level = |dish: &DishView| dish.verdict.as_ref().map_or(Level::Ok, |v| v.level);
            dishes.sort_by(|a, b| {
                let fat = a.totals.fat_high.total_cmp(&b.totals.fat_high);
                level(a).cmp(&level(b)).then(fat)
            });
        }
        QueryView {
            id: query.id,
            revision: query.revision,
            created: query.created,
            diet: self
                .limits
                .map(|limits| FatView::new(limits, self.eaten, self.missing)),
            dishes,
            analysis: query.analysis,
        }
    }

    fn dish(&self, dish: Dish) -> DishView {
        let totals = total(&dish.items);
        // One that was eaten today is in the sum already.
        let counted = if dish.eaten_on == Some(self.today) {
            totals.fat_high
        } else {
            0.0
        };
        let eaten = (self.eaten - counted).max(0.0);
        let verdict = self
            .limits
            .map(|limits| verdict(&limits, &totals, dish.flags.as_ref(), eaten));
        DishView {
            position: dish.position,
            title: dish.title,
            items: dish.items,
            totals,
            flags: dish.flags,
            tip: dish.tip,
            typical: dish.typical,
            verdict,
            entry_id: dish.entry_id,
        }
    }
}

pub fn statistics(store: &Store, user: i64, from: Date, to: Date) -> Result<Statistics, AppError> {
    let length = from.until(to).map_err(AppError::internal)?.get_days();
    if !(0..MAX_DAYS).contains(&i64::from(length)) {
        return Err(AppError::invalid("Období musí mít 1 až 366 dní."));
    }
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
    let (_, profile) = store.profile(user)?;
    Ok(Statistics {
        average,
        missing: days.iter().map(|day| day.missing).sum(),
        fat_sources: store.fat_sources(user, from, to)?,
        days,
        target: profile.target(store.weight_on(user, to)?, to),
        fat_limit: profile.limits().map(|limits| limits.day),
    })
}
