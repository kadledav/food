//! What to eat now: from what the user eats anyway, without the model.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::{Allowance, Left};
use crate::diet::{Level, Verdict, verdict};
use crate::error::AppError;
use crate::habits::{Habit, habits, key};
use crate::meal::Meal;
use crate::nutrition::{Flags, Values};
use crate::sitting::Today;
use crate::store::{OwnMeal, Store, When};
use crate::text::food_key;

const SUGGESTIONS: usize = 5;
const EXAMPLES: usize = 3;
/// Eaten once is no habit yet.
const MIN_COUNT: u32 = 2;

#[derive(Debug, Serialize)]
pub struct Suggestions {
    meal: Meal,
    left: LeftNow,
    /// Entries of today without values or without a part of them.
    missing: usize,
    suggestions: Vec<Suggestion>,
    left_out: LeftOut,
}

#[derive(Debug, Serialize)]
struct LeftNow {
    #[serde(flatten)]
    day: Left,
    /// Of the limit of this meal, only with the diet.
    meal_fat: Option<f64>,
}

#[derive(Debug, Serialize)]
struct Suggestion {
    meal_id: Option<i64>,
    entry_id: Option<i64>,
    title: String,
    totals: Values,
    flags: Option<Flags>,
    verdict: Option<Verdict>,
    after: Left,
    why: Why,
}

#[derive(Debug, Serialize)]
struct Why {
    count: u32,
    at_this_meal: u32,
    last: Option<Date>,
    troubles: u32,
}

/// Why something usual at this meal is not offered.
#[derive(Debug, Default, Serialize)]
struct LeftOut {
    /// Over the fat that is left of the day.
    fat: u32,
    /// Only over what is left of the limit of the meal.
    meal_fat: u32,
    energy: u32,
    today: u32,
    troubles: u32,
    /// With something in it that nobody knows the values of: nobody can say
    /// that it fits.
    unknown: u32,
    /// The best known of those that are over something.
    examples: Vec<Example>,
}

#[derive(Debug, Serialize)]
struct Example {
    title: String,
    fat_high: f64,
    why: Over,
}

/// What something has too much of.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Over {
    Fat,
    MealFat,
    Energy,
}

impl LeftOut {
    fn count(&mut self, over: Over) {
        *match over {
            Over::Fat => &mut self.fat,
            Over::MealFat => &mut self.meal_fat,
            Over::Energy => &mut self.energy,
        } += 1;
    }
}

/// Something that could be eaten.
pub struct Candidate {
    /// The own meal that it is.
    pub own: Option<i64>,
    pub title: String,
    pub values: Values,
    /// Is there more in it, with unknown values?
    pub incomplete: bool,
    pub flags: Option<Flags>,
    main: String,
    /// Unknown for an own meal that was not eaten lately.
    pub habit: Option<Habit>,
}

impl Candidate {
    fn own(meal: &OwnMeal, habit: Option<Habit>) -> Self {
        let kcal = |a: f64, b: f64| b.total_cmp(&a);
        let main = meal
            .items
            .iter()
            .min_by(|a, b| kcal(a.values.kcal, b.values.kcal));
        Self {
            own: Some(meal.id),
            main: main.map_or_else(String::new, |item| food_key(&item.name)),
            title: meal.title.clone(),
            values: meal.per_portion,
            incomplete: !meal.unknown.is_empty(),
            flags: meal.flags.clone(),
            habit,
        }
    }

    fn eaten(habit: Habit) -> Self {
        Self {
            own: None,
            title: habit.title.clone(),
            values: habit.values,
            incomplete: habit.incomplete,
            flags: habit.flags.clone(),
            main: habit.main.clone(),
            habit: Some(habit),
        }
    }
}

