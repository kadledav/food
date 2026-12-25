//! Searching for products by words, by the service that Open Food Facts has
//! for it: <https://search.openfoodfacts.org/docs>. Only the words go there.

use std::fmt::Write;

use reqwest::header::CONTENT_TYPE;
use serde_json::{Value, json};

use super::pace::Limits;
use super::{ALCOHOL_GRAMS, OpenFoodFacts, Refusal, Turn, group, is, number, tags, unreadable};
use crate::barcode::Barcode;
use crate::nutrition::Unit;
use crate::product::{Declared, Nutrients, Product};
use crate::text::{has_word, letters_and_digits, typed_words};

/// They allow 10 searches a minute from one address, and none while typing.
pub const LIMITS: Limits = Limits {
    of_all: 8,
    of_user: 5,
};

/// More of them find nothing.
const MAX_WORDS: usize = 6;
/// Longer than any word of a package.
const MAX_LETTERS: usize = 30;
/// Of these some are thrown away: they are only like what was typed.
const ASKED: usize = 40;
/// Czech first, then as the package has it.
const LANGUAGES: [&str; 3] = ["cs", "sk", "main"];
const FIELDS: [&str; 9] = [
    "code",
    "product_name",
    "product_name_cs",
    "brands",
    "quantity",
    "product_quantity",
    "product_quantity_unit",
    "categories",
    "nutriments",
];
/// What is sold here comes first, however well the others fit.
const SOLD_HERE: &str = "(countries:\"en:czech-republic\"^50 OR code:*)";

/// What to look for: at least one word, only letters and digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words(Vec<String>);

/// A product that fits the words.
#[derive(Debug)]
pub struct Hit {
    pub code: Barcode,
    pub product: Product,
}

/// The right to search once.
pub struct SearchTurn<'a>(Turn<'a>);

impl Words {
    /// `None` when nothing is worth looking for.
    pub fn typed(text: &str) -> Option<Self> {
        let mut words = typed_words(text, MAX_WORDS);
        words.retain(|word| word.chars().nth(MAX_LETTERS).is_none());
        (!words.is_empty()).then_some(Self(words))
    }

    /// In the language of their service. Their index keeps accents and knows
    /// Czech endings, so a word is also looked for with a few letters changed.
    /// Brands are only there as "xx:some-brand", mostly without accents.
    fn query(&self) -> String {
        let mut query = String::new();
        for word in &self.0 {
            let plain = letters_and_digits(word);
            // "cocka" is two accents away from "čočka".
            let changed = if plain.len() < 5 { 1 } else { 2 };
            // Nothing in them means anything in that language: they have only
            // letters and digits, and its own words are in capitals.
            let _ = write!(query, "({word} OR {word}~{changed}");
            if plain.len() > 2 {
                let _ = write!(
                    query,
                    " OR brands:*{plain}* OR brands:*{}*",
                    capitalized(word)
                );
            }
            query.push_str(") AND ");
        }
        query.push_str(SOLD_HERE);
        query
    }

    /// Are all of them in the text, whatever their accents and endings?
    fn are_in(&self, text: &str) -> bool {
        self.0.iter().all(|word| has_word(text, word))
    }
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

impl OpenFoodFacts {
    /// Waits until nobody else searches. Somebody may have searched for the
    /// same meanwhile.
    pub async fn search_turn(&self, user: i64) -> Result<SearchTurn<'_>, Refusal> {
        self.turn_by(&self.search_pace, user).await.map(SearchTurn)
    }
}

impl SearchTurn<'_> {
    /// Products for the words, the most likely one first.
    pub async fn ask(mut self, words: &Words) -> Result<Vec<Hit>, Refusal> {
        let question = json!({
            "q": words.query(),
            "langs": LANGUAGES,
            "page_size": ASKED,
            "fields": FIELDS,
        });
        let source = self.0.source;
        // Not in the address, which others would write down.
        let question = source
            .client
            .post(format!("{}/search", source.search_url))
            .header(CONTENT_TYPE, "application/json")
            .body(question.to_string());
        let answer = self.0.send(question, &[reqwest::StatusCode::OK]).await?;
        understood(&answer, words).ok_or_else(unreadable)
    }
}

