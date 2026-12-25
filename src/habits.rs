//! What a user eats again and again: for writing it again and for suggestions.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::meal::Meal;
use crate::nutrition::{Flags, Values, tenths};
use crate::present;
use crate::store::{Eaten, OwnMeal, PhotoView, RecentItem, Store};
use crate::text::food_key;
use crate::trouble::Troubles;

/// How far back it looks from the last entry, so that a diary taken up again
/// after a long time still knows what was in it.
const DAYS: i32 = 90;
/// How many items and meals are offered for writing again.
const RECENT: u32 = 30;
/// The same for finding them by name: a whole year, also a leap one.
const FOUND_DAYS: i32 = 366;
/// More different ones than a year has for nearly everybody: five new ones each
/// day. It only keeps the answer from growing without an end, and whoever has
/// more is told.
const FOUND: u32 = 2000;
/// What is offered with one tap was eaten at that kind of meal at least so many
/// times in so many days up to today.
const USUAL_TIMES: u32 = 4;
const USUAL_DAYS: i32 = 30;
/// For so many days people eat from one pot.
const POT_DAYS: i32 = 4;
/// Less of a portion than this is no more than a rounded weight.
const POT_REST: f64 = 0.1;

/// Meals of nearly the same title.
#[derive(Debug, Clone)]
pub struct Habit {
    /// See `key`.
    pub key: String,
    /// This and all to `last` are of the last time.
    pub title: String,
    pub entry: i64,
    pub values: Values,
    /// Is there more in it, with unknown values?
    pub incomplete: bool,
    portion: f64,
    pub flags: Option<Flags>,
    /// The key of the item with the most energy.
    pub main: String,
    pub last: Date,
    pub count: u32,
    /// How many times it was before a trouble.
    pub troubles: u32,
    /// How many times at each kind of meal.
    kinds: Kinds,
    /// The same only in the last `USUAL_DAYS`.
    lately: Kinds,
    /// Portions in the order they are eaten, with those put aside for later.
    helpings: Vec<(Date, f64)>,
}

type Kinds = BTreeMap<Meal, u32>;

/// Eaten before, for writing it again.
#[derive(Debug, Serialize)]
pub struct Again {
    items: Vec<RecentItem>,
    meals: Vec<PastMeal>,
}

/// All that may be found by its name.
#[derive(Debug, Serialize)]
pub struct Year {
    /// Is it really all, not only what was eaten most often?
    whole: bool,
    #[serde(flatten)]
    eaten: Again,
}

/// As it was the last time.
#[derive(Debug, Serialize)]
struct PastMeal {
    entry_id: i64,
    date: Date,
    title: String,
    kcal: f64,
    fat: f64,
    fat_high: f64,
    /// Is there more in it, with unknown values?
    incomplete: bool,
    /// Which the values belong to.
    portion: f64,
    photo: Option<PhotoView>,
    count: u32,
    kinds: Kinds,
    usual_at: Vec<Meal>,
}

#[derive(Debug, Serialize)]
pub struct UsualMeal {
    #[serde(flatten)]
    meal: OwnMeal,
    kinds: Kinds,
    usual_at: Vec<Meal>,
    pot_left: Option<f64>,
}

impl Habit {
    fn new(key: String) -> Self {
        Self {
            key,
            title: String::new(),
            entry: 0,
            values: Values::default(),
            incomplete: false,
            portion: 1.0,
            flags: None,
            main: String::new(),
            last: Date::ZERO,
            count: 0,
            troubles: 0,
            kinds: Kinds::new(),
            lately: Kinds::new(),
            helpings: Vec::new(),
        }
    }

    fn add(&mut self, eaten: Eaten, before_trouble: bool, is_late: bool) {
        self.helpings.push((eaten.when.date(), eaten.portion));
        *self.kinds.entry(eaten.when.meal()).or_default() += 1;
        if is_late {
            *self.lately.entry(eaten.when.meal()).or_default() += 1;
        }
        self.count += 1;
        self.troubles += u32::from(before_trouble);
        self.main = eaten
            .names
            .first()
            .map_or_else(String::new, |name| food_key(name));
        self.last = eaten.when.date();
        self.title = eaten.title;
        self.entry = eaten.id;
        self.values = eaten.values;
        self.incomplete = eaten.incomplete;
        self.portion = eaten.portion;
        self.flags = eaten.flags;
    }

