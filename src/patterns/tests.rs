use super::*;
use crate::dice::Dice;
use crate::meal::Clock;
use crate::nutrition::{Flags, Values};
use crate::store::When;
use crate::trouble::Troubles;
use jiff::ToSpan;

pub(super) const START: Date = Date::constant(2026, 1, 1);
const LIMIT: f64 = 15.0;
pub(super) const LUNCHES: [&str; 10] = [
    "kuře",
    "těstoviny",
    "guláš",
    "ryba",
    "čočka",
    "rizoto",
    "polévka",
    "salát",
    "řízek",
    "svíčková",
];
pub(super) const SIDES: [&str; 5] = ["rýže", "knedlík", "brambory", "chléb", "zelenina"];
pub(super) const DINNERS: [&str; 6] = ["tvaroh", "šunka", "vejce", "sýr", "omeleta", "jogurt"];
const CHEESE: &str = "smažený sýr";

pub(super) fn eaten(id: i64, day: i32, hour: i8, title: &str, items: &[&str], fat: f64) -> Eaten {
    let date = START.saturating_add(day.days());
    let time = Clock::from(jiff::civil::time(hour, 0, 0, 0));
    let when = When::new(date, time, Meal::usual_at(time), date).expect("a moment");
    Eaten {
        id,
        when,
        title: title.to_owned(),
        flags: Some(Flags::default()),
        values: Values {
            fat,
            fat_high: fat,
            ..Values::default()
        },
        names: items.iter().map(|name| (*name).to_owned()).collect(),
        trouble: None,
        portion: 1.0,
        from_package: false,
        doubted: false,
        incomplete: false,
    }
}

/// Four meals a day: some always the same, some by chance, and once in a
/// while the cheese.
fn diary(dice: &mut Dice, days: i32, cheese: f64) -> Vec<Eaten> {
    let mut meals: Vec<Eaten> = Vec::new();
    for day in 0..days {
        let bread = ["rohlík", "ovesná kaše"][dice.below(2)];
        let fruit = ["jablko", "banán"][dice.below(2)];
        let (lunch, side) = (LUNCHES[dice.below(10)], SIDES[dice.below(5)]);
        let is_cheese = dice.share() < cheese;
        let dinner = if is_cheese {
            CHEESE
        } else {
            DINNERS[dice.below(6)]
        };
        let fat = if is_cheese {
            40.0
        } else {
            4.0 + 8.0 * dice.share()
        };
        for (hour, title, items, fat) in [
            (7, "Snídaně", &["káva", bread][..], 4.0),
            (12, lunch, &[lunch, side], 5.0 + 15.0 * dice.share()),
            (15, "Svačina", &[fruit], 0.3),
            (18, dinner, &[dinner, "chléb", "máslo"], fat),
        ] {
            meals.push(eaten(meals.len() as i64, day, hour, title, items, fat));
        }
    }
    meals
}

/// `came` are hours since the start.
pub(super) fn find(meals: Vec<Eaten>, came: impl IntoIterator<Item = usize>) -> Patterns {
    let start = START.at(0, 0, 0, 0);
    let hours: BTreeSet<_> = came.into_iter().collect();
    let came = hours.iter().map(|hour| start + (*hour as i64).hours());
    let troubles = Troubles::new(came.zip(1..).collect());
    let mut all = Meals::default();
    let mut last = START;
    let mut count: BTreeSet<_> = (1..=hours.len() as i64).collect();
    for meal in meals {
        let trouble = troubles.of(&meal);
        count.extend(meal.trouble);
        last = meal.when.date();
        all.add(meal, trouble);
    }
    show(all, START, last, count.len(), LIMIT)
}

pub(super) fn listed(patterns: &Patterns) -> Vec<&str> {
    let all = patterns.meals.iter().chain(&patterns.items);
    let mut names: Vec<_> = all.map(|named| named.name.as_str()).collect();
    names.extend(patterns.flags.iter().map(|_| "a flag"));
    names.extend(
        patterns
            .fat
            .iter()
            .filter(|fat| fat.stands_out)
            .map(|_| "fat"),
    );
    names
}

