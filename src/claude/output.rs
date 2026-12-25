//! Reads the answer of the model. A schema guarantees its shape at best, and
//! a photo may try to talk the model into anything, so nothing is trusted.
//! The answer was paid for, though: what is wrong is left out, and the
//! estimate is refused only when nothing usable is left.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::estimate::{
    Amendment, Confidence, DishEstimate, Estimate, Failure, Label, MAX_ANSWER_CHARS, MAX_DISHES,
    MAX_TITLE_CHARS, MealEstimate, Question, RecipeEstimate, Task,
};
use crate::evident;
use crate::nutrition::{Flags, Item, MAX_GRAMS, MAX_ITEMS, MAX_NAME_CHARS, RawValues, Unit};
use crate::product::{Declared, Nutrients, Product};
use crate::recipe::Yield;
use crate::text::{tidy, tidy_within};
use crate::unknown::Unknown;

const MAX_QUESTION_CHARS: usize = 160;
const MAX_TIP_CHARS: usize = 160;
/// Texts are cut to their limits, but one this long is not an answer.
const ABSURD_CHARS: usize = 2000;
/// For an ingredient that cannot be used and does not even say what it is.
const NAMELESS: &str = "nečitelná surovina";

#[derive(Deserialize)]
struct RawMeal {
    #[serde(default, deserialize_with = "or_nothing")]
    title: Option<String>,
    items: Vec<Value>,
    #[serde(default)]
    flags: Value,
    #[serde(default, deserialize_with = "or_nothing")]
    confidence: Option<Confidence>,
    #[serde(default, deserialize_with = "or_nothing")]
    question: Option<RawQuestion>,
    #[serde(default, deserialize_with = "or_nothing")]
    label: Option<RawLabel>,
}

#[derive(Deserialize)]
struct RawDishes {
    dishes: Vec<Value>,
}

#[derive(Deserialize)]
struct RawDish {
    #[serde(default, deserialize_with = "or_nothing")]
    title: Option<String>,
    items: Vec<Value>,
    #[serde(default)]
    flags: Value,
    #[serde(default, deserialize_with = "or_nothing")]
    tip: Option<String>,
    #[serde(default, deserialize_with = "or_nothing")]
    typical: Option<bool>,
}

#[derive(Deserialize)]
struct RawRecipe {
    #[serde(default, deserialize_with = "or_nothing")]
    title: Option<String>,
    items: Vec<Value>,
    #[serde(default)]
    flags: Value,
    #[serde(default)]
    unknown: Vec<Value>,
    #[serde(default, deserialize_with = "or_nothing")]
    portions: Option<f64>,
    #[serde(default, deserialize_with = "or_nothing")]
    cooked_grams: Option<f64>,
    #[serde(default, deserialize_with = "or_nothing")]
    confidence: Option<Confidence>,
}

#[derive(Deserialize)]
struct RawItem {
    name: String,
    grams: f64,
    #[serde(flatten)]
    values: RawValues,
}

#[derive(Deserialize)]
struct RawQuestion {
    text: String,
    options: Vec<String>,
}

#[derive(Deserialize)]
struct RawLabel {
    name: String,
    per_100: RawValues,
}

#[derive(Deserialize)]
struct RawTable {
    label: Option<RawColumn>,
}

/// One column of a nutrition table.
#[derive(Deserialize)]
struct RawColumn {
    name: Option<String>,
    /// What the values are of.
    amount: Option<f64>,
    unit: Unit,
    /// The size and the energy of the column of a portion, to notice when that
    /// one was copied as if it was of 100.
    portion: Option<f64>,
    portion_kcal: Option<f64>,
    #[serde(default)]
    prepared: bool,
    kj: Option<f64>,
    kcal: Option<f64>,
    fat: Option<f64>,
    saturated_fat: Option<f64>,
    carbs: Option<f64>,
    sugars: Option<f64>,
    fiber: Option<f64>,
    protein: Option<f64>,
    salt: Option<f64>,
}

/// Something of another shape counts as missing.
fn or_nothing<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    source: D,
) -> Result<Option<T>, D::Error> {
    let value = Value::deserialize(source)?;
    Ok(serde_json::from_value(value).ok())
}

/// `diet` says whether the flags were asked for.
pub fn read(task: Task, diet: bool, answer: &str) -> Result<Estimate, Failure> {
    match task {
        Task::Meal => {
            let raw: RawMeal = serde_json::from_str(answer).map_err(|_| other_shape())?;
            let given = !raw.items.is_empty();
            meal(raw, diet)
                .map(Estimate::Meal)
                .ok_or_else(|| nothing(given))
        }
        Task::Recipe => {
            let raw: RawRecipe = serde_json::from_str(answer).map_err(|_| other_shape())?;
            let given = !(raw.items.is_empty() && raw.unknown.is_empty());
            recipe(raw, diet)
                .map(Estimate::Recipe)
                .ok_or_else(|| nothing(given))
        }
        Task::Dishes => {
            let raw: RawDishes = serde_json::from_str(answer).map_err(|_| other_shape())?;
            let given = !raw.dishes.is_empty();
            let dishes: Vec<_> = raw
                .dishes
                .into_iter()
                .filter_map(|raw| dish(raw, diet))
                .take(MAX_DISHES)
                .collect();
            if dishes.is_empty() {
                Err(nothing(given))
            } else {
                Ok(Estimate::Dishes(dishes))
            }
        }
        Task::Label => {
            let raw: RawTable = serde_json::from_str(answer).map_err(|_| other_shape())?;
            let product = raw.label.and_then(table);
            product.map(Estimate::Label).ok_or(Failure::NoLabel)
        }
    }
}

