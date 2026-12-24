//! How often diaries blame food, by many made-up ones. Run it when the rules
//! of a case or the levels change:
//! `cargo test --release --lib simulation -- --ignored --nocapture`
//!
//! Results by the length of a case, 1000 diaries of each habit, cause and
//! length of 60, 90 and 365 days:
//!
//! | `CASE_DAYS` | 3 | 4 | 6 | no end |
//! |---|---|---|---|---|
//! | blame anything, the worst of all | 6.3 % | 6.0 % | 1.5 % | 1.6 % |
//! | blame fat, the worst of all | 0.7 % | 0.7 % | 0.7 % | 0.7 % |
//! | food of every other day, after 80 % of it, found in 30 days | 98 % | 98 % | 89 % | 0 % |
//! | the same in 60 days | 100 % | 100 % | 99.9 % | 0 % |
//! | two foods in turn, after 80 % of one, in 60 days | 99.9 % | 99.9 % | 95 % | 0.2 % |
//!
//! The short ones fail with food cooked for days and rows of 6 to 12 bad days.
//! After all of it food of every other day is found in 30 days in all diaries,
//! with 6 days as well.

use super::tests::{DINNERS, LUNCHES, SIDES, eaten, find, listed};
use super::*;
use crate::dice::Dice;

/// What the dinners of a diary are like.
#[derive(Debug, Clone, Copy)]
enum Habit {
    /// By chance from a few.
    Chance,
    /// One food every so many days, else by chance.
    Every(usize),
    /// Two foods in turn, nothing else.
    InTurn,
    /// Cooked for three days, so many foods in turn.
    Leftovers(usize),
    /// One food from Monday to Friday.
    Weekdays,
    /// Another fatty one every so many days.
    FattyEvery(usize),
    /// Fat at any meal of the day, on days that are fatty as a whole.
    FattyDays,
}

/// When troubles come that have nothing to do with food.
#[derive(Debug, Clone, Copy)]
enum Cause {
    /// So many on their own.
    Chance(usize),
    /// So many rows of so many days.
    Rows(usize, usize),
    /// Bad times and good ones: of the bad days most have one.
    Times,
    /// So many meals are marked.
    Marked(usize),
}

const HABITS: [Habit; 11] = [
    Habit::Chance,
    Habit::Every(1),
    Habit::Every(2),
    Habit::Every(3),
    Habit::InTurn,
    Habit::Leftovers(1),
    Habit::Leftovers(2),
    Habit::Weekdays,
    Habit::FattyEvery(2),
    Habit::FattyEvery(3),
    Habit::FattyDays,
];
const CAUSES: [Cause; 12] = [
    Cause::Chance(3),
    Cause::Chance(5),
    Cause::Chance(10),
    Cause::Chance(25),
    Cause::Rows(2, 3),
    Cause::Rows(4, 3),
    Cause::Rows(8, 3),
    Cause::Rows(2, 6),
    Cause::Rows(4, 6),
    Cause::Rows(3, 12),
    Cause::Times,
    Cause::Marked(8),
];

fn diary(dice: &mut Dice, days: usize, habit: Habit) -> Vec<Eaten> {
    let mut meals = Vec::new();
    let mut cooked = Vec::new();
    for day in 0..days {
        let fatty_day = dice.below(3) == 0;
        let any = |dice: &mut Dice| format!("{} {}", LUNCHES[dice.below(10)], dice.below(4));
        let light = |dice: &mut Dice| 3.0 + 9.0 * dice.share();
        let special = |dice: &mut Dice, is: bool| {
            if is {
                ("schnitzel".to_owned(), 30.0)
            } else {
                (any(dice), light(dice))
            }
        };
        let (dinner, fat) = match habit {
            Habit::Chance => (DINNERS[dice.below(6)].to_owned(), 25.0 * dice.share()),
            Habit::Every(gap) => special(dice, day % gap == 0),
            Habit::Weekdays => special(dice, day % 7 < 5),
            Habit::InTurn => (DINNERS[day % 2].to_owned(), [30.0, 5.0][day % 2]),
            Habit::Leftovers(foods) => {
                if day % (3 * foods) == 0 {
                    cooked = (0..foods)
                        .map(|_| (any(dice), 25.0 * dice.share()))
                        .collect();
                }
                cooked[day % foods].clone()
            }
            Habit::FattyEvery(gap) if day % gap == 0 => (any(dice), 25.0 + 10.0 * dice.share()),
            Habit::FattyEvery(_) => (any(dice), light(dice)),
            Habit::FattyDays if fatty_day => (any(dice), 30.0),
            Habit::FattyDays => (any(dice), light(dice)),
        };
        let more = if fatty_day && matches!(habit, Habit::FattyDays) {
            20.0
        } else {
            0.0
        };
        let lunch = any(dice);
        let side = SIDES[dice.below(5)];
        let bread = ["rohlík", "chléb"][dice.below(2)];
        for (hour, title, items, fat) in [
            (7, "Snídaně", vec!["káva", bread], 4.0),
            (12, &lunch, vec![&lunch, side], light(dice) + more),
            (15, "Svačina", vec!["jablko"], 0.3 + more),
            (18, &dinner, vec![&dinner, "chléb"], fat),
        ] {
            let id = meals.len() as i64;
            meals.push(eaten(id, day as i32, hour, title, &items, fat));
        }
    }
    meals
}