    pub fn count_at(&self, meal: Meal) -> u32 {
        self.kinds.get(&meal).copied().unwrap_or(0)
    }

    /// Is it eaten at such a kind of meal?
    pub fn suits(&self, meal: Meal) -> bool {
        self.kinds.keys().any(|kind| kind.is_like(meal))
    }

    /// The kinds of meal at which it is eaten so often that it may be offered
    /// there. Nothing that troubles come after.
    fn usual_at(&self) -> Vec<Meal> {
        let often = self
            .lately
            .iter()
            .filter(|(_, times)| **times >= USUAL_TIMES && !self.disagrees());
        often.map(|(meal, _)| *meal).collect()
    }

    /// How many portions are most likely left of a pot for so many, by what was
    /// written. `None` when none is begun and when the last one is finished.
    /// Nothing that troubles come after.
    fn pot_left(&self, portions: u32, today: Date) -> Option<f64> {
        if portions < 2 || self.disagrees() {
            return None;
        }
        let pot = Pot::last(f64::from(portions), &self.helpings)?;
        (!pot.is_finished() && is_soon(pot.last, today)).then(|| tenths(pot.left))
    }

    /// Was it before a trouble at least as often as not?
    pub fn disagrees(&self) -> bool {
        self.troubles > 0 && self.troubles * 2 >= self.count
    }
}

/// Something that was cooked at once and is eaten for some days.
struct Pot {
    begun: Date,
    /// The last time somebody ate from it.
    last: Date,
    left: f64,
}

impl Pot {
    /// The last one of those that the portions are from, each with `size` portions.
    fn last(size: f64, helpings: &[(Date, f64)]) -> Option<Self> {
        let mut last: Option<Self> = None;
        for &(day, portion) in helpings {
            let same = last.take().filter(|pot| pot.goes_on(day));
            let pot = same.unwrap_or(Self {
                begun: day,
                last: day,
                left: size,
            });
            last = Some(Self {
                last: day,
                left: pot.left - portion,
                ..pot
            });
        }
        last
    }

    fn is_finished(&self) -> bool {
        self.left < POT_REST
    }

    /// Is a portion of that day still from this one? More than there was in it
    /// is rather a mistake in the portions than a new one cooked at once.
    fn goes_on(&self, day: Date) -> bool {
        is_soon(
            if self.is_finished() {
                self.begun
            } else {
                self.last
            },
            day,
        )
    }
}

/// Do people still eat on `day` from a pot of `since`?
fn is_soon(since: Date, day: Date) -> bool {
    day < since.saturating_add(POT_DAYS.days())
}

/// The same for titles of the same meal.
pub fn key(title: &str) -> String {
    let key = food_key(title);
    // Nothing but numbers and marks.
    if key.is_empty() {
        title.to_owned()
    } else {
        key
    }
}

/// So many days to the last entry.
fn window(store: &Store, user: i64, today: Date, days: i32) -> Result<(Date, Date), AppError> {
    let to = store.last_day(user, today)?.unwrap_or(today);
    Ok((to.saturating_sub((days - 1).days()), to))
}

/// By their keys.
pub fn habits(store: &Store, user: i64, today: Date) -> Result<HashMap<String, Habit>, AppError> {
    habits_within(store, user, today, window(store, user, today, DAYS)?)
}

fn habits_within(
    store: &Store,
    user: i64,
    today: Date,
    (from, to): (Date, Date),
) -> Result<HashMap<String, Habit>, AppError> {
    let lately = today.saturating_sub((USUAL_DAYS - 1).days())..=today;
    let troubles = Troubles::after_meals(store, user, from, to)?;
    let mut habits: HashMap<String, Habit> = HashMap::new();
    store.each_eaten(user, from, to, |eaten| {
        let before_trouble = troubles.of(&eaten).is_some();
        let habit = habits
            .entry(key(&eaten.title))
            .or_insert_with_key(|key| Habit::new(key.clone()));
        let is_late = lately.contains(&eaten.when.date());
        habit.add(eaten, before_trouble, is_late);
    })?;
    // What is put aside for tomorrow is no habit yet, but it is not in the pot.
    let later = today.saturating_add(1.day());
    store.each_eaten(user, later, present::furthest(today), |eaten| {
        if let Some(habit) = habits.get_mut(&key(&eaten.title)) {
            habit.helpings.push((eaten.when.date(), eaten.portion));
        }
    })?;
    Ok(habits)
}

