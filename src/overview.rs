//! Puts entries, targets and the diet together the way the pages show them.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::added_fat::{self, AddedFatView};
use crate::allowance::{Allowance, EnergyView, FatView, Left};
use crate::days::is_finished;
use crate::diet::{self, Before, Level, Limits, MealSoFar, Now, Spent, Verdict, verdict};
use crate::error::AppError;
use crate::estimate::{Confidence, Label, Task};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Unit, Values, tenths, total};
use crate::product::{DoubtSaid, Needed, Nutrients, Product};
use crate::sitting::{Sittings, Today};
use crate::store::{
    AnalysisView, DayValues, Dish, Entry, FatSource, MAX_ENTRIES_A_DAY, ProposalView, Query,
    STRONGEST, Store, Trouble, When,
};
use crate::target::Target;
use crate::unknown::Unknown;

/// What came longer ago needs no words about calling for help.
const STRONG_DAYS: i32 = 7;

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
    /// In it besides the items, and in no sum.
    unknown: Unknown,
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
    added_fat: Option<AddedFatView>,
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
    /// Has the correction brought fat, and the added one is there too?
    fat_twice: bool,
}

#[derive(Debug, Serialize)]
pub struct DayView {
    date: Date,
    target: Option<Target>,
    totals: Values,
    /// Entries that are not in the totals because nobody knows their values, or
    /// only with a part of them.
    missing: usize,
    diet: Option<FatView>,
    /// Only today and with the diet.
    now: Option<Now>,
    energy: Option<EnergyView>,
    /// Kinds that have an entry, in the order of the day.
    meals: Vec<MealView>,
    entries: Vec<EntryView>,
    /// Those without a meal.
    troubles: Vec<Trouble>,
    /// The strongest ones of this day and the week before it, of both kinds.
    strong: Vec<Trouble>,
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
    /// Entries without values or without a part of them.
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
    /// `None` when something is left, and without the diet.
    nothing_left: Option<NothingLeft>,
    /// From the most suitable one with the diet, from the lightest one when
    /// nothing is left; without the diet as they came.
    dishes: Vec<DishView>,
    reads: Task,
    label: Option<LabelView>,
    analysis: AnalysisView,
}

/// What was read from the table on a package.
#[derive(Debug, Serialize)]
struct LabelView {
    name: Option<String>,
    unit: Unit,
    per_100: Nutrients,
    missing: Vec<Needed>,
    doubts: Vec<DoubtSaid>,
    /// `None` when they are not evident.
    flags: Option<Flags>,
    /// See the one of a product. Without a name it says nothing against one.
    is_open: bool,
}

impl From<Product> for LabelView {
    fn from(product: Product) -> Self {
        Self {
            is_open: product.name().is_some() && product.is_open(),
            name: product.name(),
            unit: product.unit,
            per_100: product.per_100,
            missing: product.missing(),
            doubts: product.doubts_said(),
            flags: product.settled_flags().cloned(),
        }
    }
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
    now: Now,
}

/// Before any dish of the query was eaten, so that eating one moves nothing.
#[derive(Debug, Serialize)]
struct NothingLeft {
    limit: Spent,
    /// The position of the dish with the least fat, `None` when even that one
    /// is over the limit of a meal.
    lightest: Option<i64>,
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
    /// Entries of the period without values or without a part of them.
    missing: u32,
    fat_sources: Vec<FatSource>,
    target: Option<Target>,
    fat_limit: Option<f64>,
}

/// A day as it is at the moment `now`.
pub fn day_at(store: &Store, user: i64, date: Date, now: When) -> Result<DayView, AppError> {
    let mut view = day(store, user, date)?;
    if date == now.date() {
        view.now = Judge::new(store, user, now)?.now();
    }
    Ok(view)
}

