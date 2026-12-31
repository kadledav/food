//! What there should be enough of: fiber, protein and meals at regular times,
//! and how varied the food was.
//! Only numbers of whole written days. What is not written is not known, so no
//! gap in the diary may look like a time without food.

use std::collections::{BTreeMap, BTreeSet};

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::allowance::Allowance;
use crate::days::{ENOUGH, complete, last_finished};
use crate::error::AppError;
use crate::food_groups::{Group, mentioned};
use crate::habits::{key, unadvisable};
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flag, Item, tenths};
use crate::room::Room;
use crate::store::{DayValues, Eaten, SilentFood, Store, When};
use crate::suggestions::{Candidate, candidates};
use crate::summary::says_too_little;
use crate::trouble::Troubles;
use crate::variety::{Tally, Variety, serves};
use crate::week::{is_low_now, was_low};

/// Dinner and late snacks before this hour belong to the evening before.
const MORNING: i8 = 4;
/// A night longer than this, in hours, is counted. An observational study
/// (MICOL, 1998, <https://doi.org/10.1002/hep.510270605>) saw gallstones more
/// often with it, which proves no cause: it is a number, not a warning.
const LONG_NIGHT: f64 = 12.0;
/// A longer time between two meals of a day, in hours, may be the sleep of who
/// works at night, or a lunch that nobody wrote down.
const LONG_PAUSE: f64 = 8.0;
/// What all food of a day may hide less than, in grams, changes nothing.
const HIDDEN: f64 = 1.0;
/// Only a rounding of the values, in grams.
const NOTHING: f64 = 0.05;
const SOURCES: usize = 5;
/// An idea is worth it only with the fiber clearly under the target.
const LITTLE: f64 = 0.8;
/// And only of food that has some, in grams.
const RICH: f64 = 5.0;
/// Of the limit of a meal: something else will be eaten with it.
const LEAN_SHARE: f64 = 0.5;
/// What a title takes in memory besides its letters, and what a silent food of
/// a day takes, both in bytes with what the collections leave free.
const TITLE_BYTES: usize = 200;
const SILENT_BYTES: usize = 100;

/// The same numbers for the overview and for the report.
#[derive(Debug, Serialize)]
pub struct Nourishment {
    from: Date,
    to: Date,
    /// How many days count.
    days: usize,
    enough: bool,
    fiber: Fiber,
    protein: Protein,
    breakfast: Breakfast,
    night: Option<Night>,
    pause: Option<Pause>,
}

/// With what is for the user only.
#[derive(Debug, Serialize)]
pub struct Advised {
    #[serde(flatten)]
    numbers: Nourishment,
    /// Does any notice about too little food hold? Then only that is to be
    /// said.
    too_little: bool,
    idea: Option<FiberIdea>,
    variety: AdvisedVariety,
}

/// Its `idea` and that about fiber are never both there.
#[derive(Debug, Serialize)]
struct AdvisedVariety {
    #[serde(flatten)]
    numbers: Variety,
    idea: Option<Idea>,
}

#[derive(Debug, Serialize)]
struct Fiber {
    /// It may be more when something is `maybe_missing`.
    average: Option<f64>,
    target: Option<f64>,
    /// Different products that have none, but may only not say it.
    maybe_missing: usize,
    sources: Vec<Source>,
}

#[derive(Debug, Serialize)]
struct Protein {
    average: Option<f64>,
    target: Option<f64>,
}

/// Meals of one title.
#[derive(Debug, PartialEq, Serialize)]
struct Source {
    title: String,
    fiber: f64,
    count: u32,
    /// The one with the most of it.
    entry: Richest,
}

#[derive(Debug, PartialEq, Serialize)]
struct Richest {
    id: i64,
    date: Date,
    #[serde(skip)]
    fiber: f64,
}

#[derive(Debug, Serialize)]
struct Breakfast {
    /// With one written.
    days: usize,
}

#[derive(Debug, PartialEq, Serialize)]
struct Night {
    /// The one in the middle: a journey or a feast does not move it.
    usual_hours: f64,
    counted: usize,
    over_12: usize,
}

