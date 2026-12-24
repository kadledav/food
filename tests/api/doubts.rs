//! Products whose fat cannot be believed: the doubt has to get to everything
//! that is made of them.

use serde_json::{Value, json};

use crate::barcodes::{eat, food, scan};
use crate::products::{Say, YOGURT, product, yogurt};
use crate::world::{User, World};

async fn judged(user: &User, amount: f64) -> Value {
    let path = format!("/api/barcodes/{YOGURT}?flags=&amount={amount}");
    user.get(&path).await.ok()
}

/// The verdict of what is suggested after it was eaten on some days.
async fn suggested(user: &User, amount: f64) -> Value {
    for day in 1..=3 {
        let entry = json!({
            "key": format!("doubt-00{day}"), "date": format!("2026-02-0{day}"), "time": "12:00",
            "flags": [], "items": [{ "code": YOGURT, "grams": amount, "source": "open_food_facts" }],
        });
        user.post("/api/entries", entry).await.ok();
    }
    let suggestions = user.get("/api/suggestions?meal=lunch").await.ok();
    suggestions["suggestions"][0].clone()
}

#[tokio::test]
async fn energy_without_fat_is_told_and_counted() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    // 66 kcal are too much for what it has.
    let light = product("Jogurt", (500.0, "g"), [66.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    let found = scan(&admin, YOGURT).await;
    let per_100 = &found["product"]["per_100"];
    assert_eq!(
        (&per_100["fat"], &per_100["fat_high"]),
        (&json!(0.0), &json!(3.2))
    );
    assert_eq!(found["product"]["doubts"][0]["code"], "more_energy");

    let little = judged(&admin, 100.0).await;
    assert_eq!(little["verdict"]["level"], "careful");
    assert_eq!(little["verdict"]["causes"], json!(["doubt"]));
    let reason = little["verdict"]["reason"].as_str().expect("a sentence");
    assert!(
        reason.contains("3,2 g") && reason.contains("pochybné"),
        "{reason}"
    );
    assert_eq!(little["most"], 470.0);
    let most = judged(&admin, 470.0).await;
    assert_eq!(most["verdict"]["portion"], Value::Null);
    let more = judged(&admin, 471.0).await;
    assert_eq!(more["verdict"]["portion"], 0.75);

    let written = eat(&admin, "light-001", YOGURT, 500.0).await.ok();
    assert_eq!(written["items"][0]["fat_high"], 16.0);
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["totals"]["fat_high"], 16.0);
    let copy = json!({ "key": "light-002", "date": "2026-03-02" });
    let path = format!("/api/entries/{}/copy", written["id"]);
    let copy = admin.post(&path, copy).await.ok();
    assert_eq!(copy["totals"]["fat_high"], 16.0);
    let csv = admin
        .get("/api/export/csv?from=2026-03-01&to=2026-03-01")
        .await;
    assert!(csv.text.contains(";0;16;"), "{}", csv.text);
}

#[tokio::test]
async fn doubted_fat_is_never_suggested_as_fine() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let light = product("Jogurt", (500.0, "g"), [66.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    scan(&admin, YOGURT).await;
    let offered = suggested(&admin, 400.0).await;
    assert_eq!(offered["verdict"]["level"], "careful");
    assert_eq!(offered["totals"]["fat_high"], 12.8);
}

#[tokio::test]
async fn fat_that_cannot_be_right_is_missing() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut biscuits = product("Sušenky", (100.0, "g"), [300.0, 5.0, 20.0, 0.0]);
    biscuits["nutrition"]["aggregated_set"]["nutrients"]["saturated-fat"]["value"] = json!(15);
    let mut zeros = product("Nic", (100.0, "g"), [0.0; 4]);
    zeros["nutrition"]["aggregated_set"]["nutrients"]["salt"] = Value::Null;
    let mut serving = product("Porce", (100.0, "g"), [120.0, 2.0, 15.0, 6.0]);
    serving["nutrition"]["aggregated_set"]["per"] = json!("serving");
    let codes = [YOGURT, "4006381333931", "8590000000022"];
    for (code, (product, doubt)) in codes.into_iter().zip([
        (biscuits, "saturated_fat"),
        (zeros, "empty"),
        (serving, "not_per_100"),
    ]) {
        world.products.set(code, Say::Product(product));
        let found = scan(&admin, code).await;
        assert_eq!(found["product"]["doubts"][0]["code"], doubt);
        let per_100 = &found["product"]["per_100"];
        assert_eq!(
            (&per_100["fat"], &per_100["fat_high"]),
            (&Value::Null, &Value::Null)
        );
        assert_eq!(
            (&found["verdict"], &found["most"]),
            (&Value::Null, &Value::Null)
        );
        assert!(
            found["message"]
                .as_str()
                .is_some_and(|text| text.contains("tuk"))
        );
        assert_eq!(eat(&admin, "missing-1", code, 100.0).await.status, 422);
    }
}

#[tokio::test]
async fn prepared_food_may_be_much_fatter_in_its_package() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut soup = product("Polévka", (60.0, "g"), [40.0, 1.0, 6.0, 1.4]);
    soup["nutrition"]["aggregated_set"]["preparation"] = json!("prepared");
    world.products.set(YOGURT, Say::Product(soup));
    scan(&admin, YOGURT).await;
    let found = judged(&admin, 60.0).await;
    // 1.4 of 8.4 g are fat when there is no water.
    assert_eq!(found["product"]["per_100"]["fat_high"], 17.2);
    assert_eq!(
        (&found["most"], &found["verdict"]["level"]),
        (&Value::Null, &json!("careful"))
    );
    let offered = suggested(&admin, 60.0).await;
    assert_eq!(offered["verdict"]["level"], "careful");
    assert_eq!(offered["totals"]["fat_high"], 10.3);
}

#[tokio::test]
async fn fat_that_vanished_from_a_known_product_is_doubted() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let sql = "UPDATE product SET fetched = fetched - ?1, checked = checked - ?1";
    database.execute(sql, [40 * 24 * 3600]).expect("older");
    let light = product("Bílý jogurt", (150.0, "g"), [38.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    let found = scan(&admin, YOGURT).await;
    assert_eq!(found["product"]["doubts"][0]["code"], "fat_fell");
    let per_100 = &found["product"]["per_100"];
    assert_eq!(
        (&per_100["fat"], &per_100["fat_high"]),
        (&json!(0.0), &json!(3.0))
    );
    assert_eq!(judged(&admin, 100.0).await["verdict"]["level"], "careful");
}

#[tokio::test]
async fn an_own_food_is_judged_by_its_upper_estimate() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let mut own = food("Domácí sýr", 5.0, &[YOGURT]);
    own["per_100"]["fat_high"] = json!(20.0);
    own["per_100"]["kcal"] = json!(200);
    admin.post("/api/foods", own).await.ok();
    let found = judged(&admin, 100.0).await;
    assert_eq!(found["product"]["per_100"]["fat_high"], 20.0);
    assert_eq!(
        (&found["most"], &found["item"]["fat_high"]),
        (&json!(75.0), &json!(20.0))
    );
    assert_eq!(found["verdict"]["causes"], json!(["meal"]));
}