/// Marks meals or gives the hours when troubles came.
fn troubles(dice: &mut Dice, days: usize, cause: Cause, meals: &mut [Eaten]) -> Vec<usize> {
    let hour = |dice: &mut Dice| 9 + dice.below(14);
    match cause {
        Cause::Chance(count) => (0..count)
            .map(|_| dice.below(days) * 24 + hour(dice))
            .collect(),
        Cause::Rows(rows, long) => (0..rows)
            .flat_map(|_| {
                let first = dice.below(days - long);
                (first..first + long).map(|day| day * 24 + 21)
            })
            .collect(),
        Cause::Times => {
            let mut is_bad = false;
            let mut came = Vec::new();
            for day in 0..days {
                is_bad = dice.share() < if is_bad { 0.8 } else { 0.06 };
                if is_bad && dice.share() < 0.8 {
                    came.push(day * 24 + hour(dice));
                }
            }
            came
        }
        Cause::Marked(count) => {
            for id in 0..count {
                meals[dice.below(meals.len())].trouble = Some(-1 - id as i64);
            }
            Vec::new()
        }
    }
}

/// Which diaries of `count` list anything and which blame fat, in %.
fn share(count: u64, blamed: impl Fn(u64) -> Patterns + Sync) -> (f64, f64) {
    const THREADS: u64 = 4;
    let of_thread = |thread: u64| {
        let (mut any, mut fat) = (0, 0);
        for seed in (1..=count).filter(|seed| seed % THREADS == thread) {
            let found = blamed(seed);
            let names = listed(&found);
            any += u32::from(!names.is_empty());
            fat += u32::from(names.contains(&"fat"));
        }
        (any, fat)
    };
    let (any, fat) = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS)
            .map(|thread| scope.spawn(move || of_thread(thread)))
            .collect();
        let counts = threads
            .into_iter()
            .map(|thread| thread.join().expect("counts"));
        counts.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
    });
    let percent = |n: u32| 100.0 * f64::from(n) / count as f64;
    (percent(any), percent(fat))
}

/// Of diaries whose troubles have nothing to do with food.
fn unconnected(count: u64, days: usize, habit: Habit, cause: Cause) -> (f64, f64) {
    share(count, |seed| {
        let mut dice = Dice::new(seed * 97 + days as u64);
        let mut meals = diary(&mut dice, days, habit);
        let came = troubles(&mut dice, days, cause, &mut meals);
        find(meals, came)
    })
}

#[test]
fn habits_accuse_nothing() {
    for habit in HABITS {
        for cause in [Cause::Chance(25), Cause::Rows(4, 3), Cause::Times] {
            let (any, fat) = unconnected(100, 90, habit, cause);
            assert!(
                any <= 5.0 && fat <= 2.0,
                "{habit:?}, {cause:?}: {any} % {fat} %"
            );
        }
    }
}

#[test]
#[ignore = "takes minutes, only for choosing the rules"]
fn simulation() {
    let count = 1000;
    let (mut most, mut most_fat) = (0.0_f64, 0.0_f64);
    for days in [60, 90, 365] {
        println!("{days} days: anything / fat, in % of diaries without a connection");
        for habit in HABITS {
            let mut line = format!("{:16}", format!("{habit:?}"));
            for cause in CAUSES {
                let (any, fat) = unconnected(count, days, habit, cause);
                line += &format!(" {any:4.1}/{fat:3.1}");
                (most, most_fat) = (most.max(any), most_fat.max(fat));
            }
            println!("{line}");
        }
    }
    println!("most {most:.1} / {most_fat:.1}");
    for days in [30, 40, 60, 90] {
        for habit in [
            Habit::Every(2),
            Habit::Every(3),
            Habit::FattyEvery(2),
            Habit::FattyEvery(3),
            Habit::InTurn,
        ] {
            for (sure, other) in [(1.0, 0.0), (0.8, 0.05), (0.6, 0.05)] {
                let (any, fat) = share(count, |seed| {
                    let mut dice = Dice::new(seed * 97 + days as u64);
                    let meals = diary(&mut dice, days, habit);
                    let mut came = Vec::new();
                    for dinner in meals.iter().skip(3).step_by(4) {
                        let day = (dinner.when.date() - tests::START).get_days() as usize;
                        if dinner.values.fat > 20.0 && dice.share() < sure {
                            came.push(day * 24 + 21);
                        }
                        if dice.share() < other {
                            came.push(day * 24 + 9 + dice.below(14));
                        }
                    }
                    find(meals, came)
                });
                println!(
                    "{days} days, {habit:?}, after {sure} of them, {other} else: found {any} %, fat {fat} %"
                );
            }
        }
    }
}