/// `None` for nonsense. One product that is wrong does not spoil the others.
fn understood(answer: &Value, words: &Words) -> Option<Vec<Hit>> {
    let mut hits: Vec<Hit> = Vec::new();
    for found in answer.get("hits")?.as_array()?.iter().take(ASKED) {
        if let Some(hit) = hit(found, words)
            && !hits.iter().any(|before| before.code == hit.code)
        {
            hits.push(hit);
        }
    }
    Some(hits)
}

fn hit(found: &Value, words: &Words) -> Option<Hit> {
    let text = |name: &str| found.get(name).and_then(Value::as_str).unwrap_or_default();
    let code: Barcode = found.get("code")?.as_str()?.parse().ok()?;
    let names = [text("product_name_cs"), text("product_name")];
    let brands = brands(found.get("brands"));
    // Changed letters find also what only looks similar.
    if code.is_of_one_piece() || !words.are_in(&[names[0], names[1], &brands].join(" ")) {
        return None;
    }
    let name = names.into_iter().find(|name| !name.trim().is_empty());
    let product = Product::new(declared(found, name.unwrap_or_default(), &brands));
    product.name().is_some().then_some(Hit { code, product })
}

/// As a package would have them, separated by commas. Most are only marks:
/// "xx:some-brand".
fn brands(brands: Option<&Value>) -> String {
    let brands = brands.and_then(Value::as_array).into_iter().flatten();
    let named = brands.filter_map(Value::as_str).map(|brand| {
        let is_language = |mark: &str| mark.len() == 2 && mark.is_ascii();
        match brand.split_once(':') {
            Some((mark, brand)) if is_language(mark) => {
                let words = brand.split('-').map(capitalized);
                words.collect::<Vec<_>>().join(" ")
            }
            _ => brand.to_owned(),
        }
    });
    named.collect::<Vec<_>>().join(", ")
}

