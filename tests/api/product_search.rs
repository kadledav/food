//! Products found by words: what is asked, what is shown and how often.

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::timeout;

use crate::barcodes::{eat, scan};
use crate::products::{Say, YOGURT, hit, yogurt};
use crate::world::{User, World};

const CURD: &str = "8590000000022";

async fn search(user: &User, text: &str) -> Value {
    let words = json!({ "text": text });
    user.post("/api/products/search", words).await.ok()
}

fn white() -> Value {
    hit(YOGURT, "Bílý jogurt", "xx:lucni", [66.0, 4.1, 5.2, 3.0])
}

#[tokio::test]
async fn a_product_is_found_by_words_and_written() {
    let (world, admin) = World::new().await;
    assert_eq!(admin.get("/api/session").await.ok()["product_search"], true);
    let mut unknown = hit(CURD, "Jogurt selský", "Luční", [66.0, 4.1, 5.2, 3.0]);
    unknown["nutriments"] = json!({ "energy-kcal_100g": 66.0 });
    let other = hit("20000011", "Limonáda", "xx:horska", [42.0, 0.0, 10.5, 0.0]);
    world.products.set_found(&[white(), other, unknown]);
    let found = search(&admin, "  lucni JOGURTY ").await;
    assert_eq!(
        (&found["state"], &found["message"]),
        (&json!("found"), &Value::Null)
    );
    assert_eq!(
        found["products"],
        json!([
            { "code": YOGURT, "name": "Bílý jogurt, Lucni", "quantity": "150 g", "unit": "g",
              "per_100": { "kcal": 66.0, "fat": 3.0, "fat_high": 3.0 } },
            { "code": CURD, "name": "Jogurt selský, Luční", "quantity": "150 g", "unit": "g",
              "per_100": { "kcal": 66.0, "fat": null, "fat_high": null } },
        ])
    );
    assert_eq!(found["credit"]["name"], "Open Food Facts");
    assert_eq!(found["credit"]["licence"], "ODbL 1.0");

    // Only the words and the name of the app go out, and not in the address.
    let asked = world.products.searches().remove(0);
    assert_eq!(asked.uri.to_string(), "/search");
    let sent: Vec<_> = asked.headers.keys().map(|name| name.as_str()).collect();
    let expected = [
        "user-agent",
        "accept",
        "accept-encoding",
        "host",
        "content-type",
        "content-length",
    ];
    assert!(sent.iter().all(|name| expected.contains(name)), "{sent:?}");
    let agent = asked.headers["user-agent"].to_str().expect("a text");
    assert_eq!(agent, concat!("food/", env!("CARGO_PKG_VERSION")));
    let body = asked.body.as_object().expect("an object");
    let names: Vec<_> = body.keys().map(String::as_str).collect();
    assert_eq!(names, ["q", "langs", "page_size", "fields"]);
    let query = body["q"].as_str().expect("a query");
    assert!(query.starts_with("(lucni OR ") && query.contains("(jogurty OR "));

    // Chosen, it is the same as if its barcode was read.
    world.products.set(YOGURT, yogurt());
    let product = scan(&admin, YOGURT).await;
    assert_eq!(product["product"]["name"], "Bílý jogurt, Luční");
    let entry = eat(&admin, "yogurt-01", YOGURT, 150.0).await.ok();
    assert_eq!(entry["items"][0]["source"], "open_food_facts");
}

#[tokio::test]
async fn the_same_words_are_asked_once_for_everybody() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    world.products.set_found(&[white()]);
    world.products.close();
    let open = async {
        world.products.asked(1).await;
        // Both are waiting by now.
        tokio::time::sleep(Duration::from_millis(50)).await;
        world.products.open();
    };
    let (first, second, ()) = tokio::join!(
        search(&admin, "jogurt lucni"),
        search(&eva, "Jogurt  Lucni"),
        open
    );
    assert_eq!(first["products"][0]["code"], YOGURT);
    assert_eq!(first["products"], second["products"]);
    assert_eq!(search(&eva, "jogurt lucni").await["state"], "found");
    assert_eq!(world.products.searches().len(), 1);
}