#[test]
fn chance_accuses_nothing() {
    for count in [3, 5, 8, 12, 20] {
        for at_a_meal in [false, true] {
            let blamed = (1..=100).filter(|seed| {
                let mut dice = Dice::new(seed * 31 + count);
                let mut meals = diary(&mut dice, 90, 0.1);
                let mut came = Vec::new();
                for id in 0..count {
                    if at_a_meal {
                        let meal = dice.below(meals.len());
                        meals[meal].trouble = Some(-1 - id as i64);
                    } else {
                        came.push(dice.below(90) * 24 + 9 + dice.below(14));
                    }
                }
                !listed(&find(meals, came)).is_empty()
            });
            let blamed = blamed.count();
            assert!(
                blamed <= 5,
                "{count} troubles, at a meal {at_a_meal}: {blamed} %"
            );
        }
    }
}

/// How many of 100 diaries blame something when `foods` dinners and lunches at
/// a time are cooked for three days each and eaten in turn, and troubles come in the
/// evening on `row` days in a row, four times, for no reason.
fn blamed_in_rows(foods: usize, row: usize) -> usize {
    let blames = |seed: &u64| {
        let mut dice = Dice::new(seed * 17 + (foods * 10 + row) as u64);
        let (mut meals, mut cooked) = (Vec::new(), Vec::new());
        for day in 0..90_usize {
            if day % (3 * foods) == 0 {
                cooked = (0..foods)
                    .map(|_| (dice.below(15), dice.below(10)))
                    .collect();
            }
            let (lunch, dinner) = cooked[day % foods];
            let letter = |n: usize| char::from(b'a' + n as u8);
            let lunch = format!("{}{}", LUNCHES[lunch % 10], letter(lunch));
            let dinner = format!("{}{}", DINNERS[dinner % 6], letter(dinner));
            for (hour, title, side, fat) in [
                (7, "Snídaně", "rohlík", 3.0),
                (12, &lunch, SIDES[dice.below(5)], 5.0 + lunch.len() as f64),
                (18, &dinner, "chléb", 5.0 + 2.0 * dinner.len() as f64),
            ] {
                let id = meals.len() as i64;
                meals.push(eaten(id, day as i32, hour, title, &[title, side], fat));
            }
        }
        let first = |dice: &mut Dice| dice.below(90 - row);
        let firsts: Vec<_> = (0..4).map(|_| first(&mut dice)).collect();
        let came = firsts
            .iter()
            .flat_map(|first| (0..row).map(move |n| (first + n) * 24 + 21));
        !listed(&find(meals, came)).is_empty()
    };
    (1..=100).filter(blames).count()
}

#[test]
fn troubles_and_leftovers_in_rows_accuse_nothing() {
    for foods in [1, 2, 3] {
        for row in [1, 3, 6] {
            let blamed = blamed_in_rows(foods, row);
            assert!(blamed <= 5, "{foods} foods in turn, {row} days: {blamed} %");
        }
    }
}

/// How many times a trouble has to follow the cheese until it is named in
/// nine diaries of ten. `sure` is how often one follows it, and `other` on how
/// many days one comes for no reason.
fn needed(sure: f64, other: f64) -> usize {
    let of_diary = |seed| {
        let mut dice = Dice::new(seed);
        let meals = || diary(&mut Dice::new(seed), 360, 0.1);
        let (mut came, mut after_cheese) = (Vec::new(), 0);
        for (day, dinner) in meals().iter().skip(3).step_by(4).enumerate() {
            if dice.share() < other {
                came.push(day * 24 + 9 + dice.below(14));
            }
            if dinner.title != CHEESE || dice.share() >= sure {
                continue;
            }
            came.push(day * 24 + 21);
            after_cheese += 1;
            let until = (day + 1) * 4;
            let found = find(meals().into_iter().take(until).collect(), came.clone());
            let names = listed(&found);
            let blames_bread = names.contains(&"chléb") || names.contains(&"máslo");
            assert!(!blames_bread, "{names:?}");
            if names.contains(&CHEESE) {
                return after_cheese;
            }
        }
        usize::MAX
    };
    let mut counts: Vec<usize> = (1..=30).map(of_diary).collect();
    counts.sort_unstable();
    counts[counts.len() * 9 / 10 - 1]
}

