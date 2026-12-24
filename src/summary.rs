//! The last finished week from Monday to Sunday, looked back at.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::complete;
use crate::diet::{Before, Level, Limits, MealSoFar, verdict};
use crate::error::AppError;
use crate::habits::{Habit, habits, key};
use crate::meal::Meal;
use crate::nutrition::{Values, tenths};
use crate::store::{DayValues, Eaten, FatSource, Store};
use crate::trend::{self, Now};

/// With fewer complete days a week says little.
const MIN_DAYS: usize = 3;
/// Values are estimates: a little over the target is still in it.
const ENERGY_TOLERANCE: f64 = 1.05;

/// What a swap has to be like, compared with the meal it is for.
const SWAP_FAT: f64 = 0.6;
const SWAP_SAVES: f64 = 5.0;
const SWAP_KCAL: std::ops::RangeInclusive<f64> = 0.5..=1.2;

#[derive(Debug, Serialize)]
pub struct Summary {
    from: Date,
    to: Date,
    written: usize,
    complete: usize,
    enough: bool,
    fat: Option<FatDays>,
    energy: Option<EnergyDays>,
    weight: Option<Now>,
    fat_sources: Vec<FatSource>,
    change: Option<Change>,
    swap: Option<Swap>,
}

#[derive(Debug, Serialize)]
struct FatDays {
    limit: f64,
    /// Within it.
    days: usize,
    average: f64,
}

#[derive(Debug, Serialize)]
struct EnergyDays {
    target: f64,
    days: usize,
    /// With far too little.
    low: usize,
    average: f64,
}

/// Of the averages, against the week before.
#[derive(Debug, Serialize)]
struct Change {
    fat: f64,
    energy: f64,
}

#[derive(Debug, Serialize)]
struct Swap {
    meal: Meal,
    from: Food,
    to: Food,
    saves: f64,
}

#[derive(Debug, Serialize)]
struct Food {
    entry_id: i64,
    title: String,
    fat: f64,
    kcal: f64,
}

/// Averages of the complete days.
struct Averages {
    fat: f64,
    kcal: f64,
}

impl Averages {
    fn new(days: &[&DayValues], allowance: &Allowance) -> Option<Self> {
        let count = days.len() as f64;
        let sum: Values = days.iter().map(|day| day.values).sum();
        (!days.is_empty()).then(|| Self {
            fat: tenths(allowance.fat_of(&sum) / count),
            kcal: (sum.kcal / count).round(),
        })
    }
}

/// The last week that was over on `date`.
pub fn summary(store: &Store, user: i64, date: Date, today: Date) -> Result<Summary, AppError> {
    let date = date.min(today);
    let since_monday = i32::from(date.weekday().to_monday_zero_offset());
    let to = date.saturating_sub((since_monday + 1).days());
    let from = to.saturating_sub(6.days());
    let allowance = Allowance::new(store, user, to)?;

    let days = store.days(user, from, to)?;
    let whole = complete(&days, today);
    let averages = Averages::new(&whole, &allowance);
    let enough = whole.len() >= MIN_DAYS;
    let end = from.saturating_sub(1.day());
    let earlier = store.days(user, end.saturating_sub(6.days()), end)?;
    let earlier = Some(complete(&earlier, today)).filter(|days| enough && days.len() >= MIN_DAYS);
    let earlier = earlier.and_then(|days| Averages::new(&days, &allowance));

    let count =
        |good: &dyn Fn(&Values) -> bool| whole.iter().filter(|day| good(&day.values)).count();
    let averages = averages.as_ref();
    let fat = averages
        .zip(allowance.fat_goal())
        .map(|(averages, limit)| FatDays {
            limit,
            days: count(&|values| allowance.fat_of(values) <= limit),
            average: averages.fat,
        });
    let energy = averages.zip(allowance.target).map(|(averages, target)| {
        let (target, little) = (target.kcal, allowance.low_energy());
        let low = |values: &Values| values.kcal < little;
        EnergyDays {
            target,
            days: count(&|values| values.kcal <= target * ENERGY_TOLERANCE && !low(values)),
            low: count(&low),
            average: averages.kcal,
        }
    });
    let change = averages.zip(earlier).map(|(now, before)| Change {
        fat: tenths(now.fat - before.fat),
        energy: now.kcal - before.kcal,
    });
    let swap = if enough {
        swap(store, user, (from, to), today, &allowance)?
    } else {
        None
    };
    Ok(Summary {
        from,
        to,
        written: days.len(),
        complete: whole.len(),
        enough,
        fat,
        energy,
        weight: trend::now(store, user, to)?
            .filter(|(date, _)| *date >= from)
            .map(|(_, now)| now),
        fat_sources: store.fat_sources(user, from, to)?,
        change,
        swap,
    })
}

