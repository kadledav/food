//! The client of Open Food Facts. It sends the digits of a code and the name
//! of this app, nothing else, and believes nothing that comes back.

mod categories;

use std::collections::VecDeque;
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::{Instant, timeout};

use crate::barcode::Barcode;
use crate::config::Products;
use crate::evident;
use crate::fetch;
use crate::nutrition::Unit;
use crate::product::{Declared, Group, Nutrients, Product};

/// They ask every app to say who it is.
const USER_AGENT: &str = concat!("food/", env!("CARGO_PKG_VERSION"));
/// The version that the reading below knows; their server keeps its shape.
const PATH: &str = "/api/v3.6/product/";
const FIELDS: &str = "code,product_name_cs,product_name,brands,quantity,product_quantity,\
    product_quantity_unit,serving_quantity,serving_quantity_unit,categories_tags,\
    nutrition.aggregated_set,nutrition.input_sets";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Most answers have under 20 kB.
const MAX_ANSWER_BYTES: usize = 128 * 1024;

/// They allow 15 a minute from one address, and block those who ask more.
const CALLS: usize = 10;
/// Of one user: the others can always scan something too.
const SHARE: usize = 6;
const PERIOD: Duration = Duration::from_secs(60);

/// Most products have under 20 categories.
const MAX_CATEGORIES: usize = 200;
/// Every product has also those above its own; the first here counts.
const GROUPS: [(&str, Group); 5] = [
    ("en:beers", Group::AlcoholicDrink(12)),
    ("en:wines", Group::AlcoholicDrink(18)),
    ("en:alcoholic-beverages", Group::AlcoholicDrink(63)),
    ("en:vinegars", Group::Vinegar),
    ("en:legumes", Group::Legumes),
];

/// In 100 ml with one percent of alcohol.
const ALCOHOL_GRAMS: f64 = 0.789;

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Too many questions, by our limit or by theirs.
    Busy,
    Unavailable,
}

pub struct OpenFoodFacts {
    client: Client,
    base_url: String,
    /// How long a question waits for those before it.
    patience: Duration,
    /// Who holds it may ask, one at a time.
    pace: Mutex<Pace>,
}

/// The right to ask one question.
pub struct Turn<'a> {
    source: &'a OpenFoodFacts,
    user: i64,
    pace: MutexGuard<'a, Pace>,
}

#[derive(Default)]
struct Pace {
    /// Calls of the last `PERIOD` and who wanted them, the oldest first.
    calls: VecDeque<(Instant, i64)>,
    /// They said that it was too many.
    quiet_until: Option<Instant>,
}

impl Pace {
    /// Counts a call, or refuses it.
    fn call(&mut self, user: i64, now: Instant) -> Result<(), Refusal> {
        while let Some((first, _)) = self.calls.front()
            && now.duration_since(*first) >= PERIOD
        {
            self.calls.pop_front();
        }
        let quiet = self.quiet_until.is_some_and(|until| now < until);
        let own = self.calls.iter().filter(|(_, who)| *who == user).count();
        if quiet || self.calls.len() >= CALLS || own >= SHARE {
            return Err(Refusal::Busy);
        }
        self.calls.push_back((now, user));
        Ok(())
    }
}

impl OpenFoodFacts {
    pub fn new(settings: Products) -> Result<Self, String> {
        let local = settings.base_url.starts_with("http://");
        let client = Client::builder()
            .user_agent(USER_AGENT)
            // The settings let plain HTTP only to this machine.
            .https_only(!local)
            .redirect(Policy::none())
            .referer(false)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(settings.timeout)
            .pool_max_idle_per_host(1)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            client,
            base_url: settings.base_url.trim_end_matches('/').to_owned(),
            patience: settings.timeout,
            pace: Mutex::default(),
        })
    }

    /// Waits until nobody else asks. Somebody may have asked about the same
    /// product meanwhile.
    pub async fn turn(&self, user: i64) -> Result<Turn<'_>, Refusal> {
        let pace = timeout(self.patience, self.pace.lock()).await;
        Ok(Turn {
            source: self,
            user,
            pace: pace.map_err(|_| Refusal::Busy)?,
        })
    }
}

