//! Puts entries, targets and the diet together the way the pages show them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::{Allowance, EnergyView, FatView, Left};
use crate::diet::{Before, Limits, MealSoFar, Verdict, verdict};
use crate::error::AppError;
use crate::estimate::{Confidence, Label};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Values, tenths, total};
use crate::sitting::{Sittings, so_far};
use crate::store::{
    AnalysisView, DayValues, Dish, Entry, FatSource, Query, Source, Store, Trouble, When,
};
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
    trouble: Option<Trouble>,
    proposals: Vec<ProposalView>,
    before_correction: Option<OldMeal>,
}

/// What the last correction by a sentence can be taken back to.
#[derive(Debug, Serialize)]
struct OldMeal {
    title: String,
    totals: Values,
}

/// Better values for the item at `position`.
#[derive(Debug, Serialize)]
struct ProposalView {
    position: usize,
    source: Source,
    item: Item,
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
    /// Those without a meal.
    troubles: Vec<Trouble>,
}

/// All entries of one kind of meal of a day.
#[derive(Debug, Serialize)]
pub struct MealView {
    meal: Meal,
    fat_high: f64,
    /// Entries without values.
    missing: usize,
    /// Only of the fat, against the limit of a meal.
    verdict: Option<Verdict>,
}

#[derive(Debug, Serialize)]
pub struct QueryView {
    id: i64,
    revision: i64,
    /// Seconds since 1970.
    created: i64,
    diet: Option<PresentFat>,
    energy: Option<EnergyView>,
    /// From the most suitable one with the diet, else as they came.
    dishes: Vec<DishView>,
    analysis: AnalysisView,
}

/// Fat of today and of the meal that is usual now.
#[derive(Debug, Serialize)]
struct PresentFat {
    #[serde(flatten)]
    day: FatView,
    meal_so_far: MealSoFar,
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
    /// This and `after` are those of the entry, once there is one.
    verdict: Option<Verdict>,
    after: Option<Left>,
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

pub fn day(store: &Store, user: i64, date: Date) -> Result<DayView, AppError> {
    let allowance = Allowance::new(store, user, date)?;
    let limits = allowance.limits;
    let mut eaten = Values::default();
    let mut sittings = Sittings::default();
    let mut so_far = BTreeMap::new();
    let mut entries: Vec<_> = store
        .entries(user, date, date, None, MAX_ENTRIES)?
        .into_iter()
        .map(|entry| {
            let kind = entry.when.meal();
            let sitting = sittings.number(&entry.when);
            let meal = so_far
                .entry(sitting)
                .or_insert_with(|| MealSoFar::nothing(kind));
            let before = Before {
                day: eaten.fat_high,
                meal: *meal,
            };
            let view = view(entry, limits, &before);
            meal.add(known(&view.items, &view.totals));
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
        meals: meals(so_far.values(), limits),
        entries,
        troubles: store.troubles_without_meal(user, date, date, None, MAX_ENTRIES)?,
    })
}

/// The verdict of a kind is that of the worst meal of it.
fn meals<'a>(
    sittings: impl Iterator<Item = &'a MealSoFar>,
    limits: Option<Limits>,
) -> Vec<MealView> {
    let mut kinds: BTreeMap<Meal, Vec<&MealSoFar>> = BTreeMap::new();
    for sitting in sittings {
        kinds.entry(sitting.meal).or_default().push(sitting);
    }
    let sum_up = |(meal, sittings): (Meal, Vec<&MealSoFar>)| {
        let judged = sittings
            .iter()
            .filter_map(|sitting| sitting.verdict(&limits?))
            .max_by_key(|verdict| verdict.level);
        MealView {
            meal,
            fat_high: tenths(sittings.iter().map(|sitting| sitting.fat_high).sum()),
            missing: sittings.iter().map(|sitting| sitting.missing).sum(),
            verdict: judged,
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

/// Without items nobody knows what it was.
fn known<'a>(items: &[Item], totals: &'a Values) -> Option<&'a Values> {
    (!items.is_empty()).then_some(totals)
}

/// Without `after`, which only the whole day tells.
fn view(entry: Entry, limits: Option<Limits>, before: &Before) -> EntryView {
    let totals = total(&entry.items);
    let verdict = limits
        .filter(|_| !entry.items.is_empty())
        .map(|limits| verdict(&limits, &totals, entry.flags.as_ref(), before));
    let proposals = entry.proposals.iter().filter_map(|proposal| {
        Some(ProposalView {
            position: proposal.position,
            source: proposal.source,
            item: proposal.item(&entry.items)?,
        })
    });
    EntryView {
        proposals: proposals.collect(),
        before_correction: entry.before_correction.map(|before| OldMeal {
            totals: total(&before.items),
            title: before.title,
        }),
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
        trouble: entry.trouble,
    }
}

/// The dishes are judged as if eaten `now`, with today's limits; those that
/// are in the diary as their entries are.
pub fn query(store: &Store, user: i64, id: i64, now: When) -> Result<QueryView, AppError> {
    let query = store.query(user, id)?;
    Judge::new(store, user, now)?.query(query)
}

pub fn queries(
    store: &Store,
    user: i64,
    before: Option<i64>,
    limit: u32,
    now: When,
) -> Result<Vec<QueryView>, AppError> {
    let judge = Judge::new(store, user, now)?;
    let queries = store.queries(user, before, limit)?;
    queries
        .into_iter()
        .map(|query| judge.query(query))
        .collect()
}

/// What the dishes of queries are judged by.
struct Judge<'a> {
    store: &'a Store,
    user: i64,
    now: When,
    allowance: Allowance,
    /// Today's entries: their ids, times and values.
    today: Vec<(i64, When, Option<Values>)>,
    eaten: Values,
}