/// The meals of the week that brought the most fat together of those that the
/// user eats something leaner of the same kind instead of.
fn swap(
    store: &Store,
    user: i64,
    (from, to): (Date, Date),
    today: Date,
    allowance: &Allowance,
) -> Result<Option<Swap>, AppError> {
    // The last one of each title, its fat, energy and count in the week.
    let mut meals: Vec<(String, Eaten, f64, f64, f64)> = Vec::new();
    store.each_eaten(user, from, to, |eaten| {
        let key = key(&eaten.title);
        let (fat, kcal) = (allowance.fat_of(&eaten.values), eaten.values.kcal);
        match meals.iter_mut().find(|(known, ..)| *known == key) {
            Some((_, last, all_fat, all_kcal, count)) => {
                *last = eaten;
                *all_fat += fat;
                *all_kcal += kcal;
                *count += 1.0;
            }
            None => meals.push((key, eaten, fat, kcal, 1.0)),
        }
    })?;
    // Of the same fat the one eaten first.
    meals.sort_by(|a, b| b.2.total_cmp(&a.2));
    let habits = habits(store, user, today)?;
    let swaps = meals
        .into_iter()
        .find_map(|(key, last, all_fat, all_kcal, count)| {
            let (fat, kcal) = (tenths(all_fat / count), (all_kcal / count).round());
            let meal = last.when.meal();
            let leaner = habits
                .values()
                .filter(|habit| {
                    let its = allowance.fat_of(&habit.values);
                    habit.key != key
                        && habit.suits(meal)
                        && habit.troubles == 0
                        && suits_diet(habit, meal, allowance.limits)
                        && its <= fat * SWAP_FAT
                        && fat - its >= SWAP_SAVES
                        && SWAP_KCAL.contains(&(habit.values.kcal / kcal))
                })
                .min_by(|a, b| {
                    let fat = |values| allowance.fat_of(values);
                    (b.count.cmp(&a.count))
                        .then(fat(&a.values).total_cmp(&fat(&b.values)))
                        .then_with(|| a.title.cmp(&b.title))
                });
            leaner.map(|habit| {
                let to = allowance.fat_of(&habit.values);
                Swap {
                    meal,
                    from: Food {
                        entry_id: last.id,
                        title: last.title,
                        fat,
                        kcal,
                    },
                    to: Food {
                        entry_id: habit.entry,
                        title: habit.title.clone(),
                        fat: to,
                        kcal: habit.values.kcal,
                    },
                    saves: tenths(fat - to),
                }
            })
        });
    Ok(swaps)
}

/// All of it, as the first thing at the meal of a day without fat.
fn suits_diet(habit: &Habit, meal: Meal, limits: Option<Limits>) -> bool {
    let before = Before {
        day: 0.0,
        meal: MealSoFar::nothing(meal),
    };
    limits.is_none_or(|limits| {
        let verdict = verdict(&limits, &habit.values, habit.flags.as_ref(), &before);
        verdict.level != Level::Avoid && verdict.portion.is_none()
    })
}