/// Which of these keys must not be advised, from the whole diary: it was before
/// a trouble at any time, or the last time something in it was not known.
pub fn unadvisable(
    store: &Store,
    user: i64,
    today: Date,
    keys: &HashSet<String>,
) -> Result<HashSet<String>, AppError> {
    if keys.is_empty() {
        return Ok(HashSet::new());
    }
    let troubles = Troubles::after_meals(store, user, Date::ZERO, today)?;
    let mut harmful = HashSet::new();
    let mut unknown = HashSet::new();
    store.each_eaten(user, Date::ZERO, today, |eaten| {
        let key = key(&eaten.title);
        // Any other one would only take memory, and the diary may be long.
        if !keys.contains(&key) {
            return;
        }
        if troubles.of(&eaten).is_some() {
            harmful.insert(key);
        } else if eaten.incomplete || eaten.doubted || eaten.flags.is_none() {
            unknown.insert(key);
        } else {
            unknown.remove(&key);
        }
    })?;
    harmful.extend(unknown);
    Ok(harmful)
}

/// What is offered for writing again.
pub fn recent(store: &Store, user: i64, today: Date) -> Result<Again, AppError> {
    again(store, user, today, (DAYS, RECENT))
}

pub fn year(store: &Store, user: i64, today: Date) -> Result<Year, AppError> {
    // One more says whether there are more.
    let mut eaten = again(store, user, today, (FOUND_DAYS, FOUND + 1))?;
    let most = FOUND as usize;
    let whole = eaten.items.len() <= most && eaten.meals.len() <= most;
    eaten.items.truncate(most);
    eaten.meals.truncate(most);
    Ok(Year { whole, eaten })
}

/// The item of exactly this name as it was eaten the last time in that year.
pub fn eaten_item(
    store: &Store,
    user: i64,
    today: Date,
    name: &str,
) -> Result<Option<RecentItem>, AppError> {
    let (from, to) = window(store, user, today, FOUND_DAYS)?;
    Ok(store.recent_items(user, from, to, 1, Some(name))?.pop())
}

/// From what is eaten most often; of the same count the latest first.
fn again(
    store: &Store,
    user: i64,
    today: Date,
    (days, most): (i32, u32),
) -> Result<Again, AppError> {
    let (from, to) = window(store, user, today, days)?;
    let habits = habits_within(store, user, today, (from, to))?;
    let mut habits: Vec<_> = habits.into_values().collect();
    habits.sort_by_key(|habit| Reverse((habit.count, habit.last, habit.entry)));
    let meals = habits.into_iter().take(most as usize).map(|habit| {
        Ok(PastMeal {
            usual_at: habit.usual_at(),
            entry_id: habit.entry,
            date: habit.last,
            title: habit.title,
            kcal: habit.values.kcal,
            fat: habit.values.fat,
            fat_high: habit.values.fat_high,
            incomplete: habit.incomplete,
            portion: habit.portion,
            photo: store.photo_of_entry(habit.entry)?,
            count: habit.count,
            kinds: habit.kinds,
        })
    });
    Ok(Again {
        items: store.recent_items(user, from, to, most, None)?,
        meals: meals.collect::<Result<_, AppError>>()?,
    })
}

/// Own meals and when they are usually eaten.
pub fn own_meals(store: &Store, user: i64, today: Date) -> Result<Vec<UsualMeal>, AppError> {
    let habits = habits(store, user, today)?;
    let meals = store.meals(user)?.into_iter().map(|meal| {
        let habit = habits.get(&key(&meal.title));
        UsualMeal {
            kinds: habit.map_or_else(Kinds::new, |habit| habit.kinds.clone()),
            usual_at: habit.map_or_else(Vec::new, Habit::usual_at),
            pot_left: habit.and_then(|habit| habit.pot_left(meal.food.portions, today)),
            meal,
        }
    });
    Ok(meals.collect())
}