impl Turn<'_> {
    /// `None` when they do not know the code. Asked only once.
    pub async fn ask(mut self, code: &Barcode) -> Result<Option<Product>, Refusal> {
        self.pace.call(self.user, Instant::now())?;
        let url = format!("{}{PATH}{code}?fields={FIELDS}", self.source.base_url);
        let answer = self.source.client.get(url).send().await;
        // Errors have the address with the code in them, which is nobody's
        // business in a log.
        let answer = answer.map_err(|error| failed(&error))?;
        let status = answer.status();
        match status {
            StatusCode::OK | StatusCode::NOT_FOUND => {}
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
                tracing::warn!(
                    status = status.as_u16(),
                    "Open Food Facts wants fewer questions"
                );
                self.pace.quiet_until = Some(Instant::now() + PERIOD);
                return Err(Refusal::Busy);
            }
            _ => {
                tracing::warn!(
                    status = status.as_u16(),
                    "Open Food Facts refused a question"
                );
                return Err(Refusal::Unavailable);
            }
        }
        let body = read(answer).await?;
        let answer: Option<Value> = serde_json::from_slice(&body).ok();
        let product = answer.and_then(|answer| understood(&answer, code));
        product.ok_or_else(|| {
            tracing::warn!("Open Food Facts sent an unreadable answer");
            Refusal::Unavailable
        })
    }
}

fn failed(error: &reqwest::Error) -> Refusal {
    let timeout = error.is_timeout();
    tracing::warn!(timeout, "Open Food Facts did not answer");
    Refusal::Unavailable
}

async fn read(answer: Response) -> Result<Vec<u8>, Refusal> {
    let body = fetch::body(answer, MAX_ANSWER_BYTES).await;
    body.map_err(|error| failed(&error))?.ok_or_else(|| {
        tracing::warn!("Open Food Facts sent too much");
        Refusal::Unavailable
    })
}

/// The product, `Some(None)` when there is none, `None` for nonsense.
fn understood(answer: &Value, code: &Barcode) -> Option<Option<Product>> {
    let Some(product) = answer.get("product").filter(|product| product.is_object()) else {
        // Also `product_found_with_a_different_product_type`: a soap.
        let result = answer.pointer("/result/id")?.as_str()?;
        return result.starts_with("product_").then_some(None);
    };
    let digits = |code: &str| code.trim_start_matches('0').to_owned();
    if digits(product.get("code")?.as_str()?) != digits(code.as_str()) {
        return None;
    }
    Some(Some(Product::new(declared(product))))
}

/// A number, also one that is written as a text.
fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn is(value: Option<&Value>, word: &str) -> bool {
    value.and_then(Value::as_str) == Some(word)
}

fn modifier<'a>(set: &'a Value, name: &str) -> Option<&'a str> {
    let nutrient = set.get("nutrients")?.get(name)?;
    nutrient.get("modifier")?.as_str()
}

/// A value of a set. What they only estimate from the ingredients is not
/// known, nor is "more than".
fn nutrient(set: &Value, name: &str) -> Option<f64> {
    let nutrient = set.get("nutrients")?.get(name)?;
    let is_least = matches!(modifier(set, name), Some(">" | ">=" | "≥"));
    let known = !is(nutrient.get("source"), "estimate") && !is_least;
    number(nutrient.get("value")).filter(|_| known)
}

/// Is a value there that says nothing certain? What they only estimate is as
/// if it was not there.
fn is_unclear(set: &Value, name: &str) -> bool {
    let told = set.get("nutrients").and_then(|all| all.get(name));
    let told = told.filter(|nutrient| !is(nutrient.get("source"), "estimate"));
    let is_told = told.is_some_and(|nutrient| nutrient.get("value").is_some_and(|v| !v.is_null()));
    is_told && nutrient(set, name).is_none()
}

