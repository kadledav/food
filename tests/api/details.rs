//! Saturated fat, sugars and salt: shown, never counted with, and never zero
//! only because nobody knows them.

use serde_json::{Value, json};

use crate::products::{YOGURT, yogurt};
use crate::world::{Reply, World, item, soup};

const DAY: &str = "2026-03-01";

/// An item with these three, `null` for an unknown one.
fn detailed(name: &str, fat: f64, details: [Value; 3]) -> Value {
    let mut item = item(name, 200.0, 300.0, fat);
    item["carbs"] = json!(30);
    let [saturated_fat, sugars, salt] = details;
    (item["saturated_fat"], item["sugars"], item["salt"]) = (saturated_fat, sugars, salt);
    item
}

fn entry(key: &str, items: Value) -> Value {
    json!({ "key": key, "date": DAY, "time": "12:00", "title": "Oběd", "flags": [], "items": items })
}

/// Also what is known only partly.
fn of(values: &Value) -> Value {
    let names = ["saturated_fat", "sugars", "salt"].map(|name| values[name].clone());
    json!([names, values["at_least"]])
}

#[tokio::test]
async fn what_is_unknown_in_a_sum_is_said() {
    let (_world, admin) = World::new().await;
    let goulash = detailed("guláš", 18.0, [json!(7.2), json!(3), json!(2.34)]);
    let bread = detailed("chléb", 2.0, [json!(0.4), Value::Null, json!(1.1)]);
    let whole = admin.post("/api/entries", entry("details-01", json!([goulash, bread])));
    let whole = whole.await.ok();
    let known = json!([[7.6, 3.0, 3.44], ["sugars"]]);
    assert_eq!(of(&whole["totals"]), known);
    assert_eq!(of(&whole["items"][1]), json!([[0.4, null, 1.1], null]));
    let day = async || admin.get(&format!("/api/days/{DAY}")).await.ok();
    assert_eq!(of(&day().await["totals"]), known);

    // A page or a queue of an older version does not send them: accepted, and unknown.
    let older = entry("details-02", json!([item("rohlík", 43.0, 125.0, 1.0)]));
    let older = admin.post("/api/entries", older).await.ok();
    assert_eq!(of(&older["totals"]), json!([[null, null, null], null]));
    let all = json!(["saturated_fat", "sugars", "salt"]);
    assert_eq!(of(&day().await["totals"]), json!([[7.6, 3.0, 3.44], all]));
    // Nothing eaten has nothing of them, which is no secret.
    let empty = admin.get("/api/days/2026-03-02").await.ok();
    assert_eq!(of(&empty["totals"]), json!([[0.0, 0.0, 0.0], null]));

    // They say nothing about the meal: its verdict is as without them.
    let period = format!("from={DAY}&to={DAY}");
    let csv = admin.get(&format!("/api/export/csv?{period}")).await.text;
    let lines: Vec<_> = csv.lines().collect();
    assert!(lines[0].ends_with(";Pas (cm);Nasycené tuky (g);Cukry (g);Sůl (g)"));
    assert!(lines[1].ends_with(";;7,2;3;2,34"), "{}", lines[1]);
    assert!(lines[2].ends_with(";;0,4;;1,1"), "{}", lines[2]);
    assert!(lines[3].ends_with(";;;;"), "{}", lines[3]);
    let json = admin.get(&format!("/api/export/json?{period}")).await.ok();
    assert_eq!(of(&json["entries"][0]["totals"]), known);
}

