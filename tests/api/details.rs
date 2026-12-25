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

/// A meal with much of them is judged as the same one without them.
#[tokio::test]
async fn they_say_nothing_about_a_meal_and_its_day() {
    let judged = async |details: [Value; 3]| {
        let (_world, admin) = World::new().await;
        let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": true } });
        let change = json!({ "revision": 0, "profile": profile });
        admin.put("/api/profile", change).await.ok();
        for (key, fat) in [("verdict-01", 12.0), ("verdict-02", 45.0)] {
            let meal = json!([detailed("sýr", fat, details.clone())]);
            admin.post("/api/entries", entry(key, meal)).await.ok();
        }
        let day = admin.get(&format!("/api/days/{DAY}")).await.ok();
        let verdicts = day["entries"].as_array().expect("entries").iter();
        let verdicts: Vec<_> = verdicts.map(|entry| entry["verdict"].clone()).collect();
        assert!(verdicts.iter().all(|verdict| !verdict.is_null()), "{day}");
        let parts = ["diet", "energy", "meals", "now", "target"].map(|name| day[name].clone());
        assert!(!parts[0].is_null(), "{day}");
        (verdicts, parts)
    };
    let without = judged([Value::Null, Value::Null, Value::Null]).await;
    let much = judged([json!(12), json!(30), json!(20)]).await;
    assert_eq!(without, much);
}

/// A page that is open since before they were there does not send them. Then
/// they stay with what is the same; only a `null` says that nobody knows them.
#[tokio::test]
async fn a_page_that_does_not_know_them_does_not_drop_them() {
    let (_world, admin) = World::new().await;
    let cheese = detailed("eidam", 20.0, [json!(12), json!(1), json!(2.4)]);
    let bread = detailed("chléb", 2.0, [json!(0.4), Value::Null, json!(1.1)]);
    let written = entry("old-page-1", json!([cheese, bread]));
    let mut now = admin.post("/api/entries", written).await.ok();
    let path = format!("/api/entries/{}", now["id"]);
    let change = async |now: &Value, items: Value| {
        let mut changed = entry("", items);
        changed["revision"] = now["revision"].clone();
        admin.put(&path, changed).await.ok()
    };
    let items = |now: &Value| [now["items"][0].clone(), now["items"][1].clone()];
    let each = |now: &Value| items(now).map(|item| of(&item)[0].clone());

    // As they are, and in another order with something new.
    let [cheese, bread] = items(&now).map(silent);
    now = change(&now, json!([cheese, bread])).await;
    assert_eq!(
        each(&now),
        [json!([12.0, 1.0, 2.4]), json!([0.4, null, 1.1])]
    );
    let new = item("rajče", 100.0, 20.0, 0.2);
    now = change(&now, json!([bread, cheese, new])).await;
    assert_eq!(
        each(&now),
        [json!([0.4, null, 1.1]), json!([12.0, 1.0, 2.4])]
    );
    assert_eq!(of(&now["items"][2])[0], json!([null, null, null]));

    // Half of it has half of them.
    let mut half = cheese.clone();
    for name in ["grams", "kcal", "protein", "carbs", "fat", "fat_high"] {
        half[name] = json!(half[name].as_f64().expect("a number") / 2.0);
    }
    now = change(&now, json!([half, bread])).await;
    assert_eq!(
        each(&now),
        [json!([6.0, 0.5, 1.2]), json!([0.4, null, 1.1])]
    );

    // `null` is an answer, one by one. So is a number.
    let mut said = items(&now)[0].clone();
    said["saturated_fat"] = Value::Null;
    said["sugars"] = json!(0.7);
    said.as_object_mut().expect("an item").remove("salt");
    now = change(&now, json!([said, bread])).await;
    assert_eq!(each(&now)[0], json!([null, 0.7, 1.2]));

    // Another fat, another food: what it had says nothing about it.
    let mut fatter = silent(items(&now)[1].clone());
    fatter["fat"] = json!(15);
    fatter["fat_high"] = json!(15);
    now = change(&now, json!([said, fatter])).await;
    assert_eq!(each(&now)[1], json!([null, null, null]));
}

/// `value` as a page sends it that does not know them.
fn silent(mut value: Value) -> Value {
    for name in ["saturated_fat", "sugars", "salt"] {
        value.as_object_mut().expect("an object").remove(name);
    }
    value
}

fn curd() -> Value {
    json!({ "name": "Tvaroh", "flags": [], "per_100": { "kcal": 100, "protein": 12, "carbs": 4, "fat": 4,
        "saturated_fat": 2.5, "sugars": 3.9, "salt": 0.08 } })
}

