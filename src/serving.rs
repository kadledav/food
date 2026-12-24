//! An own meal or a recipe before it is eaten: what some of it has, how that
//! suits, and what would make it lighter. The same about a meal of the diary
//! before it is eaten again. Nothing is written.

use serde::Serialize;

use crate::allowance::{EnergyView, Left};
use crate::diet::Verdict;
use crate::error::AppError;
use crate::nutrition::{Flags, Item, Values, total};
use crate::overview::{Judge, PresentFat};
use crate::recipe::{Amount, Lighter, Part};
use crate::store::{OwnMeal, Store, When};
use crate::unknown::Unknown;

#[derive(Debug, Serialize)]
pub struct Serving {
    amount: Part,
    /// What would be written.
    items: Vec<Item>,
    totals: Values,
    /// Only with the diet.
    verdict: Option<Verdict>,
    after: Left,
    /// The most grams that still fit; `None` when nobody can tell.
    most: Option<f64>,
    lighter: Option<LighterView>,
    diet: Option<PresentFat>,
    energy: Option<EnergyView>,
    meal: OwnMeal,
}

#[derive(Debug, Serialize)]
struct LighterView {
    name: String,
    positions: Vec<usize>,
    fat: f64,
    fat_high: f64,
    /// Something unknown in the food may bring even more.
    incomplete: bool,
    half: Change,
    without: Change,
}

/// The same share of the pot, cooked another way.
#[derive(Debug, Serialize)]
struct Change {
    totals: Values,
    /// How much of it would fit, as in a verdict.
    portion: Option<f64>,
}

pub fn serving(
    store: &Store,
    user: i64,
    id: i64,
    amount: Amount,
    when: When,
) -> Result<Serving, AppError> {
    let meal = store.meal(user, id)?;
    let judge = Judge::new(store, user, when)?;
    let part = meal.food.part(amount).map_err(AppError::Invalid)?;
    let items = part.of(&meal.items).map_err(AppError::Invalid)?;
    let totals = total(&items);
    let (verdict, after) = judge.food(&totals, meal.flags.as_ref());
    let incomplete = !meal.unknown.is_empty();
    let grams = meal.food.fat_by_grams(&meal.items);
    let most = grams
        .filter(|_| !incomplete)
        .and_then(|fat| judge.largest(fat, meal.food.most_grams()?));
    let lighter = part.lighter(&meal.items);
    Ok(Serving {
        amount: part,
        items,
        totals,
        verdict: match incomplete {
            true => verdict.map(Verdict::incomplete),
            false => verdict,
        },
        after,
        most,
        lighter: lighter.map(|lighter| view(lighter, incomplete, &judge)),
        diet: judge.diet(),
        energy: judge.energy(),
        meal,
    })
}

fn view(lighter: Lighter, incomplete: bool, judge: &Judge<'_>) -> LighterView {
    // Nobody knows which ingredient the flags are about, and how much of it
    // fits does not depend on them.
    let change = |totals: Values| Change {
        portion: judge
            .food(&totals, None)
            .0
            .and_then(|verdict| verdict.portion),
        totals,
    };
    LighterView {
        name: lighter.name,
        positions: lighter.positions,
        fat: lighter.fat,
        fat_high: lighter.fat_high,
        incomplete,
        half: change(lighter.half),
        without: change(lighter.without),
    }
}

/// A meal of the diary as if it was eaten once more, all of it.
#[derive(Debug, Serialize)]
pub struct Repeated {
    title: String,
    totals: Values,
    flags: Option<Flags>,
    unknown: Unknown,
    /// Only with the diet, and when there is something to judge.
    verdict: Option<Verdict>,
    after: Left,
    diet: Option<PresentFat>,
    energy: Option<EnergyView>,
}

pub fn repeated(store: &Store, user: i64, id: i64, when: When) -> Result<Repeated, AppError> {
    let entry = store.entry(user, id)?;
    let judge = Judge::new(store, user, when)?;
    let totals = total(&entry.items);
    let (verdict, after) = judge.food(&totals, entry.flags.as_ref());
    let verdict = verdict.filter(|_| !entry.items.is_empty());
    Ok(Repeated {
        verdict: match entry.unknown.is_empty() {
            true => verdict,
            false => verdict.map(Verdict::incomplete),
        },
        after,
        diet: judge.diet(),
        energy: judge.energy(),
        title: entry.title,
        totals,
        flags: entry.flags,
        unknown: entry.unknown,
    })
}