/// Reads the meal as the model corrected it. Nothing may get lost on the way:
/// when an item is unusable, the whole correction is.
pub fn read_corrected(
    amendment: &Amendment,
    diet: bool,
    answer: &str,
) -> Result<Estimate, Failure> {
    let raw: RawMeal = serde_json::from_str(answer).map_err(|_| other_shape())?;
    let items = items(raw.items, &amendment.items).filter(Items::is_whole);
    let Items { items, weighed, .. } = items.ok_or_else(|| nothing(true))?;
    if grows_absurdly(amendment, &items) {
        tracing::warn!("a correction made a meal absurdly big");
        return Err(Failure::Unusable);
    }
    let title = raw.title.and_then(|title| short(&title, MAX_TITLE_CHARS));
    Ok(Estimate::Meal(MealEstimate {
        title: title.unwrap_or_else(|| amendment.title.clone()),
        flags: flags(raw.flags, true).filter(|_| diet),
        confidence: raw
            .confidence
            .filter(|_| weighed)
            .unwrap_or(Confidence::Low),
        question: None,
        label: None,
        items,
    }))
}

/// A whole pizza instead of a piece is eight times as much, and a dinner may
/// be added to a cup of tea. Much more needs a number in the sentence.
fn grows_absurdly(amendment: &Amendment, items: &[Item]) -> bool {
    const TIMES: f64 = 10.0;
    const KCAL: f64 = 1500.0;
    const GRAMS: f64 = 2000.0;
    let sum = |items: &[Item], value: fn(&Item) -> f64| items.iter().map(value).sum::<f64>();
    let grows = |value, more: f64| {
        let (old, new) = (sum(&amendment.items, value), sum(items, value));
        new > old * TIMES && new > old + more
    };
    let numbered = amendment.sentence.contains(|c: char| c.is_ascii_digit());
    !numbered && (grows(|item| item.values.kcal, KCAL) || grows(|item| item.grams, GRAMS))
}

// The logs have only our own words: what the model said is private.

fn other_shape() -> Failure {
    tracing::warn!("an estimate was not the agreed JSON");
    Failure::Unusable
}

/// Nothing usable is left; `given` when there was something at first.
fn nothing(given: bool) -> Failure {
    if given {
        tracing::warn!("an estimate had only impossible values");
        Failure::Unusable
    } else {
        Failure::NoFood
    }
}

fn meal(raw: RawMeal, diet: bool) -> Option<MealEstimate> {
    let read = items(raw.items, &[])?;
    let whole = read.is_whole();
    let Items { items, weighed, .. } = read;
    let certain = whole && weighed;
    Some(MealEstimate {
        title: title(raw.title, &items),
        flags: flags(raw.flags, whole).filter(|_| diet),
        confidence: raw
            .confidence
            .filter(|_| certain)
            .unwrap_or(Confidence::Low),
        question: raw.question.and_then(question),
        label: raw.label.and_then(|label| read_label(&label)),
        items,
    })
}

/// What cannot be used is not lost: its name says that something is missing.
fn recipe(raw: RawRecipe, diet: bool) -> Option<RecipeEstimate> {
    let Items {
        items,
        lost,
        weighed,
    } = items(raw.items, &[])?;
    let named = raw.unknown.into_iter().map(|name| name_of(&name));
    let unknown = Unknown::read(named.chain(lost));
    let whole = unknown.is_empty();
    let portions = raw.portions.map(Yield::checked_portions);
    let cooked = raw.cooked_grams;
    let cooked = cooked.map(|grams| Yield::checked_cooked(grams, &items));
    Some(RecipeEstimate {
        title: title(raw.title, &items),
        flags: flags(raw.flags, whole).filter(|_| diet),
        portions: portions.and_then(Result::ok),
        cooked_grams: cooked.and_then(Result::ok),
        confidence: raw
            .confidence
            .filter(|_| whole && weighed)
            .unwrap_or(Confidence::Low),
        unknown,
        items,
    })
}

/// Of an ingredient, which should be an object or only its name.
fn name_of(raw: &Value) -> String {
    let name = raw.get("name").unwrap_or(raw).as_str();
    let name = name.map(tidy).filter(|name| !name.is_empty());
    name.unwrap_or_else(|| NAMELESS.to_owned())
}

fn dish(raw: Value, diet: bool) -> Option<DishEstimate> {
    let raw: RawDish = serde_json::from_value(raw).ok()?;
    // Without a part of it the dish would look better than it is.
    let items = items(raw.items, &[]).filter(Items::is_whole)?.items;
    Some(DishEstimate {
        title: title(raw.title, &items),
        flags: flags(raw.flags, true).filter(|_| diet),
        tip: raw.tip.and_then(|tip| short(&tip, MAX_TIP_CHARS)),
        typical: raw.typical.unwrap_or(true),
        items,
    })
}

struct Items {
    /// At least one.
    items: Vec<Item>,
    /// Names of what was left out and matters.
    lost: Vec<String>,
    /// Every weight is what the model said.
    weighed: bool,
}