#[tokio::test]
async fn an_own_food_keeps_them_only_while_it_is_the_same() {
    let (_world, admin) = World::new().await;
    let mut food = admin.post("/api/foods", curd()).await.ok();
    let path = format!("/api/foods/{}", food["id"]);
    let known = json!([[2.5, 3.9, 0.08], null]);
    let unknown = json!([[null, null, null], null]);
    let nuts = json!({ "kcal": 654, "protein": 15, "carbs": 7, "fat": 65, "fiber": 7 });
    for (what, name, per_100, details) in [
        ("only flags", "Tvaroh", curd()["per_100"].clone(), &known),
        ("another food", "Vlašské ořechy", nuts.clone(), &unknown),
        ("other values", "Tvaroh", nuts, &unknown),
        (
            "another name",
            "Tavený sýr",
            curd()["per_100"].clone(),
            &unknown,
        ),
    ] {
        let mut whole = curd();
        whole["revision"] = food["revision"].clone();
        food = admin.put(&path, whole).await.ok();
        assert_eq!(of(&food["per_100"]), known);
        let changed = json!({ "name": name, "per_100": silent(per_100), "flags": ["spicy"], "revision": food["revision"] });
        food = admin.put(&path, changed).await.ok();
        assert_eq!(of(&food["per_100"]), *details, "{what}");
    }
}

/// An item with an own food behind it, whose amount and details change at once.
#[tokio::test]
async fn what_is_said_holds_for_another_amount_too() {
    let (_world, admin) = World::new().await;
    let food = admin.post("/api/foods", curd()).await.ok();
    let of_food = entry(
        "amount-001",
        json!([{ "food_id": food["id"], "grams": 100 }]),
    );
    let mut now = admin.post("/api/entries", of_food).await.ok();
    let path = format!("/api/entries/{}", now["id"]);
    let change = async |now: &Value, item: Value| {
        let mut changed = entry("", json!([item]));
        changed["revision"] = now["revision"].clone();
        admin.put(&path, changed).await.ok()
    };
    let times = |now: &Value, factor: f64| {
        let mut item = now["items"][0].clone();
        for (_, value) in item.as_object_mut().expect("an item") {
            if let Some(number) = value.as_f64() {
                *value = json!(number * factor);
            }
        }
        item
    };
    // Only the amount: counted from the food, whoever sends it.
    now = change(&now, times(&now, 2.0)).await;
    assert_eq!(of(&now["items"][0])[0], json!([5.0, 7.8, 0.16]));
    now = change(&now, silent(times(&now, 0.5))).await;
    assert_eq!(of(&now["items"][0])[0], json!([2.5, 3.9, 0.08]));

    let mut item = times(&now, 2.0);
    item["saturated_fat"] = Value::Null;
    item["salt"] = Value::Null;
    now = change(&now, item).await;
    assert_eq!(of(&now["items"][0])[0], json!([null, 7.8, null]));
    assert_eq!(now["items"][0]["source"], "own_food");
    // Nobody fills it again, not even for a page that does not know it.
    now = change(&now, times(&now, 0.5)).await;
    assert_eq!(of(&now["items"][0])[0], json!([null, 3.9, null]));
    now = change(&now, silent(times(&now, 3.0))).await;
    assert_eq!(of(&now["items"][0])[0], json!([null, 11.7, null]));
    // A number that is new there holds as well.
    let mut item = times(&now, 0.5);
    item["salt"] = json!(1.5);
    now = change(&now, item).await;
    assert_eq!(of(&now["items"][0])[0], json!([null, 5.9, 1.5]));
}

/// What a food does not say any more was still eaten with it.
#[tokio::test]
async fn another_amount_keeps_what_its_food_has_lost() {
    let (_world, admin) = World::new().await;
    let food = admin.post("/api/foods", curd()).await.ok();
    let items = json!([{ "food_id": food["id"], "grams": 100 }]);
    let written = admin
        .post("/api/entries", entry("lost-salt-1", items))
        .await;
    let written = written.ok();
    let mut without = curd();
    without["revision"] = food["revision"].clone();
    without["per_100"]["salt"] = Value::Null;
    let path = format!("/api/foods/{}", food["id"]);
    assert_eq!(
        of(&admin.put(&path, without).await.ok()["per_100"])[0],
        json!([2.5, 3.9, null])
    );

    let mut twice = silent(written["items"][0].clone());
    for name in ["grams", "kcal", "protein", "carbs", "fat", "fat_high"] {
        twice[name] = json!(twice[name].as_f64().expect("a number") * 2.0);
    }
    let mut changed = entry("", json!([twice]));
    changed["revision"] = written["revision"].clone();
    let path = format!("/api/entries/{}", written["id"]);
    let now = admin.put(&path, changed).await.ok();
    assert_eq!(of(&now["items"][0])[0], json!([5.0, 7.8, 0.16]));
    assert_eq!(now["items"][0]["source"], "own_food");
}

#[tokio::test]
async fn two_of_the_same_name_keep_their_own() {
    let (_world, admin) = World::new().await;
    let fat = detailed("sýr", 20.0, [json!(12), json!(1), json!(2.4)]);
    let salty = detailed("sýr", 20.0, [json!(5), Value::Null, json!(0.9)]);
    let two = entry("same-name-1", json!([fat, salty]));
    let written = admin.post("/api/entries", two).await.ok();
    let items = |entry: &Value| [0, 1].map(|at| entry["items"][at].clone());
    let mut again = entry("", json!(items(&written).map(silent)));
    again["revision"] = written["revision"].clone();
    let path = format!("/api/entries/{}", written["id"]);
    let again = admin.put(&path, again).await.ok();
    assert_eq!(items(&again), items(&written));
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
