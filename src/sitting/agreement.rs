//! Many mixed days: the day, "Můžu tohle?" and the suggestions must tell the
//! same about the meal that goes on.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use serde_json::{Value, json};

use crate::dice::Dice;
use crate::error::AppError;
use crate::estimate::{Failure, Task};
use crate::meal::Meal;
use crate::overview;
use crate::store::{Budget, Content, Input, Question, Role, Store, When};
use crate::suggestions::suggestions;

const KINDS: [Meal; 3] = [Meal::Lunch, Meal::Dinner, Meal::LateSnack];
const DAYS: i64 = 400;
/// Food without anything, drunk around every entry and at the present time.
const WATER: &str = "Voda";
const NOW: &str = "Teď";

/// The present and what is written before and after it; `None` is the fat of
/// an estimate that failed.
type Day = (When, Vec<(When, Option<f64>)>);

fn mixed_day(dice: &mut Dice, date: Date) -> Day {
    let when = |dice: &mut Dice| {
        let time = format!("{:02}:{:02}", dice.below(24), dice.below(60));
        let time = time.parse().expect("a time");
        When::new(date, time, KINDS[dice.below(3)], date).expect("a moment")
    };
    let now = when(dice);
    let entries = (0..dice.below(12)).map(|_| {
        let is_known = dice.share() < 0.8;
        let fat = 0.1 * (1 + dice.below(90)) as f64;
        (when(dice), is_known.then_some(fat))
    });
    let mut entries: Vec<_> = entries.collect();
    entries.sort_by_key(|(when, _)| when.at());
    (now, entries)
}

fn food(title: &str, fat: f64) -> Content {
    let item = json!({ "name": title, "grams": 100, "kcal": 90, "protein": 0, "carbs": 0,
                       "fat": fat, "fiber": 0 });
    let content = json!({ "title": title, "flags": [], "items": [item] });
    serde_json::from_value(content).expect("content")
}

/// Writes entries with a new key each.
struct Diary<'a> {
    store: &'a Store,
    written: u32,
}

impl Diary<'_> {
    fn write(&mut self, user: i64, when: When, food: Option<&Content>) -> Result<i64, AppError> {
        self.written += 1;
        let key = format!("agreement-{}", self.written);
        match food {
            Some(food) => self.store.add_entry(user, &key, when, food, 0),
            None => {
                let (question, budget) = question(when.date());
                self.store
                    .add_entry_to_analyse(user, &key, when, &question.input, budget, 0)
            }
        }
    }

    /// The same entries, with water around those of the kind of `now`.
    fn write_watered(&mut self, user: i64, (now, entries): &Day) -> Result<(), AppError> {
        let water = food(WATER, 0.0);
        let present = entries.partition_point(|(when, _)| when.at() <= now.at());
        for (n, (when, fat)) in entries.iter().enumerate() {
            if n == present {
                self.write(user, *now, Some(&food(NOW, 0.0)))?;
            }
            let is_asked = when.meal() == now.meal();
            if is_asked {
                self.write(user, *when, Some(&water))?;
            }
            self.write(user, *when, fat.map(|fat| food("Jídlo", fat)).as_ref())?;
            if is_asked {
                self.write(user, *when, Some(&water))?;
            }
        }
        if present == entries.len() {
            self.write(user, *now, Some(&food(NOW, 0.0)))?;
        }
        Ok(())
    }
}

fn question(day: Date) -> (Question, Budget) {
    let input = Input {
        note: "něco".to_owned(),
        photos: Vec::new(),
    };
    let question = Question {
        reads: Task::Dishes,
        input,
        asked: 0,
    };
    (question, Budget { day, limit: 1000 })
}

/// What a watered day says about the meal that goes on now or comes next: a
/// verdict without anything before it begins a meal. The second is whether it
/// comes later.
fn by_the_day(day: &Value, kind: &Value) -> (Value, bool) {
    // Of each meal what the last water says and whether there was any food.
    let mut meals: Vec<(Value, bool)> = Vec::new();
    let mut present = 0;
    let entries = day["entries"].as_array().expect("entries");
    for entry in entries.iter().filter(|entry| entry["meal"] == *kind) {
        if entry["title"] != WATER && entry["title"] != NOW {
            meals.last_mut().expect("water before it").1 = true;
            continue;
        }
        let before = &entry["verdict"]["meal_so_far"];
        if before.is_null() {
            meals.push((Value::Null, false));
        }
        meals.last_mut().expect("a meal").0 = before.clone();
        if entry["title"] == NOW {
            present = meals.len() - 1;
        }
    }
    if meals[present].1 {
        return (meals[present].0.clone(), false);
    }
    match meals.get(present + 1) {
        Some((so_far, _)) => (so_far.clone(), true),
        None => (Value::Null, false),
    }
}