/// What they index of the values has no word about where each is from, so it
/// is only good for choosing: the values that count come with the product.
fn declared(found: &Value, name: &str, brands: &str) -> Declared {
    let values = found.get("nutriments");
    let value = |name: &str| number(values?.get(format!("{name}_100g")));
    // Many of those that nobody filled in are zero there.
    let filled = |name: &str| value(name).filter(|value| *value > 0.0);
    let [kcal, kj, protein, carbs] =
        ["energy-kcal", "energy-kj", "proteins", "carbohydrates"].map(value);
    // Only the energy can tell that there is really no fat.
    let is_checked = kcal.or(kj).is_some() && protein.is_some() && carbs.is_some();
    let is_in_ml = is(found.get("product_quantity_unit"), "ml");
    Declared {
        name: name.to_owned(),
        brand: brands.to_owned(),
        quantity: (found.get("quantity").and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned(),
        unit: if is_in_ml { Unit::Ml } else { Unit::G },
        per_100: Nutrients {
            kcal,
            protein,
            carbs,
            fat: value("fat").filter(|fat| *fat > 0.0 || is_checked),
            fiber: filled("fiber"),
            saturated_fat: value("saturated-fat"),
            sugars: value("sugars"),
            salt: value("salt"),
            ..Nutrients::default()
        },
        kj,
        // Nobody says whether it was.
        is_kj_computed: true,
        alcohol: filled("alcohol").map(|percent| percent * ALCOHOL_GRAMS),
        group: group(&tags(found.get("categories"))),
        ..Declared::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Words {
        Words::typed(text).expect("words")
    }

    fn found(code: &str, name: &str, brand: &str, fat: Value) -> Value {
        json!({
            "code": code, "product_name": name, "brands": [brand],
            "quantity": "150 g", "product_quantity": 150.0, "product_quantity_unit": "g",
            "nutriments": { "energy-kcal_100g": 66.0, "proteins_100g": 4.1,
                            "carbohydrates_100g": 5.2, "fat_100g": fat, "fiber_100g": 0.0 },
        })
    }

    fn yogurt(fat: Value) -> Value {
        found("8590000000015", "Bílý jogurt", "xx:lucni-mlekarna", fat)
    }

    fn one(found: &Value, text: &str) -> Option<Hit> {
        let answer = json!({ "hits": [found] });
        understood(&answer, &words(text)).expect("an answer").pop()
    }

    #[test]
    fn only_words_get_into_the_query() {
        let query = words("Sýr) OR brands:* \"čokoláda\"").query();
        assert_eq!(
            query,
            "(sýr OR sýr~1 OR brands:*syr* OR brands:*Sýr*) \
             AND (or OR or~1) \
             AND (brands OR brands~2 OR brands:*brands* OR brands:*Brands*) \
             AND (čokoláda OR čokoláda~2 OR brands:*cokolada* OR brands:*Čokoláda*) \
             AND (countries:\"en:czech-republic\"^50 OR code:*)"
        );
        assert_eq!(Words::typed(" %, a ~ "), None);
        assert_eq!(Words::typed(&"x".repeat(31)), None);
        assert_eq!(words("Jogurt  BÍLÝ, jogurt"), words("jogurt bílý"));
    }

    #[test]
    fn a_hit_has_its_name_brand_and_values() {
        let hit = one(&yogurt(json!(3.0)), "lucni JOGURTY").expect("a hit");
        assert_eq!(
            hit.product.name().as_deref(),
            Some("Bílý jogurt, Lucni Mlekarna")
        );
        assert_eq!(hit.product.per_100.fat, Some(3.0));
        assert_eq!(hit.product.quantity.as_deref(), Some("150 g"));
        assert_eq!(hit.product.per_100.fiber, None, "a zero that nobody wrote");
    }

    #[test]
    fn unknown_fat_is_not_zero() {
        for unknown in [json!(null), json!("stopy"), json!(-1), json!(400)] {
            let hit = one(&yogurt(unknown.clone()), "jogurt").expect("a hit");
            assert_eq!(hit.product.per_100.fat, None, "{unknown}");
        }
        let mut empty = yogurt(json!(0));
        for name in ["energy-kcal_100g", "proteins_100g", "carbohydrates_100g"] {
            empty["nutriments"][name] = json!(0);
        }
        let hit = one(&empty, "jogurt").expect("a hit");
        assert_eq!(hit.product.per_100.fat, None, "nobody filled it in");
        // Without the rest nobody can tell whether there is really none.
        for (rest, fat) in [
            (json!({ "energy-kcal_100g": 250 }), None),
            (json!({}), None),
            (json!({ "energy-kcal_100g": 40, "proteins_100g": 1 }), None),
            (
                json!({ "energy-kcal_100g": 40, "carbohydrates_100g": 9 }),
                None,
            ),
            (json!({ "proteins_100g": 1, "carbohydrates_100g": 9 }), None),
            (
                json!({ "energy-kcal_100g": 40, "proteins_100g": 1, "carbohydrates_100g": 9 }),
                Some(0.0),
            ),
            (
                json!({ "energy-kj_100g": 167, "proteins_100g": 1, "carbohydrates_100g": 9 }),
                Some(0.0),
            ),
        ] {
            let mut told = yogurt(json!(0));
            told["nutriments"] = rest.clone();
            told["nutriments"]["fat_100g"] = json!(0);
            let hit = one(&told, "jogurt").expect("a hit");
            assert_eq!(hit.product.per_100.fat, fat, "{rest}");
        }
        // Too much energy for no fat.
        let mut doubted = yogurt(json!(0));
        doubted["nutriments"]["energy-kcal_100g"] = json!(66.0);
        let fat = one(&doubted, "jogurt").expect("a hit").product.per_100;
        assert!(fat.fat_high > Some(2.0), "{fat:?}");
    }

    #[test]
    fn what_only_looks_similar_or_makes_no_sense_is_left_out() {
        assert!(one(&yogurt(json!(3)), "jogurt borůvka").is_none());
        for (code, name) in [
            ("8590000000016", "Jogurt"),
            ("2000000000015", "Jogurt"),
            ("", "Jogurt"),
            ("8590000000015", ""),
        ] {
            let wrong = found(code, name, "", json!(3));
            assert!(one(&wrong, "jogurt").is_none(), "{code} {name}");
        }
        let words = words("jogurt");
        let twice = json!({ "hits": [yogurt(json!(3)), 7, null, yogurt(json!(3))] });
        assert_eq!(understood(&twice, &words).map(|hits| hits.len()), Some(1));
        for nonsense in [json!([]), json!({ "errors": [] }), json!({ "hits": {} })] {
            assert!(understood(&nonsense, &words).is_none(), "{nonsense}");
        }
    }
}