pub fn suggestions(
    store: &Store,
    user: i64,
    now: When,
    meal: Meal,
) -> Result<Suggestions, AppError> {
    let today = now.date();
    let allowance = Allowance::new(store, user, today)?;
    let day = Today::new(store, user, When::new(today, now.time(), meal, today)?)?;
    let eaten = day.eaten();
    let left = allowance.left(&eaten);
    let before = day.before(&[]);

    let mut left_out = LeftOut::default();
    let mut fitting = Vec::new();
    let mut over = Vec::new();
    let suits = |candidate: &Candidate| {
        let habit = candidate.habit.as_ref();
        habit.is_none_or(|habit| habit.suits(meal))
    };
    for candidate in candidates(store, user, today)?.into_iter().filter(suits) {
        let flags = candidate.flags.as_ref();
        let judge = |limits| verdict(&limits, &candidate.values, flags, &before);
        let verdict = allowance.limits.map(judge);
        // All of it, or only a part?
        let fits = verdict
            .as_ref()
            .is_none_or(|verdict| verdict.portion.is_none());
        let habit = candidate.habit.as_ref();
        if habit.is_some_and(|habit| habit.last == today) {
            left_out.today += 1;
        } else if habit.is_some_and(Habit::disagrees) {
            left_out.troubles += 1;
        } else if candidate.incomplete {
            left_out.unknown += 1;
        } else if !fits {
            let is_over = left
                .fat
                .is_some_and(|left| candidate.values.fat_high > left);
            over.push((candidate, if is_over { Over::Fat } else { Over::MealFat }));
        } else if left.kcal.is_some_and(|left| candidate.values.kcal > left) {
            over.push((candidate, Over::Energy));
        } else {
            fitting.push((candidate, verdict));
        }
    }
    over.sort_by_cached_key(|(candidate, _)| {
        let count = candidate.habit.as_ref().map_or(0, |habit| habit.count);
        (Reverse(count), candidate.title.clone())
    });
    for (candidate, why) in over {
        left_out.count(why);
        if left_out.examples.len() < EXAMPLES {
            left_out.examples.push(Example {
                title: candidate.title,
                fat_high: candidate.values.fat_high,
                why,
            });
        }
    }
    let yesterday = today.saturating_sub(1.day());
    fitting.sort_by_cached_key(|(candidate, verdict)| {
        let habit = candidate.habit.as_ref();
        (
            habit.is_some_and(|habit| habit.troubles > 0),
            verdict.as_ref().map_or(Level::Ok, |verdict| verdict.level),
            habit.is_some_and(|habit| habit.last == yesterday),
            habit.is_none_or(|habit| habit.count_at(meal) == 0),
            Reverse(habit.map_or(0, |habit| habit.count)),
            candidate.title.clone(),
        )
    });
    let mut mains = BTreeSet::new();
    let varied = fitting
        .into_iter()
        .filter(|(candidate, _)| mains.insert(candidate.main.clone()));
    let suggestions = varied.take(SUGGESTIONS).map(|(candidate, verdict)| {
        let habit = candidate.habit.as_ref();
        Suggestion {
            meal_id: candidate.own,
            entry_id: habit.map(|habit| habit.entry),
            totals: candidate.values,
            verdict,
            after: allowance.left(&(eaten + candidate.values)),
            why: Why {
                count: habit.map_or(0, |habit| habit.count),
                at_this_meal: habit.map_or(0, |habit| habit.count_at(meal)),
                last: habit.map(|habit| habit.last),
                troubles: habit.map_or(0, |habit| habit.troubles),
            },
            title: candidate.title,
            flags: candidate.flags,
        }
    });
    Ok(Suggestions {
        meal,
        left: LeftNow {
            day: left,
            meal_fat: allowance.limits.map(|limits| before.meal.left(&limits)),
        },
        missing: day.missing(),
        suggestions: suggestions.collect(),
        left_out,
    })
}

/// Own meals and habits, each title once, in no order.
pub fn candidates(store: &Store, user: i64, today: Date) -> Result<Vec<Candidate>, AppError> {
    let mut habits = habits(store, user, today)?;
    let own = store.meals(user)?;
    let mut candidates = Vec::with_capacity(own.len());
    for own in &own {
        let habit = habits.get(&key(&own.title)).cloned();
        candidates.push(Candidate::own(own, habit));
    }
    for own in &own {
        habits.remove(&key(&own.title));
    }
    let usual = habits
        .into_values()
        .filter(|habit| habit.count >= MIN_COUNT);
    candidates.extend(usual.map(Candidate::eaten));
    Ok(candidates)
}
