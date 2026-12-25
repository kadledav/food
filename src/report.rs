//! Everything that a printed page for a doctor needs, for one period.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{complete, is_complete, is_finished, partly};
use crate::diet::Limits;
use crate::error::AppError;
use crate::meal::Clock;
use crate::nourishment::{self, Nourishment};
use crate::nutrition::{Flags, Values, tenths};
use crate::patterns::{Patterns, patterns};
use crate::store::{Eaten, Store, Trouble, Waist};
use crate::target::Target;
use crate::trend::{Point, points};
use crate::trouble::is_before;

const MAX_TROUBLES: usize = 200;
/// Before one trouble.
const MAX_MEALS: usize = 10;
const FATTIEST: usize = 10;
/// A meal is fatty with more than this part of its limit, or without the diet
/// with more than so many grams: about a quarter of the fat of a day.
const FATTY_SHARE: f64 = 0.5;
const FATTY: f64 = 15.0;

#[derive(Debug, Serialize)]
pub struct Report {
    from: Date,
    to: Date,
    diary: Diary,
    limits: Option<Limits>,
    target: Option<Target>,
    fat: Fat,
    nourishment: Nourishment,
    weight: Weight,
    waist: Vec<Waist>,
    troubles: Vec<TroubleView>,
    patterns: Patterns,
    fattiest: Vec<Fattiest>,
}

/// How much of the period is written down.
#[derive(Debug, Serialize)]
struct Diary {
    days: i32,
    written: usize,
    complete: usize,
    missing: u32,
    /// Are some values from packages? The others are estimates.
    from_packages: bool,
}

#[derive(Debug, Serialize)]
struct Fat {
    limit: Option<f64>,
    /// Complete days over the limit.
    over: Option<usize>,
    /// The others that are over it already by what is written.
    partly_over: Option<usize>,
    average: Option<f64>,
    days: Vec<Day>,
}

#[derive(Debug, Serialize)]
struct Day {
    date: Date,
    fat: f64,
    fat_high: f64,
    kcal: f64,
    /// Over; today is only listed.
    finished: bool,
    complete: bool,
    /// Complete, but with so little energy that something is likely missing.
    low: bool,
}

#[derive(Debug, Serialize)]
struct Weight {
    change: Option<f64>,
    points: Vec<Point>,
}

#[derive(Debug, Serialize)]
struct TroubleView {
    #[serde(flatten)]
    trouble: Trouble,
    meals: Vec<MealView>,
}

#[derive(Debug, Serialize)]
struct MealView {
    entry_id: i64,
    date: Date,
    time: Clock,
    title: String,
    fat: f64,
    fat_high: f64,
    flags: Option<Flags>,
    /// The fat of a product in it may be a mistake: `fat` is what is written
    /// down, `fat_high` what it could be.
    doubted: bool,
    /// Is there more in it, with unknown values?
    incomplete: bool,
}

#[derive(Debug, Serialize)]
struct Fattiest {
    #[serde(flatten)]
    meal: MealView,
    /// Was it marked?
    trouble: bool,
}

impl MealView {
    fn new(meal: &Eaten) -> Self {
        Self {
            entry_id: meal.id,
            date: meal.when.date(),
            time: meal.when.time(),
            title: meal.title.clone(),
            fat: meal.values.fat,
            fat_high: meal.values.fat_high,
            flags: meal.flags.clone(),
            doubted: meal.doubted,
            incomplete: meal.incomplete,
        }
    }
}

/// The averages and counts are the same with `today` in the period and without.
pub fn report(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Report, AppError> {
    let allowance = Allowance::new(store, user, to)?;
    // It keeps the most, so nothing else is kept meanwhile.
    let patterns = patterns(store, user, from, to)?;

    let days = store.days(user, from, to)?;
    let whole = complete(&days, today);
    let sum: Values = whole.iter().map(|day| day.values).sum();
    let fat = Fat {
        limit: allowance.fat_goal(),
        over: allowance.fat_goal().map(|limit| {
            let over = whole
                .iter()
                .filter(|day| allowance.fat_of(&day.values) > limit);
            over.count()
        }),
        partly_over: allowance.fat_goal().map(|limit| {
            let over = partly(&days, today).filter(|day| allowance.fat_of(&day.values) > limit);
            over.count()
        }),
        average: (!whole.is_empty()).then(|| tenths(allowance.fat_of(&sum) / whole.len() as f64)),
        days: days
            .iter()
            .map(|day| Day {
                date: day.date,
                fat: day.values.fat,
                fat_high: day.values.fat_high,
                kcal: day.values.kcal,
                finished: is_finished(day, today),
                complete: is_complete(day, today),
                low: is_complete(day, today) && day.values.kcal < allowance.low_energy(),
            })
            .collect(),
    };
    // A trouble may have come two days after the meal it was marked at.
    let mut meals = Vec::new();
    store.each_eaten(user, from.saturating_sub(2.days()), to, |meal| {
        // The names of the items, most of it, are not in the report.
        meals.push(Eaten {
            names: Vec::new(),
            ..meal
        })
    })?;
    let diary = Diary {
        days: (to - from).get_days() + 1,
        written: days.len(),
        complete: whole.len(),
        missing: days.iter().map(|day| day.missing).sum(),
        from_packages: meals
            .iter()
            .any(|meal| meal.from_package && meal.when.date() >= from),
    };
    let mut troubles = store.troubles(user, from, to)?;
    troubles.truncate(MAX_TROUBLES);
    let troubles = troubles.into_iter().map(|trouble| {
        let before = meals.iter().rev().filter(|meal| is_before(meal, &trouble));
        let mut before: Vec<_> = before.take(MAX_MEALS).map(MealView::new).collect();
        before.reverse();
        TroubleView {
            trouble,
            meals: before,
        }
    });
    let troubles = troubles.collect();
    let fatty = allowance
        .limits
        .map_or(FATTY, |limits| limits.meal * FATTY_SHARE);
    meals.retain(|meal| meal.when.date() >= from && allowance.fat_of(&meal.values) > fatty);
    // Stable: of the same fat the earlier one is first.
    meals.sort_by(|a, b| {
        allowance
            .fat_of(&b.values)
            .total_cmp(&allowance.fat_of(&a.values))
    });
    let fattiest = meals.iter().take(FATTIEST).map(|meal| Fattiest {
        meal: MealView::new(meal),
        trouble: meal.trouble.is_some(),
    });

    let points = points(store, user, from, to)?;
    let ends = points
        .first()
        .zip(points.last())
        .filter(|_| points.len() > 1);
    Ok(Report {
        from,
        to,
        diary,
        limits: allowance.limits,
        target: allowance.target,
        fat,
        nourishment: nourishment::numbers(store, user, from, to, today)?,
        weight: Weight {
            change: ends.map(|(first, last)| tenths(last.trend - first.trend)),
            points,
        },
        waist: store.waists(user, from, to)?,
        troubles,
        patterns,
        fattiest: fattiest.collect(),
    })
}