/// The longest one between two meals of a day.
#[derive(Debug, PartialEq, Serialize)]
struct Pause {
    hours: f64,
    date: Date,
    from: Clock,
    to: Clock,
}

/// Something of the user's own to eat.
#[derive(Debug, PartialEq, Serialize)]
struct Idea {
    meal_id: Option<i64>,
    /// The last time it was eaten.
    entry_id: Option<i64>,
    title: String,
    fat_high: f64,
}

#[derive(Debug, PartialEq, Serialize)]
struct FiberIdea {
    #[serde(flatten)]
    food: Idea,
    fiber: f64,
}

impl From<Candidate> for Idea {
    fn from(food: Candidate) -> Self {
        Self {
            meal_id: food.own,
            entry_id: food.habit.map(|habit| habit.entry),
            title: food.title,
            fat_high: food.values.fat_high,
        }
    }
}

/// When something was eaten on the complete days, by the days it belongs to.
#[derive(Default)]
struct Eating {
    days: BTreeMap<Date, Vec<When>>,
}

impl Eating {
    /// In the order it was eaten.
    fn add(&mut self, meal: When) {
        self.days.entry(day_of(&meal)).or_default().push(meal);
    }

    fn meals(&self, date: Date) -> &[When] {
        self.days.get(&date).map_or(&[], Vec::as_slice)
    }

    /// Of a day that begins with a breakfast.
    fn breakfast(&self, date: Date) -> Option<&When> {
        self.meals(date).first().filter(|meal| is_breakfast(meal))
    }

    /// From the last meal of the day before in hours. `None` unless both the
    /// dinner and the breakfast are written: before a morning snack there may
    /// only be a breakfast that nobody wrote down.
    fn night_before(&self, date: Date) -> Option<f64> {
        let last = self.meals(date.yesterday().ok()?).last()?;
        let first = self.breakfast(date)?;
        is_evening(last.meal()).then(|| hours(last, first))
    }

    fn longest_pause(&self, date: Date) -> Option<Pause> {
        let pauses = self.meals(date).windows(2).filter_map(|two| match two {
            [before, after] => Some(Pause {
                hours: hours(before, after),
                date,
                from: before.time(),
                to: after.time(),
            }),
            _ => None,
        });
        pauses.reduce(longer)
    }
}

/// Of two that are as long the earlier one.
fn longer(first: Pause, second: Pause) -> Pause {
    if second.hours > first.hours {
        second
    } else {
        first
    }
}

fn is_evening(meal: Meal) -> bool {
    matches!(meal, Meal::Dinner | Meal::LateSnack)
}

fn is_breakfast(meal: &When) -> bool {
    meal.meal() == Meal::Breakfast
}

/// A late snack after midnight ends the day before.
fn day_of(meal: &When) -> Date {
    let is_late = is_evening(meal.meal()) && meal.at().hour() < MORNING;
    if is_late {
        meal.date().saturating_sub(1.day())
    } else {
        meal.date()
    }
}

/// As the clock shows them, like everywhere: an hour more or less in the night
/// when the time changes.
fn hours(from: &When, to: &When) -> f64 {
    let minutes = to.at().duration_since(from.at()).as_mins();
    minutes as f64 / 60.0
}

/// What happens on most nights; with fewer of them nobody can tell.
fn night(mut nights: Vec<f64>) -> Option<Night> {
    nights.sort_by(f64::total_cmp);
    let middle = nights.len() / 2;
    let usual = if nights.len() % 2 == 1 {
        nights[middle]
    } else {
        (nights.get(middle.checked_sub(1)?)? + nights[middle]) / 2.0
    };
    (nights.len() >= ENOUGH).then(|| Night {
        usual_hours: tenths(usual),
        counted: nights.len(),
        over_12: nights.iter().filter(|hours| **hours > LONG_NIGHT).count(),
    })
}

/// What meals of one title brought.
struct Brought {
    fiber: f64,
    count: u32,
    entry: Richest,
}