impl Items {
    fn is_whole(&self) -> bool {
        self.lost.is_empty()
    }
}

/// `present` are items that were accepted once, see `kept`.
fn items(raw: Vec<Value>, present: &[Item]) -> Option<Items> {
    let mut lost: Vec<_> = raw.iter().skip(MAX_ITEMS).map(name_of).collect();
    let mut weighed = true;
    let mut items = Vec::new();
    for raw in raw.into_iter().take(MAX_ITEMS) {
        let name = name_of(&raw);
        let mut raw = serde_json::from_value::<RawItem>(raw).ok();
        if let Some(raw) = raw.as_mut().filter(|raw| raw.grams == 0.0) {
            // A pinch of salt.
            if is_nothing(&raw.values) {
                continue;
            }
            // Butter without a weight still has its fat.
            raw.grams = least_grams(&raw.values);
            weighed = false;
        }
        // Nobody misses them, and the rest of the item is not in doubt.
        let raw = raw.map(|raw| RawItem {
            values: raw.values.with_possible_details(raw.grams),
            ..raw
        });
        let read = |raw: RawItem| kept(&raw, present).or_else(|| item(&raw));
        match raw.and_then(read) {
            Some(item) => items.push(item),
            None => lost.push(name),
        }
    }
    (!items.is_empty()).then_some(Items {
        items,
        lost,
        weighed,
    })
}

/// Sizes, so that a mistake with a minus does not look like nothing.
fn nutrients(values: &RawValues) -> f64 {
    let fat = values.fat.abs().max(values.fat_high.unwrap_or(0.0).abs());
    values.protein.abs() + values.carbs.abs() + fat + values.fiber.abs()
}

fn is_nothing(values: &RawValues) -> bool {
    nutrients(values) <= 0.5 && values.kcal.abs() <= 5.0
}

/// The least that food with these values can weigh.
fn least_grams(values: &RawValues) -> f64 {
    nutrients(values).max(values.kcal / 9.0)
}

/// An item that is there already, or another amount of it. The user may have
/// given it energy that does not fit its nutrients.
fn kept(raw: &RawItem, present: &[Item]) -> Option<Item> {
    let name = tidy(&raw.name);
    let read = Item::checked(&name, raw.grams, &raw.values).ok()?;
    let is_there = |item: &Item| item.name == name && read.is_same_food_as(item);
    present.iter().any(is_there).then_some(read)
}

fn item(raw: &RawItem) -> Option<Item> {
    let name = short(&raw.name, MAX_NAME_CHARS)?;
    // The upper fat may be higher than the weight only by mistake.
    let values = RawValues {
        fat_high: raw.values.fat_high.map(|fat| fat.min(raw.grams)),
        ..raw.values
    };
    if !energy_fits(&values, raw.grams) {
        return None;
    }
    Item::checked(&name, raw.grams, &values).ok()
}

/// Flags that are all known. An estimate that lost something can show that a
/// flag applies, but not that none does.
fn flags(raw: Value, whole: bool) -> Option<Flags> {
    let words: Vec<Value> = serde_json::from_value(raw).ok()?;
    let count = words.len();
    let known: Vec<_> = words
        .into_iter()
        .filter_map(|word| serde_json::from_value(word).ok())
        .collect();
    let complete = whole && known.len() == count;
    let flags = Flags::from_iter(known);
    (complete || !flags.is_empty()).then_some(flags)
}

/// Roughly: labels round, fibre counts differently, sweeteners such as
/// erythritol are carbohydrates without energy, and spirits have up to 3 kcal
/// in a gram without any nutrients.
fn energy_fits(values: &RawValues, grams: f64) -> bool {
    let certain = values.protein * 4.0 + values.fat * 9.0;
    let nutrients = certain + values.carbs * 4.0;
    let high = nutrients * 1.4 + 50.0 + grams * 3.0;
    let low = certain * 0.6 - 50.0;
    (low..=high).contains(&values.kcal)
}

/// At most two or three options make sense; without them it is no question.
fn question(raw: RawQuestion) -> Option<Question> {
    let text = short(&raw.text, MAX_QUESTION_CHARS)?;
    let options: Vec<_> = raw
        .options
        .iter()
        .filter_map(|option| short(option, MAX_ANSWER_CHARS))
        .take(3)
        .collect();
    (options.len() >= 2).then_some(Question { text, options })
}

fn read_label(raw: &RawLabel) -> Option<Label> {
    if !energy_fits(&raw.per_100, 100.0) {
        return None;
    }
    let name = short(&raw.name, MAX_NAME_CHARS)?;
    let per_100 = raw.per_100.with_possible_details(100.0);
    let item = Item::checked(&name, 100.0, &per_100).ok()?;
    Some(Label {
        name: item.name,
        per_100: item.values,
    })
}

/// The size of the portion whose energy the column of 100 has too: one of them
/// was copied in place of the other.
fn mistaken_portion(raw: &RawColumn) -> Option<f64> {
    let is_same = |kcal: &f64| *kcal > 0.0 && raw.portion_kcal == Some(*kcal);
    raw.kcal
        .filter(|_| raw.amount == Some(100.0))
        .filter(is_same)?;
    let is_other = |size: &f64| (1.0..=MAX_GRAMS).contains(size) && !(90.0..=110.0).contains(size);
    raw.portion.filter(is_other)
}