/// Without `now`, which only the present moment tells.
pub fn day(store: &Store, user: i64, date: Date) -> Result<DayView, AppError> {
    let allowance = Allowance::new(store, user, date)?;
    let limits = allowance.limits;
    let mut eaten = Values::default();
    let mut sittings = Sittings::default();
    let mut so_far = BTreeMap::new();
    let mut entries: Vec<_> = store
        .entries(user, date, date, None, MAX_ENTRIES_A_DAY)?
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
            if !view.unknown.is_empty() {
                meal.miss_a_part();
            }
            eaten = eaten + view.totals;
            view
        })
        .collect();
    for entry in entries.iter_mut().filter(|e| !e.items.is_empty()) {
        entry.after = Some(allowance.left(&eaten));
    }
    let is_missing = |entry: &&EntryView| entry.items.is_empty() || !entry.unknown.is_empty();
    let missing = entries.iter().filter(is_missing).count();
    let mut strong = store.troubles(user, date.saturating_sub(STRONG_DAYS.days()), date)?;
    strong.retain(|trouble| trouble.about.strength == Some(STRONGEST));
    Ok(DayView {
        date,
        target: allowance.target,
        totals: eaten.rounded(),
        missing,
        diet: allowance.fat(&eaten, missing),
        now: None,
        energy: allowance.energy(&eaten, missing),
        meals: meals(so_far.values(), limits),
        entries,
        troubles: store.troubles_without_meal(user, date, date, None, MAX_ENTRIES_A_DAY)?,
        strong,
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
    let verdict = match entry.unknown.is_empty() {
        true => verdict,
        false => verdict.map(Verdict::incomplete),
    };
    let fat = entry.items.iter().position(|item| item.added);
    let fat = fat.zip(entry.added_fat);
    let proposals = entry.proposals.iter();
    let proposals = proposals.filter_map(|proposal| proposal.view(&entry.items));
    EntryView {
        proposals: proposals.collect(),
        before_correction: entry.before_correction.map(|before| OldMeal {
            totals: total(&before.items),
            fat_twice: added_fat::is_twice(&before.items, &entry.items),
            title: before.title,
        }),
        added_fat: fat.map(|(position, fat)| fat.view(position)),
        id: entry.id,
        revision: entry.revision,
        date: entry.when.date(),
        time: entry.when.time(),
        meal: entry.when.meal(),
        title: entry.title,
        items: entry.items,
        totals,
        unknown: entry.unknown,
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
            now: self.now()?,
        })
    }

    /// What may still be eaten, `None` with the diet off.
    fn now(&self) -> Option<Now> {
        self.allowance.limits.map(|limits| self.before.now(&limits))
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

    /// The largest amount of a food, up to `most`, that still fits when `fat`
    /// says how much an amount has. `None` without a limit.
    pub fn largest(&self, fat: impl Fn(f64) -> f64, most: f64) -> Option<f64> {
        let limits = self.allowance.limits?;
        diet::largest(&limits, fat, &self.before, most)
    }

    fn query(&self, query: Query) -> Result<QueryView, AppError> {
        let mut dishes = query.dishes;
        let nothing_left = self
            .allowance
            .limits
            .and_then(|limits| self.sort(&limits, &mut dishes));
        let dishes = dishes.into_iter().map(|dish| self.dish(dish));
        Ok(QueryView {
            id: query.id,
            revision: query.revision,
            created: query.created,
            diet: self.diet(),
            energy: self.energy(),
            nothing_left,
            dishes: dishes.collect::<Result<_, _>>()?,
            reads: query.reads,
            label: query.label.map(LabelView::from),
            analysis: query.analysis,
        })
    }

    /// By whole dishes and as if none of them was eaten, so that eating one
    /// moves nothing.
    fn sort(&self, limits: &Limits, dishes: &mut [Dish]) -> Option<NothingLeft> {
        let entries = dishes.iter().filter_map(|dish| dish.entry.as_ref());
        let entries: Vec<_> = entries.map(|entry| entry.id).collect();
        let besides = self.today.before(&entries);
        let spent = besides.spent(limits);
        let judged = |dish: &Dish| {
            let totals = total(&dish.items);
            let whole = verdict(limits, &totals, dish.flags.as_ref(), &besides);
            // Tenths of a gram.
            (whole, (totals.fat_high * 10.0).round() as i64)
        };
        dishes.sort_by_cached_key(|dish| {
            let (whole, fat) = judged(dish);
            match spent {
                None => (false, whole.level, fat, whole.level),
                // Everything is too much then, so only the grams tell them
                // apart, and what nobody knows is never the least.
                Some(_) => (dish.items.is_empty(), Level::Ok, fat, whole.level),
            }
        });
        let is_light = |dish: &&Dish| !dish.items.is_empty() && !judged(dish).0.too_fat;
        spent.map(|limit| NothingLeft {
            limit,
            lightest: dishes.first().filter(is_light).map(|dish| dish.position),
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
        details: sum.details.times(1.0 / count).rounded(),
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