impl<'a> Judge<'a> {
    fn new(store: &'a Store, user: i64, now: When) -> Result<Self, AppError> {
        let day = now.date();
        let today: Vec<_> = store
            .entries(user, day, day, None, MAX_ENTRIES)?
            .into_iter()
            .map(|entry| {
                let values = known(&entry.items, &total(&entry.items)).copied();
                (entry.id, entry.when, values)
            })
            .collect();
        Ok(Self {
            store,
            user,
            now,
            allowance: Allowance::new(store, user, day)?,
            eaten: today.iter().filter_map(|(_, _, values)| *values).sum(),
            today,
        })
    }

    /// What was eaten today without some of the entries.
    fn before(&self, without: &[i64]) -> Before {
        let entries = self.today.iter().filter(|(id, ..)| !without.contains(id));
        let entries: Vec<_> = entries.map(|(_, when, values)| (*when, *values)).collect();
        let known = entries.iter().filter_map(|(_, values)| values.as_ref());
        Before {
            day: known.map(|values| values.fat_high).sum(),
            meal: so_far(&self.now, &entries),
        }
    }

    fn query(&self, query: Query) -> Result<QueryView, AppError> {
        let mut dishes = query.dishes;
        if let Some(limits) = self.allowance.limits {
            // By whole dishes and as if none of them was eaten, so that eating
            // one moves nothing.
            let entries = dishes.iter().filter_map(|dish| dish.entry.as_ref());
            let besides = self.before(&entries.map(|entry| entry.id).collect::<Vec<_>>());
            dishes.sort_by_cached_key(|dish| {
                let totals = total(&dish.items);
                let whole = verdict(&limits, &totals, dish.flags.as_ref(), &besides);
                // Tenths of a gram.
                (whole.level, (totals.fat_high * 10.0).round() as i64)
            });
        }
        let before = self.before(&[]);
        let missing = self.today.iter().filter(|(_, _, values)| values.is_none());
        let missing = missing.count();
        let dishes = dishes.into_iter().map(|dish| self.dish(dish, &before));
        Ok(QueryView {
            id: query.id,
            revision: query.revision,
            created: query.created,
            diet: self
                .allowance
                .fat(&self.eaten, missing)
                .map(|day| PresentFat {
                    day,
                    meal_so_far: before.meal,
                }),
            energy: self.allowance.energy(&self.eaten, missing),
            dishes: dishes.collect::<Result<_, _>>()?,
            analysis: query.analysis,
        })
    }

    fn dish(&self, dish: Dish, before: &Before) -> Result<DishView, AppError> {
        let totals = total(&dish.items);
        let entry = dish
            .entry
            .as_ref()
            .map(|eaten| entry(self.store, self.user, eaten.id));
        let entry = entry.transpose()?;
        let (verdict, after) = match &entry {
            Some(entry) => (entry.verdict.clone(), entry.after),
            None => {
                let flags = dish.flags.as_ref();
                let judge = |limits| verdict(&limits, &totals, flags, before);
                let after = self.allowance.left(&(self.eaten + totals));
                (self.allowance.limits.map(judge), Some(after))
            }
        };
        Ok(DishView {
            position: dish.position,
            title: dish.title,
            items: dish.items,
            totals,
            flags: dish.flags,
            tip: dish.tip,
            typical: dish.typical,
            verdict,
            after,
            entry_id: entry.as_ref().map(|entry| entry.id),
            written: entry.map(|entry| Written {
                portion: entry.portion,
                totals: entry.totals,
            }),
        })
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