#[test]
fn the_cheese_is_found_soon_and_never_the_bread() {
    assert!(needed(1.0, 0.0) <= 4);
    assert!(needed(0.6, 0.03) <= 6);
    assert!(needed(0.6, 0.1) <= 8);
}

#[test]
fn what_is_eaten_only_with_the_cheese_goes_with_it() {
    // Tartar sauce with every cheese, chips with it and three times alone.
    let mut meals = Vec::new();
    let mut came = Vec::new();
    for day in 0..60 {
        let (title, items): (_, &[_]) = match day % 20 {
            0 | 7 | 14 => (CHEESE, &[CHEESE, "tatarka", "hranolky"]),
            3 | 9 => ("Hranolky", &["hranolky"]),
            _ => (DINNERS[day as usize % 6], &["chléb"]),
        };
        if title == CHEESE {
            came.push(day as usize * 24 + 20);
        }
        meals.push(eaten(day.into(), day, 18, title, items, 5.0));
    }
    let found = find(meals, came);
    // The sauce would only say the same as the cheese once more.
    assert_eq!(listed(&found), [CHEESE]);
    let expected = Compared {
        count: Count {
            times: 9,
            before: 9,
        },
        others: Count {
            times: 51,
            before: 0,
        },
    };
    assert_eq!(found.meals[0].compared, expected);
}

#[test]
fn unknown_fat_is_not_within_the_limit() {
    let diary = |incomplete: &[(i64, f64)]| {
        // Rich dinners on every fifth day, each before a trouble.
        let mut meals: Vec<_> = (0..40)
            .map(|day| {
                let title = DINNERS[day as usize % 6];
                let fat = if day % 5 == 0 { 30.0 } else { 5.0 };
                eaten(day, day as i32, 18, title, &[title], fat)
            })
            .collect();
        for (day, fat) in incomplete {
            let meal = &mut meals[*day as usize];
            meal.incomplete = true;
            (meal.values.fat, meal.values.fat_high) = (*fat, *fat);
        }
        find(meals, (0..40).step_by(5).map(|day| day * 24 + 20))
    };
    let counts = |patterns: &Patterns| {
        let fat = patterns.fat.as_ref().expect("something to compare");
        (fat.over, fat.within, fat.average_before, fat.average_others)
    };
    let count = |times, before| Count { times, before };
    let averages = (Some(30.0), Some(5.0));
    let complete = diary(&[]);
    let expected = (count(8, 8), count(32, 0), averages.0, averages.1);
    assert_eq!(counts(&complete), expected);
    // Two of the rich ones look lean, and one of the others is not whole.
    let some = diary(&[(0, 2.0), (5, 2.0), (7, 2.0)]);
    let expected = (count(6, 6), count(31, 0), averages.0, averages.1);
    assert_eq!(counts(&some), expected);
    assert_eq!(some.all, count(40, 8), "all else is as before");
    // What is known is already too much.
    let rich = diary(&[(0, 30.0)]);
    assert_eq!(counts(&rich), counts(&complete));
    // The comparison is of those that are known too.
    let group = |diary: &Patterns| diary.fat.as_ref().is_some_and(|fat| fat.stands_out);
    assert!(group(&some) && group(&complete));
}

#[test]
fn fat_is_the_first_to_think_of() {
    // Another rich dinner every time: nothing but the fat repeats.
    let mut meals = Vec::new();
    let mut came = Vec::new();
    for day in 0..40 {
        let rich = day % 8 == 0;
        let title = format!(
            "{} {}",
            LUNCHES[day as usize % 10],
            ["a", "b", "c", "d"][day as usize / 10]
        );
        let fat = if rich { 35.0 } else { 6.0 };
        // In two entries, neither of which is over the limit.
        meals.push(eaten(i64::from(day) * 2, day, 18, &title, &[], fat / 2.5));
        meals.push(eaten(
            i64::from(day) * 2 + 1,
            day,
            19,
            "Příloha",
            &[],
            fat * 0.6,
        ));
        if rich {
            came.push(day as usize * 24 + 22);
        }
    }
    let found = find(meals, came);
    let fat = found.fat.as_ref().expect("the fat");
    assert!(fat.stands_out);
    assert_eq!(
        (fat.over, fat.within),
        (
            Count {
                times: 5,
                before: 5
            },
            Count {
                times: 35,
                before: 0
            },
        )
    );
    assert_eq!(
        (fat.average_before, fat.average_others),
        (Some(35.0), Some(6.0))
    );
    assert_eq!(listed(&found), ["fat"]);
}