/// The titles with some fiber. The same ones are one here as in the sources of
/// fat.
#[derive(Default)]
struct Titles(BTreeMap<String, Brought>);

impl Titles {
    /// Without room it keeps no new title, and then `room` says so.
    fn add(&mut self, meal: Eaten, room: &mut Room) {
        let this = Richest {
            id: meal.id,
            date: meal.when.date(),
            fiber: meal.values.fiber,
        };
        if let Some(brought) = self.0.get_mut(&meal.title) {
            brought.fiber += this.fiber;
            brought.count += 1;
            if this.fiber > brought.entry.fiber {
                brought.entry = this;
            }
        } else if this.fiber > 0.0 && room.take(TITLE_BYTES + meal.title.len()) {
            let brought = Brought {
                fiber: this.fiber,
                count: 1,
                entry: this,
            };
            self.0.insert(meal.title, brought);
        }
    }

    /// Those that brought the most of it.
    fn best(self) -> Vec<Source> {
        let mut titles: Vec<_> = self.0.into_iter().collect();
        // Stable: of the same fiber by the title.
        titles.sort_by(|(_, a), (_, b)| b.fiber.total_cmp(&a.fiber));
        let best = titles.into_iter().take(SOURCES);
        best.map(|(title, brought)| Source {
            title,
            fiber: tenths(brought.fiber),
            count: brought.count,
            entry: brought.entry,
        })
        .collect()
    }
}

/// How many different foods may have fiber that would be seen in the sum of
/// their day.
fn hiding(silent: &[SilentFood]) -> usize {
    let mut days: BTreeMap<Date, f64> = BTreeMap::new();
    for food in silent {
        *days.entry(food.date).or_default() += food.hides;
    }
    let hiding = silent
        .iter()
        .filter(|food| food.hides >= NOTHING && days[&food.date] >= HIDDEN);
    hiding.map(|food| &food.key).collect::<BTreeSet<_>>().len()
}

fn average(days: &[&DayValues], of: impl Fn(&DayValues) -> f64) -> Option<f64> {
    let sum: f64 = days.iter().map(|day| of(day)).sum();
    (days.len() >= ENOUGH).then(|| tenths(sum / days.len() as f64))
}

