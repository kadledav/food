//! A fake Open Food Facts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::time::sleep;

use crate::world::axum_serve;

/// An invented yogurt, in the form that the app uses.
pub const YOGURT: &str = "8590000000015";

/// What it says to a question.
#[derive(Clone)]
pub enum Say {
    /// The product with the fields as they are.
    Product(Value),
    Text(String),
    Status(u16),
    /// To this address.
    Redirect(String),
    /// Never answers.
    Silence,
}

/// One question of theirs.
#[derive(Clone)]
pub struct Search {
    pub uri: Uri,
    pub headers: HeaderMap,
    pub body: Value,
}

pub struct FakeProducts {
    pub url: String,
    /// By the code; what is not here they do not know.
    known: Mutex<HashMap<String, Say>>,
    questions: Mutex<Vec<(Uri, HeaderMap)>>,
    /// What it says to a search, whatever is looked for.
    to_search: Mutex<Say>,
    searches: Mutex<Vec<Search>>,
    /// Questions take a permit before they are answered.
    gate: Semaphore,
}

const OPEN: usize = 10_000;

impl FakeProducts {
    pub async fn start() -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address");
        let fake = Arc::new(Self {
            url: format!("http://{address}"),
            known: Mutex::default(),
            questions: Mutex::default(),
            to_search: Mutex::new(Say::Text(json!({ "hits": [] }).to_string())),
            searches: Mutex::default(),
            gate: Semaphore::new(OPEN),
        });
        let router = Router::new()
            .route("/api/v3.6/product/{code}", get(answer))
            .route("/search", post(search))
            .with_state(fake.clone());
        tokio::spawn(axum_serve(listener, router));
        fake
    }

    pub fn set(&self, code: &str, say: Say) {
        let mut known = self.known.lock().expect("products");
        known.insert(code.to_owned(), say);
    }

    /// What every search finds from now on.
    pub fn set_found(&self, hits: &[Value]) {
        self.set_search(Say::Text(json!({ "hits": hits }).to_string()));
    }

    pub fn set_search(&self, say: Say) {
        *self.to_search.lock().expect("an answer") = say;
    }

    pub fn searches(&self) -> Vec<Search> {
        self.searches.lock().expect("searches").clone()
    }

    pub fn questions(&self) -> Vec<(Uri, HeaderMap)> {
        self.questions.lock().expect("questions").clone()
    }

    pub fn close(&self) {
        self.gate.forget_permits(OPEN);
    }

    pub fn open(&self) {
        self.gate.add_permits(OPEN);
    }

    pub async fn asked(&self, count: usize) {
        while self.questions().len() + self.searches().len() < count {
            sleep(Duration::from_millis(5)).await;
        }
    }
}

async fn answer(
    State(fake): State<Arc<FakeProducts>>,
    Path(code): Path<String>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    fake.questions
        .lock()
        .expect("questions")
        .push((uri, headers));
    fake.gate.acquire().await.expect("open").forget();
    let say = fake.known.lock().expect("products").get(&code).cloned();
    match say {
        None => {
            let miss = json!({ "code": code, "status": "failure", "errors": [],
                               "result": { "id": "product_not_found" } });
            (StatusCode::NOT_FOUND, axum::Json(miss)).into_response()
        }
        Some(Say::Product(mut product)) => {
            product["code"] = json!(code);
            let found = json!({ "code": code, "status": "success", "product": product,
                                "result": { "id": "product_found" } });
            axum::Json(found).into_response()
        }
        Some(say) => plainly(say).await,
    }
}

async fn search(
    State(fake): State<Arc<FakeProducts>>,
    uri: Uri,
    headers: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> Response {
    let search = Search { uri, headers, body };
    fake.searches.lock().expect("searches").push(search);
    fake.gate.acquire().await.expect("open").forget();
    let say = fake.to_search.lock().expect("an answer").clone();
    plainly(say).await
}

async fn plainly(say: Say) -> Response {
    match say {
        Say::Product(value) => axum::Json(value).into_response(),
        Say::Text(text) => text.into_response(),
        Say::Status(status) => StatusCode::from_u16(status)
            .expect("a status")
            .into_response(),
        Say::Redirect(to) => {
            (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, to)]).into_response()
        }
        Say::Silence => std::future::pending().await,
    }
}

/// A product as a search has it, with these values in 100: kcal, protein,
/// carbohydrates, fat.
pub fn hit(code: &str, name: &str, brand: &str, values: [f64; 4]) -> Value {
    let [kcal, protein, carbs, fat] = values;
    json!({
        "code": code, "product_name": name, "brands": [brand],
        "quantity": "150 g", "product_quantity": 150.0, "product_quantity_unit": "g",
        "categories": ["en:yogurts"],
        "nutriments": { "energy-kcal_100g": kcal, "proteins_100g": protein,
                        "carbohydrates_100g": carbs, "fat_100g": fat },
    })
}

/// A product with these values in 100: kcal, protein, carbohydrates, fat.
pub fn product(name: &str, package: (f64, &str), values: [f64; 4]) -> Value {
    let [kcal, protein, carbs, fat] = values;
    let nutrient = |value: f64| json!({ "value": value, "unit": "g", "source": "packaging" });
    json!({
        "product_name": name, "product_name_cs": "", "brands": "Luční, Horská",
        "quantity": format!("{} {}", package.0, package.1),
        "product_quantity": package.0, "product_quantity_unit": package.1,
        "nutrition": { "aggregated_set": { "per": "100g", "preparation": "as_sold", "nutrients": {
            "energy-kcal": nutrient(kcal), "proteins": nutrient(protein),
            "carbohydrates": nutrient(carbs), "fat": nutrient(fat),
            "saturated-fat": nutrient(fat / 2.0), "salt": nutrient(0.1),
        } } },
    })
}

/// The same values, but nobody knows what "krémový" may mean: its flags are asked for.
pub fn open_yogurt() -> Say {
    Say::Product(product(
        "Bílý jogurt krémový",
        (150.0, "g"),
        [66.0, 4.1, 5.2, 3.0],
    ))
}

pub fn yogurt() -> Say {
    Say::Product(product("Bílý jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 3.0]))
}