/// As the page gets it.
fn shown(view: Result<impl Serialize, AppError>) -> Value {
    serde_json::to_value(view.expect("a view")).expect("JSON")
}

#[test]
fn day_question_and_suggestions_agree() {
    let file = format!("food-agreement-{}.sqlite", std::process::id());
    let path = std::env::temp_dir().join(file);
    let store = Store::open(&path).expect("a store");
    let user = store.add_first_admin("eva", "-", 0).expect("a user");
    let watered = store.add_account("voda", Role::User, "-", 0);
    let watered = watered.expect("a user").id;
    let first = Date::constant(2026, 1, 1);
    let mut dice = Dice::new(7);
    let days = (0..DAYS).map(|n| mixed_day(&mut dice, first + n.days()));
    let days: Vec<Day> = days.collect();

    let written = store.atomically(|store| {
        let diet = json!({ "diet": { "enabled": true } });
        let profile = serde_json::from_value(diet).expect("a profile");
        for user in [user, watered] {
            store.set_profile(user, 0, &profile)?;
        }
        let mut diary = Diary { store, written: 0 };
        // Something to suggest that always fits.
        let long_ago = Date::constant(2024, 1, 1);
        let noon = "12:00".parse().expect("a time");
        let long_ago = When::new(long_ago, noon, Meal::Lunch, long_ago)?;
        let water = diary.write(user, long_ago, Some(&food(WATER, 0.0)))?;
        let water = serde_json::from_value(json!({ "entry_id": water })).expect("a meal");
        store.save_meal(user, "agreement-water", &water, 0)?;
        for day in &days {
            for (when, fat) in &day.1 {
                diary.write(user, *when, fat.map(|fat| food("Jídlo", fat)).as_ref())?;
            }
            diary.write_watered(watered, day)?;
        }
        let (question, budget) = question(first);
        store.add_query(user, "agreement-query", &question, budget, 0)
    });
    let query = written.expect("written");
    let (_, budget) = question(first);
    while let Some(job) = store.next_job(budget, None).expect("a job").job {
        let failed = store.finish_job(&job.id, &Err(Failure::Interrupted));
        assert!(failed.expect("stored"));
    }

    let (mut begun, mut planned, mut unknown) = (0, 0, 0);
    for (now, entries) in &days {
        let day = |user| shown(overview::day(&store, user, now.date()));
        let (plain, watered) = (day(user), day(watered));
        let asked = shown(overview::query(&store, user, query, *now));
        let offered = shown(suggestions(&store, user, *now, now.meal()));

        let told = || format!("{now:?} {entries:?}");
        let (expected, is_planned) = by_the_day(&watered, &json!(now.meal()));
        let mut offers = offered["suggestions"].as_array().expect("a list").iter();
        let water = offers.find(|one| one["title"] == WATER);
        let water = water.expect("water always fits");
        assert_eq!(water["verdict"]["meal_so_far"], expected, "{}", told());
        let so_far = &asked["diet"]["meal_so_far"];
        if expected.is_null() {
            let nothing = json!({ "meal": now.meal(), "fat": 0.0, "fat_high": 0.0, "missing": 0 });
            assert_eq!(*so_far, nothing, "{}", told());
        } else {
            assert_eq!(*so_far, expected, "{}", told());
            planned += u32::from(is_planned);
            begun += u32::from(!is_planned);
            unknown += u32::from(expected["missing"] != 0);
        }
        for part in ["eaten", "left", "missing"] {
            assert_eq!(asked["diet"][part], plain["diet"][part], "{}", told());
        }
        assert_eq!(offered["missing"], plain["missing"]);
        assert_eq!(offered["left"]["fat"], plain["diet"]["left"]);
    }
    assert!(begun > 50 && planned > 30 && unknown > 30);
    drop(store);
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
}
