//! Puts entries, targets and the diet together the way the pages show them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::{Allowance, EnergyView, FatView, Left};
use crate::days::is_finished;
use crate::diet::{self, Before, Limits, MealSoFar, Verdict, verdict};
use crate::error::AppError;
use crate::estimate::{Confidence, Label};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, MAX_GRAMS, Values, tenths, total};
use crate::sitting::{MAX_ENTRIES, Sittings, Today};
use crate::store::{
    AnalysisView, DayValues, Dish, Entry, FatSource, Query, Source, Store, Trouble, When,
};
use crate::target::Target;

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

/// Food as short as a sentence about it needs it.
#[derive(Debug, Clone, Copy)]
pub struct Brief<'a> {
    pub title: &'a str,
    pub values: &'a Values,
    pub verdict: Option<&'a Verdict>,
    /// Of the day with it.
    pub after: Option<Left>,
}

impl EntryView {
    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn meal(&self) -> Meal {
        self.meal
    }

    pub fn analysis(&self) -> Option<&AnalysisView> {
        self.analysis.as_ref()
    }

    /// `None` when nobody knows its values.
    pub fn brief(&self) -> Option<Brief<'_>> {
        (!self.items.is_empty()).then_some(Brief {
            title: &self.title,
            values: &self.totals,
            verdict: self.verdict.as_ref(),
            after: self.after,
        })
    }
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

impl DayView {
    pub fn left(&self) -> Left {
        Left {
            fat: self.diet.as_ref().map(FatView::left),
            kcal: self.energy.as_ref().map(EnergyView::left),
        }
    }

    pub fn eaten(&self) -> &Values {
        &self.totals
    }

    /// Of the diet.
    pub fn meal_limit(&self) -> Option<f64> {
        self.diet.as_ref().map(|diet| diet.limits().meal)
    }

    pub fn missing(&self) -> usize {
        self.missing
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn has(&self, meal: Meal) -> bool {
        self.entries.iter().any(|entry| entry.meal == meal)
    }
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

impl QueryView {
    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn analysis(&self) -> &AnalysisView {
        &self.analysis
    }

    /// The first dish, which is the most suitable one with the diet, and how
    /// many others there are.
    pub fn first(&self) -> Option<(Brief<'_>, usize)> {
        let (dish, others) = self.dishes.split_first()?;
        let brief = Brief {
            title: &dish.title,
            values: &dish.totals,
            verdict: dish.verdict.as_ref(),
            after: dish.after,
        };
        Some((brief, others.len()))
    }
}

/// Fat of today and of the meal that is usual now.
#[derive(Debug, Serialize)]
pub struct PresentFat {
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
struct DaySum {
    #[serde(flatten)]
    day: DayValues,
    finished: bool,
}

#[derive(Debug, Serialize)]
pub struct Statistics {
    /// Only days with an entry; the averages are over the finished ones with
    /// values.
    days: Vec<DaySum>,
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

/// The verdict of a kind is that of the worst meal of it, by its fat.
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
            .filter_map(|sitting| Some((sitting.verdict(&limits?)?, sitting.fat_high)))
            .max_by(|(a, more), (b, less)| a.level.cmp(&b.level).then(more.total_cmp(less)));
        MealView {
            meal,
            fat_high: tenths(sittings.iter().map(|sitting| sitting.fat_high).sum()),
            missing: sittings.iter().map(|sitting| sitting.missing).sum(),
            verdict: judged.map(|(verdict, _)| verdict),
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

/// What food is judged by before it is eaten: what the day has had so far.
pub struct Judge<'a> {
    store: &'a Store,
    user: i64,
    allowance: Allowance,
    today: Today,
    eaten: Values,
    before: Before,
}

impl<'a> Judge<'a> {
    pub fn new(store: &'a Store, user: i64, now: When) -> Result<Self, AppError> {
        let today = Today::new(store, user, now)?;
        Ok(Self {
            store,
            user,
            allowance: Allowance::new(store, user, now.date())?,
            eaten: today.eaten(),
            before: today.before(&[]),
            today,
        })
    }

    /// `None` with the diet off.
    pub fn diet(&self) -> Option<PresentFat> {
        let day = self.allowance.fat(&self.eaten, self.today.missing())?;
        Some(PresentFat {
            day,
            meal_so_far: self.before.meal,
        })
    }

    /// `None` without a target.
    pub fn energy(&self) -> Option<EnergyView> {
        self.allowance.energy(&self.eaten, self.today.missing())
    }

    /// The verdict on some food, and what will be left of the day.
    pub fn food(&self, values: &Values, flags: Option<&Flags>) -> (Option<Verdict>, Left) {
        let judge = |limits| verdict(&limits, values, flags, &self.before);
        let after = self.allowance.left(&(self.eaten + *values));
        (self.allowance.limits.map(judge), after)
    }

    /// The largest amount of a food with so much fat in 100 that still fits,
    /// `None` without a limit.
    pub fn largest(&self, fat_in_100: f64) -> Option<f64> {
        let limits = self.allowance.limits?;
        diet::largest(&limits, fat_in_100, &self.before, MAX_GRAMS)
    }

    fn query(&self, query: Query) -> Result<QueryView, AppError> {
        let mut dishes = query.dishes;
        if let Some(limits) = self.allowance.limits {
            // By whole dishes and as if none of them was eaten, so that eating
            // one moves nothing.
            let entries = dishes.iter().filter_map(|dish| dish.entry.as_ref());
            let besides = self
                .today
                .before(&entries.map(|entry| entry.id).collect::<Vec<_>>());
            dishes.sort_by_cached_key(|dish| {
                let totals = total(&dish.items);
                let whole = verdict(&limits, &totals, dish.flags.as_ref(), &besides);
                // Tenths of a gram.
                (whole.level, (totals.fat_high * 10.0).round() as i64)
            });
        }
        let dishes = dishes.into_iter().map(|dish| self.dish(dish));
        Ok(QueryView {
            id: query.id,
            revision: query.revision,
            created: query.created,
            diet: self.diet(),
            energy: self.energy(),
            dishes: dishes.collect::<Result<_, _>>()?,
            analysis: query.analysis,
        })
    }

    fn dish(&self, dish: Dish) -> Result<DishView, AppError> {
        let totals = total(&dish.items);
        let entry = dish
            .entry
            .as_ref()
            .map(|eaten| entry(self.store, self.user, eaten.id));
        let entry = entry.transpose()?;
        let (verdict, after) = match &entry {
            Some(entry) => (entry.verdict.clone(), entry.after),
            None => {
                let (verdict, after) = self.food(&totals, dish.flags.as_ref());
                (verdict, Some(after))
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

pub fn statistics(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Statistics, AppError> {
    let days = store.days(user, from, to)?;
    let counted = days
        .iter()
        .filter(|day| day.known && is_finished(day, today));
    let counted: Vec<_> = counted.map(|day| day.values).collect();
    let count = counted.len() as f64;
    let sum: Values = counted.into_iter().sum();
    let average = (count > 0.0).then(|| Values {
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
        days: days
            .into_iter()
            .map(|day| DaySum {
                finished: is_finished(&day, today),
                day,
            })
            .collect(),
        target: allowance.target,
        fat_limit: allowance.limits.map(|limits| limits.day),
    })
}