#[tokio::test]
async fn they_follow_portions_copies_and_recipes() {
    let (_world, admin) = World::new().await;
    let goulash = detailed("guláš", 18.0, [json!(7), json!(3), json!(2.3)]);
    let written = admin
        .post("/api/entries", entry("portion-01", json!([goulash])))
        .await
        .ok();
    let copy = json!({ "key": "portion-02", "date": "2026-03-02" });
    let path = format!("/api/entries/{}/copy", written["id"]);
    let copy = admin.post(&path, copy).await.ok();
    assert_eq!(of(&copy["totals"]), json!([[7.0, 3.0, 2.3], null]));

    let pot = json!({ "key": "portion-03", "title": "Hrnec", "portions": 4, "cooked_grams": 1000, "unknown": [], "flags": [],
        "items": [goulash, detailed("rýže", 1.0, [Value::Null, json!(1), json!(0)])] });
    let pot = admin.post("/api/meals", pot).await.ok();
    assert_eq!(
        of(&pot["per_portion"]),
        json!([[1.8, 1.1, 0.57], ["saturated_fat"]])
    );
    assert_eq!(
        of(&pot["per_100"]),
        json!([[0.7, 0.4, 0.23], ["saturated_fat"]])
    );
    let path = format!("/api/meals/{}/eat", pot["id"]);
    let eaten = json!({ "key": "portion-04", "date": DAY, "portion": 2 });
    let eaten = admin.post(&path, eaten).await.ok();
    assert_eq!(
        of(&eaten["totals"]),
        json!([[3.5, 2.0, 1.15], ["saturated_fat"]])
    );

    let mut curd = json!({ "name": "Tvaroh", "flags": [], "per_100": { "kcal": 100, "protein": 12, "carbs": 4, "fat": 4,
        "saturated_fat": 2.5, "sugars": 3.9, "salt": 0.08 } });
    let food = admin.post("/api/foods", curd.clone()).await.ok();
    assert_eq!(of(&food["per_100"]), json!([[2.5, 3.9, 0.08], null]));
    let part = entry(
        "portion-05",
        json!([{ "food_id": food["id"], "grams": 150 }]),
    );
    let part = admin.post("/api/entries", part).await.ok();
    assert_eq!(of(&part["totals"]), json!([[3.8, 5.9, 0.12], null]));
    curd["revision"] = food["revision"].clone();
    curd["per_100"]["sugars"] = Value::Null;
    let path = format!("/api/foods/{}", food["id"]);
    let food = admin.put(&path, curd).await.ok();
    assert_eq!(of(&food["per_100"]), json!([[2.5, null, 0.08], null]));
}

#[tokio::test]
async fn impossible_ones_are_refused() {
    let (_world, admin) = World::new().await;
    let null = || Value::Null;
    for (n, details, says) in [
        (0, [json!(12), null(), null()], "Nasycených tuků"),
        (1, [null(), json!(32), null()], "Cukrů"),
        (2, [null(), null(), json!(-0.1)], "záporné"),
        (3, [null(), json!(-1), null()], "záporné"),
        (4, [null(), null(), json!(300)], "víc než samo jídlo"),
    ] {
        let wrong = entry(
            &format!("wrong-{n:04}"),
            json!([detailed("x", 10.0, details)]),
        );
        let answer = admin.post("/api/entries", wrong).await;
        assert_eq!(answer.status, 422);
        assert!(answer.text.contains(says), "{n}: {}", answer.text);
    }
    // What a label only rounds is put right.
    let rounded = detailed("x", 10.0, [json!(10.4), json!(30.4), null()]);
    let rounded = admin.post("/api/entries", entry("wrong-0005", json!([rounded])));
    let rounded = rounded.await.ok();
    assert_eq!(of(&rounded["totals"]), json!([[10.0, 30.0, null], null]));
}

#[tokio::test]
async fn products_and_estimates_bring_them() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    let found = admin.get(&format!("/api/barcodes/{YOGURT}")).await.ok();
    assert_eq!(found["product"]["per_100"]["saturated_fat"], 1.5);
    let eaten = entry("product-01", json!([{ "code": YOGURT, "grams": 150 }]));
    let eaten = admin.post("/api/entries", eaten).await.ok();
    assert_eq!(of(&eaten["items"][0]), json!([[2.3, null, 0.15], null]));

    // One of the estimate cannot be: it is unknown, and the meal is as good as before.
    let mut meal = soup();
    meal["items"][0]["saturated_fat"] = json!(500);
    meal["items"][0]["sugars"] = json!(2.5);
    meal["items"][0]["salt"] = Value::Null;
    world.fake.set(Reply::Json(meal));
    let id = admin.eat("estimate-01", "polévka").await["id"].clone();
    let estimated = admin.finished("entries", &id).await;
    assert_eq!(estimated["analysis"]["state"], "done");
    assert_eq!(of(&estimated["items"][0]), json!([[null, 2.5, null], null]));

    // A correction that does not say them of what it left keeps them.
    let mut corrected = soup();
    let items = corrected["items"].as_array_mut().expect("items");
    items.push(
        json!({ "name": "máslo", "grams": 10, "kcal": 75, "protein": 0, "carbs": 0, "fat": 8,
                      "fat_high": 8, "fiber": 0, "saturated_fat": 5, "sugars": 0, "salt": 0 }),
    );
    world.fake.set(Reply::Json(corrected));
    let path = format!("/api/entries/{id}/analyse");
    let sentence = json!({ "revision": estimated["revision"], "correction": "s máslem" });
    admin.post(&path, sentence).await.ok();
    let corrected = admin.finished("entries", &id).await;
    assert_eq!(corrected["items"][0]["sugars"], 2.5);
    assert_eq!(
        of(&corrected["totals"]),
        json!([[5.0, 2.5, null], ["saturated_fat"]])
    );
}
