//! Reads the answer of the model. A schema guarantees its shape at best, and
//! a photo may try to talk the model into anything, so nothing is trusted.

use serde::Deserialize;

use crate::estimate::{
    Confidence, DishEstimate, Estimate, Failure, Label, MAX_ANSWER_CHARS, MAX_DISHES,
    MAX_TITLE_CHARS, MealEstimate, Question, Task,
};
use crate::nutrition::{Flags, Item, MAX_ITEMS, MAX_NAME_CHARS, RawValues};
use crate::text::tidy_within;

const MAX_QUESTION_CHARS: usize = 160;
const MAX_TIP_CHARS: usize = 160;
/// Texts are cut to their limits, but one this long is not an answer.
const ABSURD_CHARS: usize = 2000;

#[derive(Deserialize)]
struct RawMeal {
    title: String,
    items: Vec<RawItem>,
    #[serde(default)]
    flags: Flags,
    confidence: Confidence,
    question: Option<RawQuestion>,
    label: Option<RawLabel>,
}

#[derive(Deserialize)]
struct RawDishes {
    dishes: Vec<RawDish>,
}

#[derive(Deserialize)]
struct RawDish {
    title: String,
    items: Vec<RawItem>,
    #[serde(default)]
    flags: Flags,
    tip: Option<String>,
    typical: bool,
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

pub fn read(task: Task, answer: &str) -> Result<Estimate, Failure> {
    let estimate = match task {
        Task::Meal => serde_json::from_str(answer)
            .map_err(|_| "not the agreed JSON")
            .and_then(meal)
            .map(Estimate::Meal),
        Task::Dishes => serde_json::from_str(answer)
            .map_err(|_| "not the agreed JSON")
            .and_then(dishes)
            .map(Estimate::Dishes),
    };
    let estimate = estimate.map_err(|why| {
        // Only our own words: what the model said is private.
        tracing::warn!(why, "an estimate was refused");
        Failure::Unusable
    })?;
    let empty = match &estimate {
        Estimate::Meal(meal) => meal.items.is_empty(),
        Estimate::Dishes(dishes) => dishes.is_empty(),
    };
    if empty {
        Err(Failure::NoFood)
    } else {
        Ok(estimate)
    }
}

type Checked<T> = Result<T, &'static str>;

fn meal(raw: RawMeal) -> Checked<MealEstimate> {
    let items = items(&raw.items)?;
    Ok(MealEstimate {
        title: title(&raw.title, &items)?,
        items,
        flags: raw.flags,
        confidence: raw.confidence,
        question: raw.question.map(question).transpose()?.flatten(),
        label: raw.label.map(|label| read_label(&label)).transpose()?,
    })
}

fn dishes(raw: RawDishes) -> Checked<Vec<DishEstimate>> {
    if raw.dishes.len() > MAX_DISHES {
        return Err("too many dishes");
    }
    let dishes = raw.dishes.into_iter().map(|raw| {
        let items = items(&raw.items)?;
        if items.is_empty() {
            return Err("a dish without items");
        }
        let tip = short(raw.tip.as_deref().unwrap_or_default(), MAX_TIP_CHARS)?;
        Ok(DishEstimate {
            title: title(&raw.title, &items)?,
            items,
            flags: raw.flags,
            tip: Some(tip).filter(|tip| !tip.is_empty()),
            typical: raw.typical,
        })
    });
    dishes.collect()
}

fn items(raw: &[RawItem]) -> Checked<Vec<Item>> {
    if raw.len() > MAX_ITEMS {
        return Err("too many items");
    }
    raw.iter()
        .map(|item| {
            let name = short(&item.name, MAX_NAME_CHARS)?;
            // The upper fat may be higher than the weight only by mistake.
            let values = RawValues {
                fat_high: item.values.fat_high.map(|fat| fat.min(item.grams)),
                ..item.values
            };
            if !energy_fits(&values, item.grams) {
                return Err("energy does not fit the nutrients");
            }
            Item::checked(&name, item.grams, &values).map_err(|_| "impossible values")
        })
        .collect()
}

/// Roughly: labels round, fibre counts differently, and alcohol has energy
/// of its own.
fn energy_fits(values: &RawValues, grams: f64) -> bool {
    let nutrients = values.protein * 4.0 + values.carbs * 4.0 + values.fat * 9.0;
    let alcohol = (grams * 3.0).min(600.0);
    let high = nutrients * 1.4 + 50.0 + alcohol;
    let low = nutrients * 0.6 - 50.0;
    (low..=high).contains(&values.kcal)
}

/// At most two or three options make sense; without them it is no question.
fn question(raw: RawQuestion) -> Checked<Option<Question>> {
    let text = short(&raw.text, MAX_QUESTION_CHARS)?;
    let options = raw
        .options
        .iter()
        .take(3)
        .map(|option| short(option, MAX_ANSWER_CHARS))
        .filter(|option| !option.as_ref().is_ok_and(String::is_empty))
        .collect::<Checked<Vec<_>>>()?;
    Ok((!text.is_empty() && options.len() >= 2).then_some(Question { text, options }))
}

fn read_label(raw: &RawLabel) -> Checked<Label> {
    if !energy_fits(&raw.per_100, 100.0) {
        return Err("energy does not fit the nutrients of a label");
    }
    let name = short(&raw.name, MAX_NAME_CHARS)?;
    let item = Item::checked(&name, 100.0, &raw.per_100).map_err(|_| "impossible label")?;
    Ok(Label {
        name: item.name,
        per_100: item.values,
    })
}

fn title(title: &str, items: &[Item]) -> Checked<String> {
    let title = short(title, MAX_TITLE_CHARS)?;
    Ok(match items.first() {
        Some(first) if title.is_empty() => first.name.clone(),
        _ => title,
    })
}

fn short(text: &str, limit: usize) -> Checked<String> {
    if text.len() > ABSURD_CHARS {
        return Err("a text is too long");
    }
    Ok(tidy_within(text, limit))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::nutrition::Flag;

    fn soup() -> Value {
        json!({
            "name": "polévka", "grams": 300, "kcal": 150, "protein": 6, "carbs": 15,
            "fat": 7, "fat_high": 11, "fiber": 2,
        })
    }

    fn meal_of(items: Value) -> Value {
        json!({
            "title": "Bramborová polévka", "items": items, "flags": ["cream"],
            "confidence": "medium", "question": null, "label": null,
        })
    }

    fn read_meal(answer: &Value) -> Result<MealEstimate, Failure> {
        match read(Task::Meal, &answer.to_string())? {
            Estimate::Meal(meal) => Ok(meal),
            Estimate::Dishes(_) => panic!("dishes instead of a meal"),
        }
    }

    #[test]
    fn reads_a_meal() {
        let meal = read_meal(&meal_of(json!([soup()]))).expect("a meal");
        assert_eq!(meal.title, "Bramborová polévka");
        assert_eq!(meal.items[0].values.fat_high, 11.0);
        assert_eq!(meal.flags, Flags::from([Flag::Cream]));
    }

    #[test]
    fn impossible_items_are_refused() {
        for (field, value) in [
            ("grams", json!(-1)),
            ("grams", json!(0)),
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
            let mut item = soup();
            item[field] = value.clone();
            let answer = meal_of(json!([item]));
            assert_eq!(
                read_meal(&answer),
                Err(Failure::Unusable),
                "{field} {value}"
            );
        }
    }

    #[test]
    fn sizes_are_limited() {
        let answer = meal_of(json!(vec![soup(); 31]));
        assert_eq!(read_meal(&answer), Err(Failure::Unusable));
        let mut answer = meal_of(json!([soup()]));
        answer["title"] = json!(format!("Polévka\n\u{7}{}", "a".repeat(300)));
        let meal = read_meal(&answer).expect("a meal");
        assert_eq!(meal.title.chars().count(), MAX_TITLE_CHARS);
        assert!(!meal.title.contains(char::is_control));
        answer["flags"] = json!(["poison"]);
        assert_eq!(read_meal(&answer), Err(Failure::Unusable));
    }

    #[test]
    fn nothing_to_eat_is_not_an_estimate() {
        assert_eq!(read_meal(&meal_of(json!([]))), Err(Failure::NoFood));
        assert_eq!(read(Task::Meal, ""), Err(Failure::Unusable));
        assert_eq!(read(Task::Dishes, r#"{"dishes":[]}"#), Err(Failure::NoFood));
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
        assert_eq!(question.options, ["ano", "ne"]);
        answer["question"] = json!({ "text": "Je tam smetana?", "options": ["ano"] });
        assert_eq!(read_meal(&answer).expect("a meal").question, None);
    }

    #[test]
    fn alcohol_has_energy_without_nutrients() {
        let wine = json!({
            "name": "víno", "grams": 200, "kcal": 165, "protein": 0, "carbs": 5,
            "fat": 0, "fat_high": 0, "fiber": 0,
        });
        assert!(read_meal(&meal_of(json!([wine]))).is_ok());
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
        answer["label"]["per_100"]["fat"] = json!(150);
        assert_eq!(read_meal(&answer), Err(Failure::Unusable));
    }

    #[test]
    fn a_menu_has_a_limited_number_of_whole_dishes() {
        let dish = |items: Value| json!({ "title": "Svíčková", "items": items, "tip": "", "typical": true });
        let menu = |dishes: Vec<Value>| json!({ "dishes": dishes }).to_string();
        let good = read(Task::Dishes, &menu(vec![dish(json!([soup()])); 20]));
        let Ok(Estimate::Dishes(dishes)) = good else {
            panic!("{good:?}");
        };
        assert_eq!((dishes.len(), dishes[0].tip.as_ref()), (20, None));
        for bad in [vec![dish(json!([soup()])); 21], vec![dish(json!([]))]] {
            assert_eq!(read(Task::Dishes, &menu(bad)), Err(Failure::Unusable));
        }
    }
}