#[test]
fn two_troubles_are_too_few() {
    let meals = diary(&mut Dice::new(1), 90, 0.1);
    let cheese = meals.iter().filter(|meal| meal.title == CHEESE);
    let came = cheese.map(|meal| (meal.when.date() - START).get_days() as usize * 24 + 21);
    let came: Vec<_> = came.take(2).collect();
    let found = find(meals, came);
    assert!(listed(&found).is_empty() && found.fat.is_none());
}

#[test]
fn what_was_not_marked_is_not_blamed() {
    // Soup before every second lunch, but it is the roast that was marked.
    let mut meals = Vec::new();
    for day in 0..40 {
        let id = i64::from(day) * 2;
        if day % 2 == 0 {
            meals.push(eaten(id, day, 12, "Vývar", &["vývar"], 2.0));
        }
        let roast = day % 8 == 0;
        let title = if roast { "Pečeně" } else { "Rýže" };
        let mut main = eaten(id + 1, day, 13, title, &[title], 5.0);
        main.trouble = roast.then_some(id + 1);
        meals.push(main);
    }
    let found = find(meals, []);
    assert_eq!(listed(&found), ["Pečeně"]);
}

/// Dinners of `days` days and a trouble at nine after each that `ails`.
fn dinners(
    days: i32,
    dinner: impl Fn(i32) -> (String, f64),
    ails: impl Fn(i32) -> bool,
) -> Patterns {
    let meals = (0..days).map(|day| {
        let (title, fat) = dinner(day);
        eaten(day.into(), day, 18, &title, &[&title, "chléb"], fat)
    });
    let came = (0..days).filter(|day| ails(*day));
    find(meals.collect(), came.map(|day| day as usize * 24 + 21))
}

#[test]
fn food_of_every_other_day_is_found() {
    let every_other = |day: i32| day % 2 == 0;
    let schnitzel = |day: i32| {
        if every_other(day) {
            ("Řízek".to_owned(), 30.0)
        } else {
            (LUNCHES[day as usize / 2 % 8].to_owned(), 6.0)
        }
    };
    for days in [60, 84] {
        let found = dinners(days, schnitzel, every_other);
        assert_eq!(listed(&found), ["Řízek", "fat"], "{days}");
        let half = Count {
            times: days as u32 / 2,
            before: days as u32 / 2,
        };
        let others = Count { before: 0, ..half };
        let compared = Compared {
            count: half,
            others,
        };
        assert_eq!(found.meals[0].compared, compared);
    }
    // Another fatty dinner each time: only the fat repeats.
    let fatty = |day: i32| {
        (
            format!(
                "{} {}",
                LUNCHES[day as usize % 10],
                "a".repeat(day as usize / 10 + 1)
            ),
            schnitzel(day).1,
        )
    };
    assert_eq!(listed(&dinners(60, fatty, every_other)), ["fat"]);
}

#[test]
fn it_is_found_also_among_other_troubles() {
    let found = (1..=50).filter(|seed| {
        let mut dice = Dice::new(*seed);
        let ails: Vec<_> = (0..90)
            .map(|day| dice.share() < if day % 2 == 0 { 0.8 } else { 0.1 })
            .collect();
        let dinner = |day: i32| {
            let rich = day % 2 == 0;
            let name = if rich {
                "Řízek"
            } else {
                DINNERS[day as usize % 6]
            };
            (name.to_owned(), if rich { 30.0 } else { 6.0 })
        };
        let found = dinners(90, dinner, |day| ails[day as usize]);
        listed(&found) == ["Řízek", "fat"]
    });
    assert!(found.count() >= 48);
}