/// All its categories; none when there are more than any product has.
fn tags(product: &Value) -> Vec<&str> {
    let tags = product.get("categories_tags").and_then(Value::as_array);
    let tags = tags.filter(|tags| tags.len() <= MAX_CATEGORIES);
    // What is no text is no known category either.
    tags.into_iter()
        .flatten()
        .map(|tag| tag.as_str().unwrap_or_default())
        .collect()
}

fn group(tags: &[&str]) -> Option<Group> {
    let found = GROUPS.iter().find(|(tag, _)| tags.contains(tag));
    found.map(|(_, group)| *group)
}

fn declared(product: &Value) -> Declared {
    let text = |name: &str| {
        product
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let names = [text("product_name_cs"), text("product_name")];
    let name = names.into_iter().find(|name| !name.trim().is_empty());
    let nothing = Value::Null;
    let set = product
        .pointer("/nutrition/aggregated_set")
        .unwrap_or(&nothing);
    let sizes = ["product_quantity", "serving_quantity"].map(|name| {
        let millilitres = is(product.get(format!("{name}_unit")), "ml");
        let unit = if millilitres { Unit::Ml } else { Unit::G };
        number(product.get(name)).map(|size| (size, unit))
    });
    let [package, serving] = sizes;
    let prepared = is(set.get("preparation"), "prepared");
    // They call it 100 g also when it is a drink; its package tells, but not
    // about what is made of a powder.
    let telling = if prepared { serving } else { None };
    let unit = if is(set.get("per"), "100ml") {
        Unit::Ml
    } else {
        let size = telling.or(package).or(serving);
        size.map_or(Unit::G, |(_, unit)| unit)
    };
    let in_unit = |size: Option<(f64, Unit)>| size.filter(|size| size.1 == unit).map(|size| size.0);
    let value = |name: &str| nutrient(set, name);
    let is_about = |name: &str| modifier(set, name) == Some("~");
    let tags = tags(product);
    let has_polyols = is_unclear(set, "polyols") || value("polyols").is_some_and(|had| had > 0.0);
    let is_doubtful =
        evident::is_doubtful_dairy(name.unwrap_or_default(), text("brands"), has_polyols);
    // Settled only when the alcohol is known or nobody speaks of it.
    let flags = if is_unclear(set, "alcohol") || is_doubtful {
        None
    } else {
        let (fat, alcohol) = (value("fat"), value("alcohol"));
        categories::settled_flags(&tags, fat, alcohol).or_else(|| {
            evident::flags(
                name.unwrap_or_default(),
                text("brands"),
                &tags,
                fat,
                alcohol,
            )
        })
    };
    let has_values = set.get("nutrients").is_some_and(Value::is_object);
    let is_per_100 = is(set.get("per"), "100g") || is(set.get("per"), "100ml");
    Declared {
        name: name.unwrap_or_default().to_owned(),
        brand: text("brands").to_owned(),
        quantity: text("quantity").to_owned(),
        unit,
        per_100: Nutrients {
            kcal: value("energy-kcal"),
            protein: value("proteins"),
            carbs: value("carbohydrates"),
            fat: value("fat"),
            fat_high: None,
            fiber: value("fiber"),
            saturated_fat: value("saturated-fat"),
            sugars: value("sugars"),
            salt: value("salt"),
        },
        // `energy` is computed from one of the two, so it says nothing more.
        kj: value("energy-kj"),
        is_kj_computed: is_about("energy-kj"),
        serving: in_unit(serving),
        package: in_unit(package),
        same_in_serving: same_in_serving(product, set),
        not_per_100: has_values && !is_per_100,
        are_zeros_true: false,
        about_fat: is_about("fat"),
        about_others: ["energy-kcal", "proteins", "carbohydrates"]
            .into_iter()
            .any(is_about)
            || (value("energy-kcal").is_none() && is_about("energy-kj")),
        alcohol: value("alcohol").map(|percent| percent * ALCOHOL_GRAMS),
        polyols: value("polyols"),
        group: group(&tags),
        is_category_known: categories::are_known(&tags),
        flags,
        prepared,
    }
}

/// The size of a serving for which the same was typed in as for 100 g,
/// unless it is about as much.
fn same_in_serving(product: &Value, set: &Value) -> Option<f64> {
    let sets = product.pointer("/nutrition/input_sets")?.as_array()?;
    let nutrients = ["proteins", "carbohydrates", "fat"];
    let in_100: Option<Vec<_>> = nutrients.iter().map(|name| nutrient(set, name)).collect();
    let in_100 = in_100.filter(|values| values.iter().any(|value| *value > 0.0))?;
    let same = |serving: &&Value| {
        let values = nutrients.iter().map(|name| nutrient(serving, name));
        is(serving.get("per"), "serving")
            && !is(serving.get("source"), "estimate")
            && serving.get("preparation") == set.get("preparation")
            && values.eq(in_100.iter().copied().map(Some))
    };
    let size = number(sets.iter().find(same)?.get("per_quantity"))?;
    (size > 0.0 && !(90.0..=110.0).contains(&size)).then_some(size)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::product::Doubt;

    fn code() -> Barcode {
        "4006381333931".parse().expect("a code")
    }

    fn set(per: &str, fat: Value) -> Value {
        json!({ "per": per, "preparation": "as_sold", "nutrients": {
            "energy-kcal": { "unit": "kcal", "value": 66, "source": "packaging" },
            "proteins": { "value": 4.1 }, "carbohydrates": { "value": "5.2" }, "fat": fat,
        } })
    }

    fn answer(change: impl FnOnce(&mut Value)) -> Value {
        let mut product = json!({
            "code": "4006381333931", "product_name": "Yogurt", "brands": "Luční",
            "product_quantity": "150", "product_quantity_unit": "g",
            "nutrition": { "aggregated_set": set("100g", json!({ "value": 3 })) },
        });
        change(&mut product);
        json!({ "status": "success", "result": { "id": "product_found" }, "product": product })
    }

    fn read(change: impl FnOnce(&mut Value)) -> Product {
        let product = understood(&answer(change), &code()).expect("an answer");
        product.expect("a product")
    }

    #[test]
    fn reads_what_is_there_and_nothing_else() {
        let product = read(|_| {});
        assert_eq!(product.title(&code()), "Yogurt, Luční");
        assert_eq!(product.per_100.fat, Some(3.0));
        assert_eq!(product.per_100.carbs, Some(5.2));
        assert_eq!((product.per_100.fiber, product.serving), (None, None));
        assert_eq!((product.unit, product.package), (Unit::G, Some(150.0)));
        let czech = read(|product| product["product_name_cs"] = json!("Jogurt"));
        assert_eq!(czech.title(&code()), "Jogurt, Luční");
        for wrong in [
            json!(null),
            json!([]),
            json!("on"),
            json!({ "aggregated_set": [] }),
        ] {
            let product = read(|product| product["nutrition"] = wrong);
            assert_eq!(product.missing().len(), 4);
        }
        for unknown in [
            json!({ "value": 3, "source": "estimate", "modifier": "~" }),
            json!({ "value": 3, "modifier": ">" }),
            json!({ "value": 3, "modifier": ">=" }),
            json!({ "value_computed": 3 }),
            json!({ "value": "stopy" }),
            json!(null),
        ] {
            let nutrition = json!({ "aggregated_set": set("100g", unknown) });
            assert_eq!(read(|p| p["nutrition"] = nutrition).per_100.fat, None);
        }
    }

    #[test]
    fn a_drink_is_in_millilitres() {
        let drink = read(|product| product["product_quantity_unit"] = json!("ml"));
        assert_eq!((drink.unit, drink.package), (Unit::Ml, Some(150.0)));
        // Its weight is no volume.
        let set = json!({ "aggregated_set": set("100ml", json!({ "value": 3 })) });
        let sauce = read(|product| product["nutrition"] = set);
        assert_eq!((sauce.unit, sauce.package), (Unit::Ml, None));
        // Of cocoa in grams, a cup of 200 ml.
        let cocoa = |preparation: &str| {
            read(|product| {
                (
                    product["serving_quantity"],
                    product["serving_quantity_unit"],
                ) = (json!(200), json!("ml"));
                product["nutrition"]["aggregated_set"]["preparation"] = json!(preparation);
            })
        };
        let cup = cocoa("prepared");
        assert_eq!((cup.unit, cup.serving), (Unit::Ml, Some(200.0)));
        let powder = cocoa("as_sold");
        assert_eq!((powder.unit, powder.serving), (Unit::G, None));
    }

    #[test]
    fn only_values_of_a_hundred_count() {
        let with = |change: fn(&mut Value)| {
            let mut set = set("100g", json!({ "value": 3 }));
            change(&mut set);
            read(|p| p["nutrition"] = json!({ "aggregated_set": set }))
        };
        for change in [
            |set: &mut Value| set["per"] = json!("serving"),
            |set: &mut Value| set["per"] = json!(null),
            |set: &mut Value| set["per"] = json!("1kg"),
        ] {
            let product = with(change);
            assert_eq!(product.doubts, [Doubt::NotPer100]);
            assert_eq!(product.missing().len(), 4);
        }
        let prepared = with(|set| set["preparation"] = json!("prepared"));
        assert_eq!(prepared.doubts, [Doubt::Prepared]);
        assert_eq!(prepared.per_100.fat_high, Some(3.0));
        // About so much, and less than so much.
        let about = with(|set| set["nutrients"]["fat"]["modifier"] = json!("~"));
        assert_eq!(about.doubts, [Doubt::Approximate]);
        assert_eq!(about.per_100.fat_high, Some(4.5));
        let about = with(|set| set["nutrients"]["proteins"]["modifier"] = json!("~"));
        assert_eq!(about.doubts, [Doubt::Approximate]);
        assert_eq!(about.per_100.fat_high, Some(3.0));
        let less = with(|set| set["nutrients"]["fat"]["modifier"] = json!("<"));
        assert_eq!((less.doubts, less.per_100.fat), (vec![], Some(3.0)));
        // Beer: 5 % of alcohol explain 28 kcal.
        let beer = with(|set| {
            set["nutrients"]["energy-kcal"]["value"] = json!(94);
            set["nutrients"]["alcohol"] = json!({ "value": 5, "unit": "% vol" });
        });
        assert_eq!(beer.doubts, []);
        // Or the category alone, but not the name.
        let beer = |tags: Value| {
            read(|p| {
                (p["product_name"], p["categories_tags"]) = (json!("Pivo"), tags);
                p["nutrition"]["aggregated_set"]["nutrients"]["energy-kcal"]["value"] = json!(94);
            })
            .doubts
        };
        let tags = json!(["en:beverages", "en:alcoholic-beverages", "en:beers"]);
        assert_eq!(beer(tags), []);
        for tags in [
            json!(null),
            json!([]),
            json!("en:alcoholic-beverages"),
            json!([1, null, "en:beverages", "cs:pivo"]),
        ] {
            assert_eq!(beer(tags), [Doubt::MoreEnergy]);
        }
        // Only for a drink that nobody told of what kind it is.
        let of_alcohol = |tags: Value| {
            let drink = read(|p| {
                (p["product_quantity_unit"], p["categories_tags"]) = (json!("ml"), tags);
                let values = &mut p["nutrition"]["aggregated_set"]["nutrients"];
                for (name, value) in [("energy-kcal", 70.0), ("proteins", 0.5), ("fat", 0.0)] {
                    values[name]["value"] = json!(value);
                }
                values["saturated-fat"]["value"] = json!(0);
            });
            let said = serde_json::to_string(&drink.doubts_said()).expect("JSON");
            said.contains("alkohol")
        };
        assert!(of_alcohol(json!(["en:beverages"])));
        assert!(!of_alcohol(json!(["en:beverages", "en:milks"])));
        let gum = with(|set| {
            set["nutrients"]["carbohydrates"]["value"] = json!(65);
            set["nutrients"]["energy-kcal"]["value"] = json!(198);
            set["nutrients"]["polyols"] = json!({ "value": 64 });
        });
        assert_eq!(gum.doubts, []);
    }

    #[test]
    fn a_category_that_is_no_text_settles_nothing() {
        let flags = |tags: Value| {
            let milk = read(|product| {
                (product["product_name"], product["product_name_cs"]) =
                    (json!("Nápoj"), json!("Nápoj"));
                product["categories_tags"] = tags;
            });
            milk.settled_flags().cloned()
        };
        assert_eq!(flags(json!(["en:milks"])), Some([].into()));
        for unknown in [json!(null), json!(7), json!(["en:crisps"])] {
            assert_eq!(flags(json!(["en:milks", unknown])), None, "{unknown}");
        }
    }

    #[test]
    fn plain_dairy_of_plants_or_with_sweeteners_is_not_settled_by_its_category() {
        let flags = |brands: &str, polyols: Value| {
            let yogurt = read(|product| {
                for name in ["product_name", "product_name_cs"] {
                    product[name] = json!("Bílý jogurt");
                }
                product["brands"] = json!(brands);
                product["categories_tags"] = json!(["en:yogurts", "en:plain-yogurts"]);
                product["nutrition"]["aggregated_set"]["nutrients"]["polyols"] = polyols;
            });
            yogurt.settled_flags().cloned()
        };
        assert_eq!(flags("Luční", json!(null)), Some([].into()));
        assert_eq!(flags("Luční", json!({ "value": 0 })), Some([].into()));
        assert_eq!(flags("Luční", json!({ "value": 2 })), None);
        assert_eq!(flags("Luční", json!({ "value": 0, "modifier": ">" })), None);
        assert_eq!(flags("Luční, Alpro", json!(null)), None);
    }

    #[test]
    fn finds_a_serving_with_the_values_of_a_hundred() {
        let with = |size: f64, fat: f64| {
            let mut serving = set("serving", json!({ "value": fat }));
            serving["per_quantity"] = json!(size);
            read(|product| product["nutrition"]["input_sets"] = json!([serving])).doubts
        };
        assert_eq!(with(30.0, 3.0), [Doubt::PerServing]);
        assert_eq!(with(30.0, 0.9), []);
        assert_eq!(with(100.0, 3.0), []);
    }

    #[test]
    fn tells_a_miss_from_nonsense() {
        let miss = json!({ "result": { "id": "product_not_found" }, "errors": [] });
        assert_eq!(understood(&miss, &code()), Some(None));
        let other = answer(|product| product["code"] = json!("96385074"));
        for nonsense in [
            json!({}),
            json!([]),
            json!({ "result": { "id": 1 } }),
            other,
        ] {
            assert_eq!(understood(&nonsense, &code()), None);
        }
    }

    #[tokio::test]
    async fn the_pace_is_limited() {
        let (mut pace, now) = (Pace::default(), Instant::now());
        let (eva, jan) = (1, 2);
        for _ in 0..SHARE {
            assert_eq!(pace.call(eva, now), Ok(()));
        }
        assert_eq!(pace.call(eva, now), Err(Refusal::Busy), "the rest is jan's");
        for _ in SHARE..CALLS {
            assert_eq!(pace.call(jan, now), Ok(()));
        }
        assert_eq!(pace.call(jan, now + PERIOD / 2), Err(Refusal::Busy));
        assert_eq!(pace.call(jan, now + PERIOD), Ok(()));
        pace.quiet_until = Some(now + PERIOD * 3);
        assert_eq!(pace.call(eva, now + PERIOD * 2), Err(Refusal::Busy));
        assert_eq!(pace.call(eva, now + PERIOD * 3), Ok(()));
    }
}