#[tokio::test]
async fn nothing_found_is_said_and_remembered() {
    let (world, admin) = World::new().await;
    for _ in 0..3 {
        let answer = search(&admin, "neexistující").await;
        assert_eq!(answer["state"], "not_found");
        assert_eq!(answer["products"], json!([]));
        assert_eq!(answer["credit"], Value::Null);
        assert!(answer["message"].is_string());
    }
    assert_eq!(world.products.searches().len(), 1);
    // The accents make it another question.
    for text in ["cocka", "čočka", "ČOČKA"] {
        assert_eq!(search(&admin, text).await["state"], "not_found");
    }
    assert_eq!(world.products.searches().len(), 3);
    let long = "x".repeat(81);
    for wrong in ["", " % a ~", long.as_str()] {
        let words = json!({ "text": wrong });
        let answer = admin.post("/api/products/search", words).await;
        assert_eq!(answer.status, 422, "{wrong}");
    }
    let words = json!({ "text": "jogurt" });
    let answer = world.visitor().post("/api/products/search", words).await;
    assert_eq!(answer.status, 401);
    assert_eq!(world.products.searches().len(), 3);
}

#[tokio::test]
async fn whatever_they_say_the_app_goes_on() {
    let (world, admin) = World::with(|config| {
        let products = config.products.as_mut().expect("products");
        products.timeout = Duration::from_millis(300);
    })
    .await;
    let elsewhere = World::empty(|_| {}).await;
    let to = format!("{}/search", elsewhere.products.url);
    // Valid, but too large.
    let mut huge = white();
    huge["generic_name"] = json!("x".repeat(200 * 1024));
    let huge = json!({ "hits": [huge] }).to_string();
    let eva = world.user(&admin, "eva").await;
    let users = [&admin, &eva];
    for (at, (say, state)) in [
        (Say::Silence, "unavailable"),
        (Say::Text("{\"hits\": [".to_owned()), "unavailable"),
        (Say::Text("{\"errors\": []}".to_owned()), "unavailable"),
        (Say::Text(huge), "unavailable"),
        (Say::Status(500), "unavailable"),
        (Say::Status(404), "unavailable"),
        (Say::Redirect(to), "unavailable"),
        (Say::Status(429), "busy"),
    ]
    .into_iter()
    .enumerate()
    {
        world.products.set_search(say);
        let answer = timeout(Duration::from_secs(5), search(users[at % 2], "jogurt"))
            .await
            .expect("in time");
        assert_eq!(answer["state"], state, "{at}");
        assert!(answer["message"].is_string());
    }
    assert_eq!(elsewhere.products.searches().len(), 0);
    // They wanted fewer questions, so they get none for a while.
    world.products.set_found(&[white()]);
    assert_eq!(search(&admin, "jogurt").await["state"], "busy");
    assert_eq!(world.products.searches().len(), 8);
    // Barcodes are read all the time.
    world.products.set(YOGURT, yogurt());
    assert_eq!(scan(&admin, YOGURT).await["state"], "found");
}

#[tokio::test]
async fn nobody_searches_too_often() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    world.products.set_found(&[white()]);
    let state = async |user: &User, number: usize| {
        let answer = search(user, &format!("{number}{number}")).await;
        answer["state"].clone()
    };
    for number in 10..15 {
        assert_eq!(state(&admin, number).await, "not_found");
    }
    // One user cannot use up everything.
    assert_eq!(state(&admin, 15).await, "busy");
    for number in 15..18 {
        assert_eq!(state(&eva, number).await, "not_found");
    }
    assert_eq!(state(&eva, 18).await, "busy");
    assert_eq!(world.products.searches().len(), 8);
    // What is known costs nothing.
    assert_eq!(state(&admin, 17).await, "not_found");
}

#[tokio::test]
async fn turned_off_nobody_is_asked() {
    let (world, admin) = World::with(|config| config.products = None).await;
    assert_eq!(
        admin.get("/api/session").await.ok()["product_search"],
        false
    );
    let answer = search(&admin, "jogurt").await;
    assert_eq!(answer["state"], "disabled");
    assert!(answer["message"].is_string());
    assert_eq!(world.products.searches().len(), 0);
}