#[test]
fn what_is_eaten_always_is_told_apart() {
    let ails = |day: i32| day % 9 == 0;
    let rich = |_| ("Řízek".to_owned(), 30.0);
    let found = dinners(60, rich, ails);
    assert!(listed(&found).is_empty());
    let names =
        |named: &[Named]| -> Vec<String> { named.iter().map(|one| one.name.clone()).collect() };
    let always = &found.always;
    assert!(always.fat);
    assert_eq!(names(&always.meals), ["Řízek"]);
    // The bread is in no other meal than the schnitzel.
    assert!(always.items.is_empty());
    assert_eq!(
        always.meals[0].compared,
        Compared {
            count: Count {
                times: 60,
                before: 7
            },
            others: Count::default()
        }
    );
    // With enough days without it, it can be compared; the bread still not.
    let often = |day: i32| {
        if day % 10 == 5 {
            ("Ryba".to_owned(), 5.0)
        } else {
            rich(day)
        }
    };
    let found = dinners(60, often, ails);
    assert_eq!(names(&found.always.items), ["chléb"]);
    assert!(!found.always.fat && found.always.meals.is_empty());
    // Two days are enough when the others were all bad.
    let twice = |day: i32| {
        if day == 20 || day == 40 {
            ("Ryba".to_owned(), 5.0)
        } else {
            rich(day)
        }
    };
    let found = dinners(60, twice, |day| day != 20 && day != 40);
    assert_eq!(listed(&found), ["Řízek"]);
    assert_eq!(names(&found.always.items), ["chléb"]);
    // Not for the fat, which needs more proof.
    assert!(found.always.fat);
    // Without troubles there is nothing to ask about.
    let quiet = dinners(60, rich, |day| day < 2);
    assert!(!quiet.always.fat && quiet.always.items.is_empty());
}

#[test]
fn one_trouble_counts_once_for_the_fat() {
    // A fatty lunch and snack before each of two troubles.
    let mut meals = Vec::new();
    for day in 0..60 {
        let fat = if day == 10 || day == 40 { 30.0 } else { 3.0 };
        for (hour, title) in [(12, "Oběd"), (15, "Svačina")] {
            meals.push(eaten(meals.len() as i64, day, hour, title, &[], fat));
        }
    }
    let found = find(meals, [10 * 24 + 17, 40 * 24 + 17, 50 * 24 + 23]);
    assert_eq!(found.troubles, 3);
    let fat = found.fat.expect("the fat");
    let over = Count {
        times: 4,
        before: 4,
    };
    assert_eq!((fat.over, fat.stands_out), (over, false));
}

#[test]
fn snacks_of_two_nights_are_not_one_meal() {
    let meals = [(0, 9.0), (22, 9.0), (23, 1.0)];
    let meals = meals.map(|(hour, fat)| eaten(hour.into(), 0, hour, "Oříšky", &[], fat));
    let found = find(meals.into(), [6, 7, 8]);
    let counts = Count {
        times: 2,
        before: 1,
    };
    assert_eq!(found.all, counts);
    // Over 15 g only together, so there is nothing to say about fat.
    assert!(found.fat.is_none());
}

#[test]
fn an_ingredient_of_other_meals_too_is_told_with_the_dish() {
    // Mayonnaise in a salad and in a sandwich, trouble after both.
    let mut meals = Vec::new();
    let mut came = Vec::new();
    for day in 0..60 {
        let (title, items): (_, &[_]) = match day % 10 {
            0 => ("Salát", &["majonéza", "brambory"]),
            5 => ("Sendvič", &["majonéza", "toast"]),
            _ => (DINNERS[day as usize % 6], &["chléb"]),
        };
        if day % 5 == 0 {
            came.push(day as usize * 24 + 20);
        }
        meals.push(eaten(day.into(), day, 18, title, items, 5.0));
    }
    let found = find(meals, came);
    let mut names = listed(&found);
    names.sort();
    assert_eq!(names, ["Salát", "Sendvič", "majonéza"]);
    assert_eq!(found.items[0].compared.count.times, 12);
}
