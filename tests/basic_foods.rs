//! The list of basic foods as it stands in the repository: can food have these
//! values, and do the pages have the same ones? How the list is made and how
//! to change it: docs/zakladni-potraviny.md.

use std::collections::{HashMap, HashSet};

const LIST: &str = include_str!("../tools/basic-foods/list.tsv");
const PAGES: &str = include_str!("../web/js/basic-foods-list.js");

/// Rows of the list by the names of its columns.
fn foods() -> Vec<HashMap<&'static str, &'static str>> {
    let mut lines = LIST.lines();
    let columns: Vec<_> = lines.next().expect("a line of names").split('\t').collect();
    lines
        .map(|line| {
            let cells: Vec<_> = line.split('\t').collect();
            assert_eq!(cells.len(), columns.len(), "{line}");
            columns.iter().copied().zip(cells).collect()
        })
        .collect()
}

fn number(food: &HashMap<&str, &str>, name: &str) -> f64 {
    food[name]
        .parse()
        .unwrap_or_else(|_| panic!("{}: {name} is {:?}", food["name"], food[name]))
}

#[test]
fn there_are_enough_foods_and_each_has_its_own_name() {
    let foods = foods();
    assert!(foods.len() >= 600, "only {}", foods.len());
    let names: HashSet<_> = foods
        .iter()
        .map(|food| food["name"].to_lowercase())
        .collect();
    assert_eq!(names.len(), foods.len());
}

#[test]
fn hundred_grams_can_have_these_values() {
    for food in foods() {
        let name = food["name"];
        let [kcal, protein, carbs, fat, high, fiber] =
            ["kcal", "protein", "carbs", "fat", "fat_high", "fiber"]
                .map(|value| number(&food, value));
        assert!(
            [kcal, protein, carbs, fat, fiber]
                .iter()
                .all(|value| *value >= 0.0),
            "{name}"
        );
        assert!(protein + carbs + fat <= 101.0, "{name}: more than 100 g");
        assert!((fat..=100.0).contains(&high), "{name}: the upper fat");
        if !food["saturated"].is_empty() {
            assert!(
                number(&food, "saturated") <= fat + 0.11,
                "{name}: saturated fat"
            );
            // Not even coconut has so much; without any other it is a mistake.
            assert!(
                fat < 1.0 || number(&food, "saturated") < 0.92 * fat,
                "{name}: nothing but saturated fat"
            );
        }
        // At home it is cooked in salted water, so that would be too little.
        let says = |words: &[&str]| words.iter().any(|words| food["usda"].contains(words));
        let is_unsalted = food["kind"] == "usda"
            && says(&["cooked", "boiled"])
            && says(&["without salt", "without added salt"]);
        let is_ready = food["usda"] == "Edamame, frozen, prepared";
        assert!(
            !(is_unsalted || is_ready) || food["salt"].is_empty(),
            "{name}: salt"
        );
        for (part, whole) in [("sugars", carbs), ("salt", 100.0)] {
            if !food[part].is_empty() {
                assert!(
                    (0.0..=whole).contains(&number(&food, part)),
                    "{name}: {part}"
                );
            }
        }
        let counted = 4.0 * (protein + carbs) + 9.0 * fat + 2.0 * fiber;
        let fits = (counted - kcal).abs() <= f64::max(kcal * 0.15, 6.0);
        assert!(
            fits || !food["reason"].is_empty(),
            "{name}: {kcal} kcal, counted {counted}"
        );
    }
}

#[test]
fn each_food_says_where_it_is_from() {
    for food in foods() {
        let name = food["name"];
        assert!(
            (1.0..=500.0).contains(&number(&food, "grams")),
            "{name}: the usual portion"
        );
        assert!(
            food["source"].starts_with("USDA FoodData Central, ")
                && food["source"].ends_with("CC0 1.0"),
            "{name}"
        );
        let is_row = |text: &str| text.parse::<u32>().is_ok();
        match food["kind"] {
            "usda" => assert!(is_row(food["rows"]), "{name}"),
            "odhad" => {
                let parts = food["rows"].split(' ');
                assert!(
                    parts
                        .filter_map(|part| part.split_once(':'))
                        .all(|(row, _)| is_row(row)),
                    "{name}"
                );
                assert!(number(&food, "weight") > 0.0, "{name}");
            }
            other => panic!("{name}: {other}"),
        }
    }
}

#[test]
fn flags_are_known_only_where_they_are_clear() {
    let foods = foods();
    let flags_of = |name: &str| {
        let found = foods.iter().find(|food| food["name"] == name);
        found.unwrap_or_else(|| panic!("no {name}"))["flags"]
    };
    for clear in ["Jablko", "Rýže vařená", "Brambory vařené", "Rohlík"] {
        assert_eq!(flags_of(clear), "none", "{clear}");
    }
    for fried in ["Hranolky smažené", "Smažená rýže bez masa"] {
        assert_eq!(flags_of(fried), "fried", "{fried}");
    }
    // It depends on the pan, or on the person.
    for unclear in ["Vejce sázené", "Hovězí guláš", "Česnek", "Losos pečený"] {
        assert_eq!(flags_of(unclear), "", "{unclear}");
    }
    for food in &foods {
        if food["name"].to_lowercase().contains("smažen") {
            assert!(food["flags"].contains("fried"), "{}", food["name"]);
        }
    }
}

/// The letters by which the pages know the flags.
fn letters(flags: &str) -> String {
    let letter = |flag| match flag {
        "none" => '-',
        "fried" => 'f',
        "fatty_meat" => 'm',
        "cream" => 'c',
        "alcohol" => 'a',
        "spicy" => 's',
        "bloating" => 'b',
        other => panic!("{other}"),
    };
    flags.split_whitespace().map(letter).collect()
}

#[test]
fn the_pages_have_the_same_values() {
    let (_, list) = PAGES.split_once('`').expect("the list");
    let (list, _) = list.split_once('`').expect("its end");
    let lines: Vec<_> = list.lines().collect();
    let foods = foods();
    assert_eq!(lines.len(), foods.len());
    for (line, food) in lines.iter().zip(foods) {
        let cells: Vec<_> = line.split('|').collect();
        assert_eq!(cells.len(), 14, "{line}");
        assert_eq!(cells[..2], [food["name"], food["others"]]);
        let upper = if cells[7].is_empty() {
            cells[6]
        } else {
            cells[7]
        };
        let shown = [
            cells[2], cells[3], cells[4], cells[5], cells[6], upper, cells[8],
        ];
        let names = [
            "grams", "kcal", "protein", "carbs", "fat", "fat_high", "fiber",
        ];
        for (value, column) in shown.into_iter().zip(names) {
            assert_eq!(
                value.parse::<f64>().ok(),
                Some(number(&food, column)),
                "{line}: {column}"
            );
        }
        // Unknown is empty here as well as there, never a zero.
        for (value, column) in cells[9..12].iter().zip(["saturated", "sugars", "salt"]) {
            let value = value.parse::<f64>().ok();
            assert_eq!(value, food[column].parse().ok(), "{line}: {column}");
        }
        assert_eq!(cells[12], letters(food["flags"]), "{line}");
        assert_eq!(cells[13] == "o", food["kind"] == "odhad", "{line}");
    }
}