/// A product as its table describes it, checked as every other product is.
/// `None` when nothing of the table is left.
fn table(raw: RawColumn) -> Option<Product> {
    let amount = raw.amount.filter(|size| (1.0..=MAX_GRAMS).contains(size))?;
    let in_100 = |value: Option<f64>| value.map(|value| value * 100.0 / amount);
    let same_in_serving = mistaken_portion(&raw);
    let flags = evident::flags(
        raw.name.as_deref().unwrap_or_default(),
        "",
        &[],
        in_100(raw.fat),
        None,
    );
    let product = Product::new(Declared {
        name: raw
            .name
            .and_then(|name| short(&name, MAX_NAME_CHARS))
            .unwrap_or_default(),
        unit: raw.unit,
        per_100: Nutrients {
            kcal: in_100(raw.kcal),
            protein: in_100(raw.protein),
            carbs: in_100(raw.carbs),
            fat: in_100(raw.fat),
            fat_high: None,
            fiber: in_100(raw.fiber),
            saturated_fat: in_100(raw.saturated_fat),
            sugars: in_100(raw.sugars),
            salt: in_100(raw.salt),
        },
        kj: in_100(raw.kj),
        // What cannot be read is null.
        are_zeros_true: true,
        same_in_serving,
        prepared: raw.prepared,
        flags,
        ..Declared::default()
    });
    product.has_values().then_some(product)
}

fn title(title: Option<String>, items: &[Item]) -> String {
    title
        .and_then(|title| short(&title, MAX_TITLE_CHARS))
        .or_else(|| Some(items.first()?.name.clone()))
        .unwrap_or_default()
}

