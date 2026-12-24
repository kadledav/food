//! The client of Open Food Facts. It sends the digits of a code and the name
//! of this app, nothing else, and believes nothing that comes back.

use std::collections::VecDeque;
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::{Instant, timeout};

use crate::barcode::Barcode;
use crate::config::Products;
use crate::nutrition::Unit;
use crate::product::{Declared, Nutrients, Product};

/// They ask every app to say who it is.
const USER_AGENT: &str = concat!("food/", env!("CARGO_PKG_VERSION"));
/// The version that the reading below knows; their server keeps its shape.
const PATH: &str = "/api/v3.6/product/";
const FIELDS: &str = "code,product_name_cs,product_name,brands,quantity,product_quantity,\
    product_quantity_unit,serving_quantity,serving_quantity_unit,nutrition.aggregated_set,\
    nutrition.input_sets";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Most answers have under 20 kB.
const MAX_ANSWER_BYTES: usize = 128 * 1024;

/// They allow 15 a minute from one address, and block those who ask more.
const CALLS: usize = 10;
const PERIOD: Duration = Duration::from_secs(60);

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
    pace: MutexGuard<'a, Pace>,
}

#[derive(Default)]
struct Pace {
    /// Calls of the last `PERIOD`, the oldest first.
    calls: VecDeque<Instant>,
    /// They said that it was too many.
    quiet_until: Option<Instant>,
}

impl Pace {
    /// Counts a call, or refuses it.
    fn call(&mut self, now: Instant) -> Result<(), Refusal> {
        while let Some(first) = self.calls.front()
            && now.duration_since(*first) >= PERIOD
        {
            self.calls.pop_front();
        }
        let quiet = self.quiet_until.is_some_and(|until| now < until);
        if quiet || self.calls.len() >= CALLS {
            return Err(Refusal::Busy);
        }
        self.calls.push_back(now);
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
    pub async fn turn(&self) -> Result<Turn<'_>, Refusal> {
        let pace = timeout(self.patience, self.pace.lock()).await;
        Ok(Turn {
            source: self,
            pace: pace.map_err(|_| Refusal::Busy)?,
        })
    }
}

impl Turn<'_> {
    /// `None` when they do not know the code. Asked only once.
    pub async fn ask(mut self, code: &Barcode) -> Result<Option<Product>, Refusal> {
        self.pace.call(Instant::now())?;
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

/// The body, unless it is too large. The length in the head may lie, and a
/// packed one is counted unpacked.
async fn read(mut answer: Response) -> Result<Vec<u8>, Refusal> {
    let mut body = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|error| failed(&error))? {
        if body.len() + part.len() > MAX_ANSWER_BYTES {
            tracing::warn!("Open Food Facts sent too much");
            return Err(Refusal::Unavailable);
        }
        body.extend_from_slice(&part);
    }
    Ok(body)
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

/// A value of a set. What they only estimate from the ingredients is not
/// known, nor is "more than".
fn nutrient(set: &Value, name: &str) -> Option<f64> {
    let nutrient = set.pointer("/nutrients")?.get(name)?;
    let modifier = nutrient.get("modifier").and_then(Value::as_str);
    let known = !is(nutrient.get("source"), "estimate") && !matches!(modifier, Some(">" | "≥"));
    number(nutrient.get("value")).filter(|_| known)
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
    // They call it 100 g also when it is a drink; its package tells.
    let unit = if is(set.get("per"), "100ml") {
        Unit::Ml
    } else {
        package.or(serving).map_or(Unit::G, |(_, unit)| unit)
    };
    let in_unit = |size: Option<(f64, Unit)>| size.filter(|size| size.1 == unit).map(|size| size.0);
    let value = |name: &str| nutrient(set, name);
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
            fiber: value("fiber"),
            saturated_fat: value("saturated-fat"),
            sugars: value("sugars"),
            salt: value("salt"),
        },
        kj: value("energy-kj"),
        serving: in_unit(serving),
        package: in_unit(package),
        same_in_serving: is_same_in_serving(product, set),
        prepared: is(set.get("preparation"), "prepared"),
    }
}

/// Was the same typed in for 100 g and for a serving of another size?
fn is_same_in_serving(product: &Value, set: &Value) -> bool {
    let sets = product.pointer("/nutrition/input_sets");
    let nutrients = ["proteins", "carbohydrates", "fat"];
    let in_100: Option<Vec<_>> = nutrients.iter().map(|name| nutrient(set, name)).collect();
    let Some(in_100) = in_100.filter(|values| values.iter().any(|value| *value > 0.0)) else {
        return false;
    };
    let same = |serving: &Value| {
        let values = nutrients.iter().map(|name| nutrient(serving, name));
        let other_size =
            number(serving.get("per_quantity")).is_some_and(|size| !(90.0..=110.0).contains(&size));
        is(serving.get("per"), "serving")
            && !is(serving.get("source"), "estimate")
            && serving.get("preparation") == set.get("preparation")
            && other_size
            && values.eq(in_100.iter().copied().map(Some))
    };
    sets.and_then(Value::as_array)
        .is_some_and(|sets| sets.iter().any(same))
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
        for _ in 0..CALLS {
            assert_eq!(pace.call(now), Ok(()));
        }
        assert_eq!(pace.call(now + PERIOD / 2), Err(Refusal::Busy));
        assert_eq!(pace.call(now + PERIOD), Ok(()));
        pace.quiet_until = Some(now + PERIOD * 3);
        assert_eq!(pace.call(now + PERIOD * 2), Err(Refusal::Busy));
        assert_eq!(pace.call(now + PERIOD * 3), Ok(()));
    }
}