pub fn numbers(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Nourishment, AppError> {
    let target = Allowance::new(store, user, to)?.target;
    let days = store.days(user, from, to)?;
    let whole = complete(&days, today);
    let dates: BTreeSet<Date> = whole.iter().map(|day| day.date).collect();

    let mut room = Room::default();
    let mut silent = Vec::new();
    store.each_silent_on_fiber(user, from, to, |food| {
        if dates.contains(&food.date) && room.take(SILENT_BYTES + food.key.len()) {
            silent.push(food);
        }
    })?;
    let maybe_missing = hiding(&silent);
    drop(silent);

    let mut titles = Titles::default();
    let mut eating = Eating::default();
    store.each_eaten(user, from, to, |meal| {
        if !dates.contains(&meal.when.date()) {
            return;
        }
        // Water and black coffee are written too.
        if meal.values.kcal > 0.0 {
            eating.add(meal.when);
        }
        titles.add(meal, &mut room);
    })?;
    room.check()?;
    let has_breakfast = |date: &&Date| eating.meals(**date).iter().any(is_breakfast);
    let follows = |date: &&Date| date.yesterday().is_ok_and(|before| dates.contains(&before));
    let nights = dates.iter().filter(follows);
    let nights = nights.filter_map(|date| eating.night_before(*date));
    // A lunch that is not there may only be missing in the diary.
    let has_all_meals = |day: &&&DayValues| day.main_meals as usize == Meal::MAIN.len();
    let pauses = whole.iter().filter(has_all_meals);
    let pauses = pauses.filter_map(|day| eating.longest_pause(day.date));

    let enough = whole.len() >= ENOUGH;
    Ok(Nourishment {
        from,
        to,
        days: whole.len(),
        enough,
        fiber: Fiber {
            average: average(&whole, |day| day.values.fiber),
            target: target.map(|target| target.fiber),
            maybe_missing,
            sources: titles.best(),
        },
        protein: Protein {
            average: average(&whole, |day| day.values.protein),
            target: target.map(|target| target.protein),
        },
        breakfast: Breakfast {
            days: dates.iter().filter(has_breakfast).count(),
        },
        night: night(nights.collect()),
        // Another one would not be the longest.
        pause: pauses
            .reduce(longer)
            .filter(|pause| enough && pause.hours <= LONG_PAUSE)
            .map(|pause| Pause {
                hours: tenths(pause.hours),
                ..pause
            }),
    })
}

pub fn nourishment(
    store: &Store,
    user: i64,
    from: Date,
    to: Date,
    today: Date,
) -> Result<Advised, AppError> {
    let numbers = numbers(store, user, from, to, today)?;
    let allowance = Allowance::new(store, user, to)?;
    // A row of low days may have begun before.
    let earlier = from.saturating_sub(7.days());
    let finished = store.days(user, earlier, to.min(last_finished(today)))?;
    let too_little = is_low_now(store, user, today)?
        || says_too_little(store, user, today)?
        || was_low(&finished, from, allowance.low_energy());
    let Fiber {
        average, target, ..
    } = numbers.fiber;
    let is_little = average
        .zip(target)
        .is_some_and(|(average, target)| average < target * LITTLE);
    // Nothing is advised only because a package is silent.
    let is_sure = numbers.fiber.maybe_missing == 0;
    let idea = if !too_little && is_little && is_sure {
        fiber_idea(store, user, (from, to), today)?
    } else {
        None
    };

    let whole = complete(&finished, today).into_iter().map(|day| day.date);
    let mut tally = Tally::new(whole.filter(|date| *date >= from));
    store.each_item(user, from, to, |item| tally.add(&item))?;
    let mut variety = AdvisedVariety {
        numbers: tally.finish(),
        idea: None,
    };
    if !too_little {
        let missing = variety.numbers.missing(allowance.limits.is_some());
        let suspects = if missing.is_empty() {
            None
        } else {
            suspects(store, user, today)?
        };
        let without = suspects.as_ref().and_then(|suspects| {
            let mut groups = missing.into_iter();
            groups.find(|group| !suspects.iter().any(|(suspect, _)| suspect == group))
        });
        variety.numbers.conclude(without);
        if let (Some(suspects), Some(group), None) = (&suspects, without, &idea) {
            variety.idea = idea_with(store, user, (from, to), today, group, suspects)?;
        }
    }
    Ok(Advised {
        numbers,
        too_little,
        idea,
        variety,
    })
}

/// Foods of the table by their groups and names.
type Suspects = BTreeSet<(Group, &'static str)>;

/// All foods that may have been in a meal before a trouble, in the whole diary.
/// `None` when a name in such a meal does not tell: it may have been anything.
fn suspects(store: &Store, user: i64, today: Date) -> Result<Option<Suspects>, AppError> {
    let troubles = Troubles::after_meals(store, user, Date::ZERO, today)?;
    let mut suspects = Suspects::new();
    let mut is_known = true;
    store.each_eaten(user, Date::ZERO, today, |eaten| {
        if !is_known || troubles.of(&eaten).is_none() {
            return;
        }
        // The title may tell more than the items, but it does not have to.
        let mut foods = mentioned(&eaten.title).unwrap_or_default();
        is_known = !eaten.names.is_empty();
        for name in &eaten.names {
            match mentioned(name) {
                Some(more) => foods.extend(more),
                None => is_known = false,
            }
        }
        suspects.extend(foods.iter().map(|food| (food.group, food.name)));
    })?;
    Ok(is_known.then_some(suspects))
}

/// The meal of the user with the most fiber that nothing speaks against.
fn fiber_idea(
    store: &Store,
    user: i64,
    period: (Date, Date),
    today: Date,
) -> Result<Option<FiberIdea>, AppError> {
    let mut good = harmless(store, user, period, today)?;
    good.retain(|food| food.values.fiber >= RICH);
    // Stable: of the same fiber the one with less fat.
    good.sort_by(|a, b| b.values.fiber.total_cmp(&a.values.fiber));
    let best = good.into_iter().next();
    Ok(best.map(|food| FiberIdea {
        fiber: food.values.fiber,
        food: food.into(),
    }))
}

/// The leanest one with enough of the group in a portion and nothing of what
/// was in a meal before a trouble.
fn idea_with(
    store: &Store,
    user: i64,
    period: (Date, Date),
    today: Date,
    group: Group,
    suspects: &Suspects,
) -> Result<Option<Idea>, AppError> {
    for food in harmless(store, user, period, today)? {
        let (items, portions) = items(store, user, &food)?;
        let items = items.iter().filter(|item| !item.added);
        let is_suspect = items.clone().any(|item| {
            let Some(foods) = mentioned(&item.name) else {
                return !suspects.is_empty();
            };
            let mut foods = foods.iter().map(|food| (food.group, food.name));
            foods.any(|food| suspects.contains(&food))
        });
        let eaten = items.map(|item| (item.name.as_str(), item.grams / f64::from(portions)));
        if !is_suspect && serves(eaten, group) {
            return Ok(Some(food.into()));
        }
    }
    Ok(None)
}

/// What it is made of, and for how many portions.
fn items(store: &Store, user: i64, food: &Candidate) -> Result<(Vec<Item>, u32), AppError> {
    Ok(match (food.own, &food.habit) {
        (Some(meal), _) => {
            let meal = store.meal(user, meal)?;
            (meal.items, meal.food.portions)
        }
        (None, Some(habit)) => (store.entry(user, habit.entry)?.items, 1),
        (None, None) => (Vec::new(), 1),
    })
}

/// Meals of the user that nothing speaks against, the leanest first. The same
/// diary always gives the same ones.
fn harmless(
    store: &Store,
    user: i64,
    (from, to): (Date, Date),
    today: Date,
) -> Result<Vec<Candidate>, AppError> {
    let limit = Allowance::new(store, user, today)?
        .limits
        .map(|limits| limits.meal * LEAN_SHARE);
    let fattest = store.fat_sources(user, from, to)?;
    let fattest = fattest.first().map(|source| key(&source.title));
    let mut good = candidates(store, user, today)?;
    good.retain(|food| is_good(food, limit) && fattest.as_ref() != Some(&key(&food.title)));
    let keys = good.iter().map(|food| key(&food.title)).collect();
    let not_these = unadvisable(store, user, today, &keys)?;
    good.retain(|food| !not_these.contains(&key(&food.title)));
    good.sort_by(|a, b| {
        let fat = a.values.fat_high.total_cmp(&b.values.fat_high);
        fat.then_with(|| a.title.cmp(&b.title))
    });
    Ok(good)
}

/// Never bloating nor with something unknown; with the diet also lean, by the
/// upper estimate, and without anything it warns of.
fn is_good(food: &Candidate, limit: Option<f64>) -> bool {
    let flags = food.flags.as_ref();
    let is_harmless = flags.is_some_and(|flags| match limit {
        Some(_) => flags.is_empty(),
        None => !flags.contains(&Flag::Bloating),
    });
    is_harmless && !food.incomplete && limit.is_none_or(|limit| food.values.fat_high <= limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nutrition::Values;
    use crate::store::When;

    fn date(day: i8) -> Date {
        Date::constant(2026, 3, day)
    }

    fn eaten(day: i8, time: &str, meal: Meal, title: &str, fiber: f64) -> Eaten {
        let time = time.parse().expect("a time");
        Eaten {
            id: i64::from(day),
            when: When::new(date(day), time, meal, date(31)).expect("a moment"),
            title: title.to_owned(),
            flags: None,
            values: Values {
                fiber,
                ..Values::default()
            },
            incomplete: false,
            portion: 1.0,
            names: Vec::new(),
            trouble: None,
            from_package: false,
            doubted: false,
        }
    }

    fn eating(meals: &[(i8, &str, Meal)]) -> Eating {
        let mut eating = Eating::default();
        for (day, time, meal) in meals {
            eating.add(eaten(*day, time, *meal, "jídlo", 0.0).when);
        }
        eating
    }

    #[test]
    fn a_night_is_between_a_dinner_and_a_breakfast() {
        use Meal::{Breakfast, Dinner, LateSnack, Lunch, MorningSnack};
        let night = |meals: &[_]| eating(meals).night_before(date(2));
        let dinner = (1, "19:00", Dinner);
        assert_eq!(night(&[dinner, (2, "07:30", Breakfast)]), Some(12.5));
        // The breakfast may only be forgotten.
        assert_eq!(night(&[dinner, (2, "10:00", MorningSnack)]), None);
        let snack = (2, "06:00", MorningSnack);
        assert_eq!(night(&[dinner, snack, (2, "07:30", Breakfast)]), None);
        // After midnight it is still the same evening.
        let late = (2, "00:30", LateSnack);
        assert_eq!(night(&[dinner, late, (2, "08:00", Breakfast)]), Some(7.5));
        let latest = (2, "03:59", LateSnack);
        let after = night(&[dinner, latest, (2, "07:59", Breakfast)]);
        assert_eq!(after, Some(4.0));
        // Nobody knows whether the dinner or the breakfast was left out.
        let breakfast = (2, "07:00", Breakfast);
        assert_eq!(night(&[(1, "12:00", Lunch), breakfast]), None);
        assert_eq!(night(&[dinner, (2, "12:00", Lunch)]), None);
        assert_eq!(night(&[breakfast]), None);
        assert_eq!(night(&[dinner]), None);
        // Who gets up at three eats a breakfast of that day.
        assert_eq!(night(&[dinner, (2, "03:30", Breakfast)]), Some(8.5));
        // Summer time began on this one: by the clock, like everywhere.
        let spring = eating(&[(28, "19:00", Dinner), (29, "07:00", Breakfast)]);
        assert_eq!(spring.night_before(date(29)), Some(12.0));
    }

    #[test]
    fn a_journey_does_not_move_the_usual_night() {
        let usual = |nights: &[f64]| night(nights.to_vec()).map(|night| night.usual_hours);
        assert_eq!(usual(&[12.0, 20.0, 11.5]), Some(12.0));
        assert_eq!(usual(&[12.0, 11.0, 12.5, 6.0]), Some(11.5));
        assert_eq!(usual(&[12.0, 12.0]), None);
        assert_eq!(usual(&[]), None);
        let night = night(vec![12.0, 12.1, 13.0]).expect("enough nights");
        assert_eq!((night.counted, night.over_12), (3, 2));
    }

    #[test]
    fn the_longest_pause_is_the_earlier_one_of_the_same() {
        let eating = eating(&[
            (1, "07:00", Meal::Breakfast),
            (1, "12:00", Meal::Lunch),
            (1, "17:00", Meal::Dinner),
            (1, "19:00", Meal::LateSnack),
        ]);
        let pause = eating.longest_pause(date(1)).expect("a pause");
        assert_eq!((pause.hours, pause.from.to_string()), (5.0, "07:00".into()));
        assert_eq!(eating.longest_pause(date(2)), None);
    }

    #[test]
    fn sources_are_by_titles() {
        let meals = [
            eaten(1, "07:00", Meal::Breakfast, "Kaše", 4.0),
            eaten(2, "07:00", Meal::Breakfast, "Kaše", 6.0),
            eaten(3, "07:00", Meal::Breakfast, "Kaše", 6.0),
            eaten(1, "12:00", Meal::Lunch, "Čočka", 15.0),
            eaten(2, "12:00", Meal::Lunch, "Ryba", 0.0),
        ];
        let mut titles = Titles::default();
        for meal in meals {
            titles.add(meal, &mut Room::default());
        }
        let sources = titles.best();
        let found: Vec<_> = sources
            .iter()
            .map(|one| (one.title.as_str(), one.fiber, one.count, one.entry.id))
            .collect();
        assert_eq!(found, [("Kaše", 16.0, 3, 2), ("Čočka", 15.0, 1, 1)]);
    }
}