/// A text cut to `limit`, if it says anything.
fn short(text: &str, limit: usize) -> Option<String> {
    let usable = text.len() <= ABSURD_CHARS;
    usable
        .then(|| tidy_within(text, limit))
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::product::{Doubt, Needed};

    use super::*;
    use crate::details::Details;
    use crate::nutrition::Flag;

    fn soup() -> Value {
        json!({
            "name": "polévka", "grams": 300, "kcal": 150, "protein": 6, "carbs": 15,
            "fat": 7, "fat_high": 11, "fiber": 2,
        })
    }

    fn soup_with(field: &str, value: Value) -> Value {
        let mut soup = soup();
        soup[field] = value;
        soup
    }

    fn meal_of(items: Value) -> Value {
        json!({
            "title": "Bramborová polévka", "items": items, "flags": ["cream"],
            "confidence": "medium", "question": null, "label": null,
        })
    }

    fn read_meal(answer: &Value) -> Result<MealEstimate, Failure> {
        match read(Task::Meal, true, &answer.to_string())? {
            Estimate::Meal(meal) => Ok(meal),
            other => panic!("{other:?} instead of a meal"),
        }
    }

    fn read_dishes(dishes: &[Value]) -> Result<Vec<DishEstimate>, Failure> {
        let answer = json!({ "dishes": dishes }).to_string();
        match read(Task::Dishes, true, &answer)? {
            Estimate::Dishes(dishes) => Ok(dishes),
            other => panic!("{other:?} instead of dishes"),
        }
    }

    fn read_recipe(change: Value) -> Result<RecipeEstimate, Failure> {
        let mut answer = json!({
            "title": "Rizoto", "items": [part("rýže", 200.0, 20.0, 1.0)], "flags": [],
            "unknown": [], "portions": 4, "cooked_grams": 600, "confidence": "high",
        });
        for (name, value) in change.as_object().expect("an object") {
            answer[name] = value.clone();
        }
        match read(Task::Recipe, true, &answer.to_string())? {
            Estimate::Recipe(recipe) => Ok(recipe),
            other => panic!("{other:?} instead of a recipe"),
        }
    }

    #[test]
    fn an_ingredient_that_cannot_be_used_is_not_lost() {
        let good = read_recipe(json!({})).expect("a recipe");
        assert_eq!((good.portions, good.cooked_grams), (Some(4), Some(600.0)));
        assert!(good.unknown.is_empty() && good.confidence == Confidence::High);
        assert!(good.flags.is_some());

        let rice = part("rýže", 200.0, 20.0, 1.0);
        let gold = part("zlato", 100.0, 99_999.0, 1.0);
        let salt = part("sůl", 0.0, 0.0, 0.0);
        let items = json!([rice, gold, salt, "chilli olej", { "grams": 5 }]);
        let unknown = json!(["pasta", 7, "Zlato"]);
        let read = read_recipe(json!({ "items": items, "unknown": unknown })).expect("a recipe");
        let names = ["pasta", NAMELESS, "Zlato", "chilli olej"];
        assert_eq!(
            (read.items.len(), read.unknown.names()),
            (1, &names.map(String::from)[..])
        );
        // Without a part of it nobody can say that no flag applies.
        assert_eq!((read.confidence, read.flags), (Confidence::Low, None));

        let many: Vec<_> = (0..33)
            .map(|n| part(&format!("rýže {n}"), 9.0, 9.0, 0.0))
            .collect();
        let read = read_recipe(json!({ "items": many })).expect("a recipe");
        assert_eq!(
            (read.items.len(), read.unknown.names().len()),
            (MAX_ITEMS, 3)
        );
    }

    #[test]
    fn a_recipe_says_only_what_makes_sense() {
        for (change, portions, cooked) in [
            (
                json!({ "portions": null, "cooked_grams": null }),
                None,
                None,
            ),
            (json!({ "portions": 0, "cooked_grams": 0 }), None, None),
            (
                json!({ "portions": 2.5, "cooked_grams": 90_000 }),
                None,
                None,
            ),
            (
                json!({ "portions": "čtyři", "cooked_grams": -5 }),
                None,
                None,
            ),
            // Lighter than what is in it.
            (
                json!({ "portions": 2, "cooked_grams": 1, "items": [part("olej", 50.0, 450.0, 50.0)] }),
                Some(2),
                None,
            ),
        ] {
            let read = read_recipe(change.clone()).expect("a recipe");
            assert_eq!(
                (read.portions, read.cooked_grams),
                (portions, cooked),
                "{change}"
            );
        }
        let nothing = read_recipe(json!({ "items": [] }));
        assert_eq!(nothing, Err(Failure::NoFood));
        let only_unknown = read_recipe(json!({ "items": [], "unknown": ["pasta"] }));
        assert_eq!(only_unknown, Err(Failure::Unusable));
    }

    fn dish_of(items: Value) -> Value {
        json!({ "title": "Svíčková", "items": items, "flags": [], "tip": "", "typical": true })
    }

    #[test]
    fn reads_a_meal() {
        let meal = read_meal(&meal_of(json!([soup()]))).expect("a meal");
        assert_eq!(meal.title, "Bramborová polévka");
        assert_eq!(meal.items[0].values.fat_high, 11.0);
        assert_eq!(meal.flags, Some(Flags::from([Flag::Cream])));
        assert_eq!(meal.confidence, Confidence::Medium);
    }

    #[test]
    fn impossible_items_are_left_out() {
        for (field, value) in [
            ("grams", json!(-1)),
            ("grams", json!(5001)),
            ("grams", json!("300")),
            ("kcal", json!(-5)),
            ("kcal", json!(1e300)),
            ("kcal", json!(1500)),
            ("fat", json!(301)),
            ("fat", json!(200)),
            ("fat_high", json!(-1)),
            ("protein", json!(-0.5)),
            ("name", json!("")),
            ("name", json!("x".repeat(5000))),
        ] {
            let bad = soup_with(field, value.clone());
            let alone = read_meal(&meal_of(json!([bad])));
            assert_eq!(alone, Err(Failure::Unusable), "{field} {value}");

            let mut answer = meal_of(json!([bad, soup()]));
            answer["flags"] = json!([]);
            let meal = read_meal(&answer).expect("the rest");
            assert_eq!(meal.items.len(), 1);
            // Something is missing, so nobody may rely on it.
            assert_eq!((meal.confidence, meal.flags), (Confidence::Low, None));
        }
    }

    #[test]
    fn weightless_items_are_left_out_quietly() {
        let salt = json!({
            "name": "sůl", "grams": 0, "kcal": 0, "protein": 0, "carbs": 0, "fat": 0,
            "fat_high": 0, "fiber": 0,
        });
        let meal = read_meal(&meal_of(json!([soup(), salt]))).expect("a meal");
        assert_eq!((meal.items.len(), meal.confidence), (1, Confidence::Medium));
        let dishes = read_dishes(&[dish_of(json!([soup(), salt]))]).expect("a dish");
        assert_eq!(dishes[0].items.len(), 1);
    }

    #[test]
    fn sizes_are_limited() {
        let answer = meal_of(json!(vec![soup(); 500]));
        let meal = read_meal(&answer).expect("a meal");
        assert_eq!(
            (meal.items.len(), meal.confidence),
            (MAX_ITEMS, Confidence::Low)
        );
        let mut answer = meal_of(json!([soup()]));
        answer["title"] = json!(format!("Polévka\n\u{7}{}", "a".repeat(300)));
        let meal = read_meal(&answer).expect("a meal");
        assert_eq!(meal.title.chars().count(), MAX_TITLE_CHARS);
        assert!(!meal.title.contains(char::is_control));
    }

    #[test]
    fn wrong_details_do_not_spoil_a_meal() {
        for (field, wrong) in [
            ("title", json!(null)),
            ("title", json!("x".repeat(5000))),
            ("confidence", json!("certain")),
            ("question", json!("Smetana?")),
            ("question", json!({ "text": 1 })),
            ("label", json!({ "name": "Sýr" })),
            ("flags", json!(["poison"])),
            ("flags", json!("fried")),
        ] {
            let mut answer = meal_of(json!([soup()]));
            answer[field] = wrong.clone();
            let meal = read_meal(&answer).expect("a meal");
            assert_eq!(meal.items.len(), 1);
            match field {
                "title" => assert_eq!(meal.title, "polévka"),
                "confidence" => assert_eq!(meal.confidence, Confidence::Low),
                "flags" => assert_eq!(meal.flags, None, "{wrong}"),
                _ => assert_eq!((meal.question, meal.label), (None, None)),
            }
        }
        let mut answer = meal_of(json!([soup()]));
        answer["flags"] = json!(["poison", "fried"]);
        let flags = read_meal(&answer).expect("a meal").flags;
        assert_eq!(flags, Some(Flags::from([Flag::Fried])));
        // Nobody asked for them.
        let answer = answer.to_string();
        let Ok(Estimate::Meal(meal)) = read(Task::Meal, false, &answer) else {
            panic!("no meal");
        };
        assert_eq!(meal.flags, None);
    }

    fn correct(sentence: &str, items: Value) -> Result<MealEstimate, Failure> {
        let item = |name: &str, grams, kcal, fat| {
            let values = RawValues {
                kcal,
                protein: 0.0,
                carbs: 0.0,
                fat,
                fat_high: None,
                fiber: 0.0,
                details: Details::UNKNOWN.into(),
            };
            Item::checked(name, grams, &values).expect("an item")
        };
        let amendment = Amendment {
            sentence: sentence.to_owned(),
            title: "Svačina".to_owned(),
            // Written by hand: energy without nutrients and the other way.
            items: vec![
                item("čokoláda", 50.0, 270.0, 0.0),
                item("máslo", 20.0, 0.0, 16.0),
            ],
            flags: None,
        };
        let answer = json!({ "title": null, "items": items, "confidence": "high" });
        match read_corrected(&amendment, false, &answer.to_string())? {
            Estimate::Meal(meal) => Ok(meal),
            other => panic!("{other:?} instead of a meal"),
        }
    }

    fn part(name: &str, grams: f64, kcal: f64, fat: f64) -> Value {
        json!({ "name": name, "grams": grams, "kcal": kcal, "protein": 0, "carbs": 0,
                "fat": fat, "fat_high": fat, "fiber": 0 })
    }

    #[test]
    fn a_correction_loses_nothing_on_the_way() {
        let (chocolate, butter) = (
            part("čokoláda", 50.0, 270.0, 0.0),
            part("máslo", 20.0, 0.0, 16.0),
        );
        let same = correct("nic", json!([chocolate, butter])).expect("as it was");
        assert_eq!((same.items.len(), same.title.as_str()), (2, "Svačina"));
        let half = part("čokoláda", 25.0, 135.0, 0.0);
        let half = correct("půl", json!([half, butter])).expect("half of it");
        assert_eq!(half.items[0].values.kcal, 135.0);
        // Energy that does not fit is not taken for anything else.
        for wrong in [
            part("chipsy", 50.0, 400.0, 0.0),
            part("čokoláda", 50.0, 400.0, 0.0),
            part("chléb", 50.0, 9999.0, 1.0),
            json!("chléb"),
        ] {
            let read = correct("a k tomu", json!([chocolate, butter, wrong]));
            assert_eq!(read, Err(Failure::Unusable), "{wrong}");
        }
        assert_eq!(correct("nic", json!([])), Err(Failure::Unusable));
        assert!(correct("bez másla", json!([chocolate])).is_ok());
    }

    #[test]
    fn a_correction_grows_beyond_reason_only_with_a_number() {
        let fries = |kcal: f64| json!([part("hranolky", kcal / 3.0, kcal, kcal / 18.0)]);
        assert!(correct("a hranolky", fries(1700.0)).is_ok());
        let much = correct("a hranolky", fries(2800.0));
        assert_eq!(much, Err(Failure::Unusable));
        assert!(correct("12 porcí hranolek", fries(2800.0)).is_ok());
        let water = json!([part("voda", 2500.0, 0.0, 0.0)]);
        assert_eq!(correct("a voda", water), Err(Failure::Unusable));
    }

    #[test]
    fn nothing_to_eat_is_not_an_estimate() {
        assert_eq!(read_meal(&meal_of(json!([]))), Err(Failure::NoFood));
        assert_eq!(read(Task::Meal, true, ""), Err(Failure::Unusable));
        assert_eq!(
            read(Task::Meal, true, r#"{"dishes":[]}"#),
            Err(Failure::Unusable)
        );
        assert_eq!(read_dishes(&[]), Err(Failure::NoFood));
    }

    #[test]
    fn a_question_needs_options() {
        let mut answer = meal_of(json!([soup()]));
        answer["question"] =
            json!({ "text": "Je tam smetana?", "options": ["ano", " ", "ne", "a", "b"] });
        let question = read_meal(&answer)
            .expect("a meal")
            .question
            .expect("a question");
        assert_eq!(question.options, ["ano", "ne", "a"]);
        answer["question"] = json!({ "text": "Je tam smetana?", "options": ["ano"] });
        assert_eq!(read_meal(&answer).expect("a meal").question, None);
    }

    #[test]
    fn energy_may_come_from_alcohol_or_miss_in_sweeteners() {
        for (name, grams, kcal, carbs) in [
            ("víno", 200, 165, 5),
            ("rum", 660, 1540, 0),
            ("erythritol", 100, 0, 100),
        ] {
            let item = json!({
                "name": name, "grams": grams, "kcal": kcal, "protein": 0, "carbs": carbs,
                "fat": 0, "fat_high": 0, "fiber": 0,
            });
            assert!(read_meal(&meal_of(json!([item]))).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_label_is_checked_like_food() {
        let mut answer = meal_of(json!([soup()]));
        answer["label"] = json!({
            "name": "Sušenky",
            "per_100": { "kcal": 480, "protein": 6, "carbs": 65, "fat": 21, "fiber": 3 },
        });
        let label = read_meal(&answer).expect("a meal").label.expect("a label");
        assert_eq!((label.per_100.fat, label.per_100.fat_high), (21.0, 21.0));
        for (field, wrong) in [("fat", 150), ("kcal", 4800)] {
            let mut answer = answer.clone();
            answer["label"]["per_100"][field] = json!(wrong);
            let meal = read_meal(&answer).expect("the meal is fine");
            assert_eq!((meal.items.len(), meal.label), (1, None));
        }
    }

    fn read_table(change: impl FnOnce(&mut Value)) -> Result<Product, Failure> {
        let mut label = json!({
            "name": "Sušenky", "amount": 100, "unit": "g", "prepared": false, "kj": 2000, "kcal": 478,
            "fat": 21, "saturated_fat": 9, "carbs": 65, "sugars": 22, "fiber": 3, "protein": 6,
            "salt": 0.8,
        });
        change(&mut label);
        let answer = json!({ "label": label }).to_string();
        match read(Task::Label, true, &answer)? {
            Estimate::Label(product) => Ok(product),
            _ => panic!("not a label"),
        }
    }

    #[test]
    fn a_table_is_checked_like_a_product() {
        let biscuits = read_table(|_| {}).expect("a table");
        assert_eq!(biscuits.name().as_deref(), Some("Sušenky"));
        assert_eq!(
            (biscuits.per_100.fat, &biscuits.doubts),
            (Some(21.0), &vec![])
        );
        assert_eq!(biscuits.per_100.salt, Some(0.8));
        assert_eq!(biscuits.per_100.saturated_fat, Some(9.0));

        // The column of a portion is of 25 g.
        let portion = read_table(|label| {
            for name in [
                "kj",
                "kcal",
                "fat",
                "saturated_fat",
                "carbs",
                "sugars",
                "fiber",
                "protein",
                "salt",
            ] {
                label[name] = json!(label[name].as_f64().map(|value| value / 4.0));
            }
            label["amount"] = json!(25);
        });
        let portion = portion.expect("a table");
        assert_eq!(portion.per_100.kcal, Some(478.0));
        assert_eq!(portion.per_100.salt, Some(0.8));
        assert_eq!(
            (portion.per_100.fat, &portion.doubts),
            (Some(21.0), &vec![])
        );

        // Nobody is asked whether jam is fried; biscuits may be anything.
        assert_eq!(biscuits.settled_flags(), None);
        let jam = read_table(|label| {
            (label["name"], label["fat"]) = (json!("Džem"), json!(0.1));
            (label["saturated_fat"], label["carbs"]) = (json!(null), json!(60));
            (label["kj"], label["kcal"]) = (json!(null), json!(270));
        });
        let jam = jam.expect("a table");
        assert_eq!(jam.settled_flags(), Some(&Flags::new()), "{:?}", jam.doubts);

        let kj = read_table(|label| label["kcal"] = json!(2000)).expect("a table");
        assert_eq!(
            (kj.per_100.kcal, &kj.doubts),
            (Some(478.0), &vec![Doubt::KjAsKcal])
        );
        let light = read_table(|label| {
            (label["fat"], label["saturated_fat"]) = (json!(1), json!(null));
        });
        let light = light.expect("a table");
        assert_eq!(light.doubts, [Doubt::MoreEnergy]);
        assert!(light.per_100.fat_high > Some(15.0));
        // What cannot be read is unknown, and so is the name.
        let partly = read_table(|label| (label["fat"], label["name"]) = (json!(null), json!(null)));
        let partly = partly.expect("a table");
        assert_eq!((partly.missing(), partly.name()), (vec![Needed::Fat], None));
        // Also when nothing else says that it cannot be zero.
        let unread = read_table(|label| {
            (label["fat"], label["saturated_fat"]) = (json!(null), json!(null));
        });
        assert_eq!(unread.expect("a table").per_100.fat, None);
        let in_kj = read_table(|label| label["kcal"] = json!(null));
        assert_eq!(in_kj.expect("a table").per_100.kcal, Some(478.0));
        let soup = read_table(|label| label["prepared"] = json!(true));
        assert_eq!(soup.expect("a table").doubts, [Doubt::Prepared]);
    }

    #[test]
    fn kj_and_kcal_of_a_table_have_to_be_the_same_energy() {
        let read = |kcal: Value, fat: f64, carbs: Value| {
            let table = read_table(|label| {
                (label["kj"], label["kcal"]) = (json!(1891), kcal);
                (label["fat"], label["saturated_fat"]) = (json!(fat), json!(null));
                (label["carbs"], label["sugars"]) = (carbs, json!(null));
                (label["fiber"], label["protein"]) = (json!(null), json!(7.5));
            });
            let table = table.expect("a table");
            (table.per_100.kcal, table.per_100.fat_high, table.doubts)
        };
        let (two, more) = (Doubt::TwoEnergies, Doubt::MoreEnergy);
        // A fat of 18 read as 9 or 8, with the energy that fits it.
        for (kcal, fat) in [(365, 9.0), (352, 8.0)] {
            let doubted = (Some(452.0), Some(19.3), vec![two, more]);
            assert_eq!(read(json!(kcal), fat, json!(62)), doubted);
        }
        let without = read(json!(152), 18.0, json!(null));
        assert_eq!(without, (Some(452.0), Some(18.0), vec![two]));
        // One energy alone, or two that agree.
        let one = read(json!(null), 8.0, json!(62));
        assert_eq!(one, (Some(452.0), Some(19.3), vec![more]));
        let right = read(json!(452), 18.0, json!(62));
        assert_eq!(right, (Some(452.0), Some(18.0), vec![]));
    }

    #[test]
    fn a_portion_copied_as_a_hundred_is_doubted() {
        // A biscuit of 25 g, with everything in it a quarter.
        let read = |amount: f64, portion: Value, portion_kcal: Value| {
            let table = read_table(|label| {
                (label["amount"], label["kj"], label["kcal"]) =
                    (json!(amount), json!(500), json!(120));
                (label["fat"], label["saturated_fat"]) = (json!(5.3), json!(2.3));
                (label["carbs"], label["sugars"]) = (json!(16), json!(5.5));
                (label["fiber"], label["protein"]) = (json!(0.8), json!(1.5));
                (label["portion"], label["portion_kcal"]) = (portion, portion_kcal);
            });
            let table = table.expect("a table");
            (table.per_100.fat, table.per_100.fat_high, table.doubts)
        };
        let fine = (Some(5.3), Some(5.3), vec![]);
        let mistaken = (Some(5.3), Some(21.2), vec![Doubt::PerServing]);
        assert_eq!(read(100.0, json!(25), json!(120)), mistaken);
        assert_eq!(read(100.0, json!(25), json!(30)), fine);
        // A portion may be of 100 g, and what is not told says nothing.
        assert_eq!(read(100.0, json!(100), json!(120)), fine);
        assert_eq!(read(100.0, json!(null), json!(120)), fine);
        assert_eq!(read(100.0, json!(25), json!(null)), fine);
        // The only column is of a portion, and that was said.
        let portion = read(25.0, json!(25), json!(120));
        assert_eq!(portion, (Some(21.2), Some(21.2), vec![]));
    }

    #[test]
    fn a_table_of_zeros_is_one_of_water() {
        let water = read_table(|label| {
            for name in [
                "kj",
                "kcal",
                "fat",
                "saturated_fat",
                "carbs",
                "sugars",
                "protein",
                "salt",
            ] {
                label[name] = json!(0);
            }
            label["fiber"] = json!(null);
        });
        let water = water.expect("a table");
        assert_eq!((water.missing(), &water.doubts), (vec![], &vec![]));
        let values = water.per_100;
        assert_eq!((values.kcal, values.fat_high), (Some(0.0), Some(0.0)));
    }

    #[test]
    fn a_doubt_about_a_table_speaks_of_no_database() {
        let unclear = read_table(|label| {
            (label["kj"], label["kcal"]) = (json!(null), json!(293));
            (label["protein"], label["carbs"]) = (json!(0.5), json!(17));
            for name in ["saturated_fat", "sugars", "fiber"] {
                label[name] = json!(null);
            }
            label["fat"] = json!(0);
        });
        let unclear = unclear.expect("a table");
        assert_eq!(unclear.doubts, [Doubt::UnclearEnergy]);
        let said = serde_json::to_string(&unclear.doubts_said()).expect("JSON");
        assert!(!said.contains("databáz"), "{said}");
    }

    #[test]
    fn no_table_is_no_label() {
        type Change = fn(&mut Value);
        let cases: [Change; 4] = [
            |label| *label = json!(null),
            |label| label["amount"] = json!(null),
            |label| label["amount"] = json!(0),
            |label| {
                for name in ["kj", "kcal", "fat", "carbs", "protein"] {
                    label[name] = json!(null);
                }
            },
        ];
        for change in cases {
            assert_eq!(read_table(change), Err(Failure::NoLabel));
        }
        assert_eq!(read(Task::Label, true, "[]"), Err(Failure::Unusable));
    }

    #[test]
    fn a_menu_has_a_limited_number_of_whole_dishes() {
        let good = dish_of(json!([soup()]));
        let dishes = read_dishes(&vec![good.clone(); 21]).expect("dishes");
        assert_eq!((dishes.len(), dishes[0].tip.as_ref()), (20, None));

        let empty = dish_of(json!([]));
        let half = dish_of(json!([soup(), soup_with("kcal", json!(-1))]));
        assert_eq!(
            read_dishes(&[empty.clone(), half.clone()]),
            Err(Failure::Unusable)
        );
        let mut menu = vec![good; 19];
        menu.extend([empty, half, json!("Svíčková")]);
        assert_eq!(read_dishes(&menu).expect("dishes").len(), 19);
    }

    #[test]
    fn food_without_a_weight_keeps_its_fat() {
        let butter = json!({
            "name": "máslo", "grams": 0, "kcal": 111, "protein": 0.1, "carbs": 0.1,
            "fat": 11, "fat_high": 12, "fiber": 0,
        });
        let meal = read_meal(&meal_of(json!([soup(), butter]))).expect("a meal");
        let added = &meal.items[1];
        assert_eq!(
            (added.grams, added.values.fat, added.values.fat_high),
            (12.3, 11.0, 12.0)
        );
        assert_eq!(meal.confidence, Confidence::Low);
        // Nothing is lost, so the flags are what the model said.
        assert!(meal.flags.is_some());

        let dish = json!({ "title": "Chléb", "items": [soup(), butter], "flags": [] });
        let dishes = read_dishes(&[dish]).expect("dishes");
        assert_eq!(dishes[0].items.len(), 2);

        // What makes no sense with any weight is not passed over quietly.
        let mut wrong = butter;
        wrong["protein"] = json!(-12);
        let meal = read_meal(&meal_of(json!([soup(), wrong]))).expect("a meal");
        assert_eq!((meal.items.len(), meal.confidence), (1, Confidence::Low));
    }
}
