//! Fat used to prepare a meal, which no photo shows.

use serde_json::{Value, json};

use crate::world::{Reply, User, World, item, soup};

/// Chicken with 4 g of fat at most, prepared with so much more, as the model
/// says it: all of it is counted in the item.
fn chicken(fat: f64, fat_high: f64) -> Value {
    json!({
        "title": "Kuřecí prsa",
        "items": [
            { "name": "kuřecí prsa", "grams": 150, "kcal": 165.0 + 9.0 * fat, "protein": 34,
              "carbs": 0, "fat": 2.7 + fat, "fat_high": 4.0 + fat_high, "fiber": 0 },
        ],
        "preparation_fat": { "fat": fat, "fat_high": fat_high },
        "flags": [], "confidence": "medium", "question": null, "label": null,
    })
}

async fn estimate(world: &World, user: &User, key: &str, meal: Value) -> Value {
    world.fake.set(Reply::Json(meal));
    let entry = user.eat(key, "oběd").await;
    user.finished("entries", &entry["id"]).await
}

/// How much of it there was in one whole portion.
async fn say(user: &User, entry: &Value, grams: Value) -> Value {
    let body = json!({ "revision": entry["revision"], "grams": grams });
    let path = format!("/api/entries/{}/added-fat", entry["id"]);
    user.post(&path, body).await.ok()
}

/// The body of a change with what the page got.
fn as_shown(entry: &Value) -> Value {
    let names = [
        "revision", "date", "time", "meal", "title", "flags", "items", "portion", "unknown",
    ];
    let fields = names.map(|name| (name.to_owned(), entry[name].clone()));
    Value::Object(fields.into_iter().collect())
}

async fn put(user: &User, entry: &Value, body: Value) -> Value {
    let path = format!("/api/entries/{}", entry["id"]);
    user.put(&path, body).await.ok()
}

async fn correct(world: &World, user: &User, entry: &Value, answer: Value) -> Value {
    world.fake.set(Reply::Json(answer));
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let body = json!({ "revision": entry["revision"], "correction": "jinak" });
    user.post(&path, body).await.ok();
    user.finished("entries", &entry["id"]).await
}

fn fat_of(entry: &Value) -> [&Value; 2] {
    let last = entry["items"].as_array().and_then(|items| items.last());
    let last = last.expect("an item");
    assert_eq!(last["added"], true, "{last}");
    [&last["fat"], &last["fat_high"]]
}

#[tokio::test]
async fn one_tap_says_how_much_fat_it_was() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    assert_eq!(
        entry["items"][1],
        json!({ "name": "tuk z přípravy", "grams": 14.0, "kcal": 54.0, "protein": 0.0, "carbs": 0.0,
                "fat": 6.0, "fat_high": 14.0, "fiber": 0.0, "added": true })
    );
    assert!(entry["items"][0].get("added").is_none());
    let estimated = json!({ "position": 1, "estimate": { "fat": 6.0, "fat_high": 14.0 },
                            "said": null, "grams": null });
    assert_eq!(entry["added_fat"], estimated);
    // It is no more in the chicken, and all together is what the model said.
    let chicken = &entry["items"][0];
    assert_eq!(
        (&chicken["kcal"], &chicken["fat"], &chicken["fat_high"]),
        (&json!(165.0), &json!(2.7), &json!(4.0))
    );
    let totals = &entry["totals"];
    assert_eq!(
        (&totals["kcal"], &totals["fat"], &totals["fat_high"]),
        (&json!(219.0), &json!(8.7), &json!(18.0))
    );
    // Over the limit of a meal by the upper estimate only.
    assert_eq!(entry["verdict"]["level"], "careful");

    let none = say(&admin, &entry, json!(0)).await;
    assert_eq!(none["verdict"]["level"], "ok", "{}", none["verdict"]);
    assert_eq!(none["totals"]["fat_high"], 4.0);
    assert_eq!(fat_of(&none), [0.0, 0.0]);
    assert_eq!(none["items"][1]["grams"], 0.0);
    assert_eq!(
        (&none["added_fat"]["said"], &none["added_fat"]["estimate"]),
        (&json!(0.0), &estimated["estimate"])
    );
    let two_spoons = say(&admin, &none, json!(27)).await;
    assert_eq!(two_spoons["verdict"]["level"], "avoid");
    assert_eq!(fat_of(&two_spoons), [27.0, 27.0]);
    assert_eq!(two_spoons["items"][1]["kcal"], 243.0);
    let left = |entry: &Value| entry["after"]["fat"].as_f64().expect("a number");
    assert_eq!(left(&none) - left(&two_spoons), 27.0);
    let back = say(&admin, &two_spoons, Value::Null).await;
    assert_eq!(back["added_fat"], estimated);
    assert_eq!(back["items"], entry["items"]);
    let spent = &admin.get("/api/session").await.ok()["analyses"]["spent"];
    assert_eq!(spent, &json!(1), "no model was asked");

    let path = format!("/api/entries/{}/added-fat", entry["id"]);
    let body = |revision: &Value, grams: Value| json!({ "revision": revision, "grams": grams });
    let revision = &back["revision"];
    let old = admin.post(&path, body(&entry["revision"], json!(1))).await;
    assert_eq!(old.status, 409);
    for wrong in [json!(-1), json!(101), json!("lžíce")] {
        let answer = admin.post(&path, body(revision, wrong)).await;
        assert_eq!(answer.status, 422);
    }
    let eva = world.user(&admin, "eva").await;
    let foreign = eva.post(&path, body(revision, json!(1))).await;
    assert_eq!(foreign.status, 404);
    let kept = admin.get(&format!("/api/entries/{}", entry["id"])).await;
    assert_eq!(kept.ok(), back);
}

#[tokio::test]
async fn a_meal_without_it_has_nothing_to_say() {
    let (world, admin) = World::new().await;
    for (key, meal) in [
        ("nothing-01", soup()),
        ("nothing-02", chicken(0.0, 0.0)),
        ("nothing-03", chicken(0.3, 0.9)),
    ] {
        let entry = estimate(&world, &admin, key, meal).await;
        assert_eq!(entry["added_fat"], Value::Null);
        assert_eq!(entry["items"].as_array().map(Vec::len), Some(1));
        let path = format!("/api/entries/{}/added-fat", entry["id"]);
        let body = json!({ "revision": entry["revision"], "grams": 5 });
        assert_eq!(admin.post(&path, body).await.status, 422);
        // Nor can a page put it there.
        let mut change = as_shown(&entry);
        let fat = json!({ "name": "tuk z přípravy", "grams": 5, "kcal": 45, "protein": 0, "carbs": 0,
                          "fat": 5, "added": true });
        change["items"] = json!([entry["items"][0], fat]);
        let path = format!("/api/entries/{}", entry["id"]);
        assert_eq!(admin.put(&path, change).await.status, 422);
    }
}

#[tokio::test]
async fn portions_multiply_it_there_and_back() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let mut shown = spoon.clone();
    for portion in [0.5, 0.1, 3.0, 0.3333, 1.0] {
        let mut body = as_shown(&shown);
        body["portion"] = json!(portion);
        // Whatever the page computed for it does not count.
        body["items"][1]["fat"] = json!(77);
        shown = put(&admin, &shown, body).await;
        let said = (4.5_f64 * portion * 10.0).round() / 10.0;
        assert_eq!(fat_of(&shown), [said, said], "{portion}");
        assert_eq!(
            (&shown["added_fat"]["said"], &shown["added_fat"]["grams"]),
            (&json!(said), &json!(4.5))
        );
    }
    assert_eq!(shown["items"][1], spoon["items"][1]);
    assert_eq!(shown["added_fat"], spoon["added_fat"]);

    // At half a portion one says how much there was in all of it.
    let mut body = as_shown(&shown);
    body["portion"] = json!(0.5);
    let half = put(&admin, &shown, body).await;
    assert_eq!(fat_of(&say(&admin, &half, json!(27)).await), [13.5, 13.5]);
}

#[tokio::test]
async fn changed_by_hand_it_is_an_item_as_any_other() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    // Other changes leave it, wherever the page puts it.
    let mut body = as_shown(&entry);
    let bread = item("chléb", 50.0, 120.0, 1.0);
    body["items"] = json!([entry["items"][1], bread, entry["items"][0]]);
    body["title"] = json!("");
    let more = put(&admin, &entry, body).await;
    assert_eq!(
        (&more["added_fat"]["position"], &more["title"]),
        (&json!(2), &json!("chléb"))
    );
    assert_eq!(fat_of(&more), [6.0, 14.0]);

    let mut twice = as_shown(&more);
    twice["items"] = json!([more["items"][0], more["items"][2], more["items"][2]]);
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.put(&path, twice).await.status, 422);

    let mut body = as_shown(&more);
    let fat = body["items"][2].as_object_mut().expect("the fat");
    fat.remove("added");
    fat.insert("fat".to_owned(), json!(10));
    fat.insert("kcal".to_owned(), json!(90));
    let ordinary = put(&admin, &more, body).await;
    assert_eq!(ordinary["added_fat"], Value::Null);
    assert_eq!(ordinary["items"][2]["fat"], 10.0);
    assert!(ordinary["items"][2].get("added").is_none());
    // Fat of one meal says nothing about another one.
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));

    let mut body = as_shown(&more);
    body["revision"] = ordinary["revision"].clone();
    body["items"] = json!([more["items"][0]]);
    let gone = put(&admin, &ordinary, body).await;
    assert_eq!(gone["added_fat"], Value::Null);
}

#[tokio::test]
async fn it_is_nothing_to_remember() {
    let (world, admin) = World::new().await;
    let first = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    say(&admin, &first, json!(13.5)).await;
    // Not even with an own food of that name.
    let food = json!({ "name": "tuk z přípravy", "per_100": {
        "kcal": 900, "protein": 0, "carbs": 0, "fat": 100, "fiber": 0 } });
    admin.post("/api/foods", food).await.ok();
    let second = estimate(&world, &admin, "chicken-02", chicken(6.0, 14.0)).await;
    assert_eq!(second["proposals"], json!([]));
    assert_eq!(second["added_fat"]["said"], Value::Null);
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
    let recent = admin.get("/api/recent").await.ok();
    let items = recent["items"].as_array().expect("items");
    let names: Vec<_> = items.iter().map(|item| &item["name"]).collect();
    assert_eq!(names, ["kuřecí prsa"]);
}

#[tokio::test]
async fn a_new_estimate_forgets_what_was_said_and_waits_for_it() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    let said = say(&admin, &entry, json!(0)).await;
    world.fake.set(Reply::Json(chicken(3.0, 8.0)));
    world.fake.close();
    let id = &entry["id"];
    let again = json!({ "revision": said["revision"], "precise": true });
    let path = format!("/api/entries/{id}/analyse");
    let running = admin.post(&path, again).await.ok();
    let body = json!({ "revision": running["revision"], "grams": 5 });
    let say = format!("/api/entries/{id}/added-fat");
    assert_eq!(admin.post(&say, body).await.status, 409);
    world.fake.open();
    let new = admin.finished("entries", id).await;
    assert_eq!(fat_of(&new), [3.0, 8.0]);
    assert_eq!(new["added_fat"]["said"], Value::Null);
}

#[tokio::test]
async fn a_correction_by_a_sentence_leaves_it_unless_it_is_about_it() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let answer = |fat: Value| {
        let mut answer = chicken(0.0, 0.0);
        answer["title"] = json!("Kuře");
        answer["added_fat"] = fat;
        answer
    };
    let named = correct(&world, &admin, &spoon, answer(Value::Null)).await;
    assert_eq!(named["title"], "Kuře");
    assert_eq!(named["added_fat"], spoon["added_fat"]);
    assert_eq!(named["items"], spoon["items"]);
    // The model got it apart.
    let requests = world.fake.requests();
    let (_, asked) = requests.last().expect("a request");
    let data = asked["messages"][0]["content"][0]["text"].as_str();
    let data: Value = serde_json::from_str(data.expect("a text")).expect("JSON");
    let present = &data["present"];
    assert_eq!(present["added_fat"], json!({ "fat": 4.5, "fat_high": 4.5 }));
    assert_eq!(present["items"].as_array().map(Vec::len), Some(1));

    let none = json!({ "fat": 0, "fat_high": 0 });
    let dry = correct(&world, &admin, &named, answer(none)).await;
    assert_eq!(dry["added_fat"]["said"], 0.0);
    let undo = format!("/api/entries/{}/undo-correction", entry["id"]);
    let undone = json!({ "revision": dry["revision"] });
    let undone = admin.post(&undo, undone).await.ok();
    assert_eq!(undone["added_fat"], spoon["added_fat"]);
    assert_eq!(undone["items"], spoon["items"]);

    // What is said later is not to be lost by the way back.
    let more = json!({ "fat": 8, "fat_high": 12 });
    let more = correct(&world, &admin, &undone, answer(more)).await;
    assert_eq!(fat_of(&more), [8.0, 12.0]);
    assert!(more["before_correction"].is_object());
    let said = say(&admin, &more, json!(1)).await;
    assert_eq!(said["before_correction"], Value::Null);

    // An entry that never had it is corrected as before.
    let soup = estimate(&world, &admin, "soup-00001", soup()).await;
    correct(&world, &admin, &soup, chicken(9.0, 9.0)).await;
    let requests = world.fake.requests();
    let (_, asked) = requests.last().expect("a request");
    assert!(!asked.to_string().contains("added_fat"));
}

#[tokio::test]
async fn copies_have_it_and_recipes_have_an_ingredient() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let path = format!("/api/entries/{}", entry["id"]);
    let copy = json!({ "key": "copy-00001" });
    let copy = admin.post(&format!("{path}/copy"), copy).await.ok();
    assert_eq!(copy["added_fat"], spoon["added_fat"]);
    let days = json!({ "key": "copy-00002", "dates": ["2026-03-01"] });
    let copies = admin.post(&format!("{path}/copies"), days).await.ok();
    let back = say(&admin, &copies[0], Value::Null).await;
    assert_eq!(fat_of(&back), [6.0, 14.0]);

    let kept = json!({ "key": "meal-00001", "entry_id": copies[0]["id"], "title": "Kuře" });
    let kept = admin.post("/api/meals", kept).await.ok();
    let fat = &kept["items"][1];
    assert_eq!(
        (&fat["name"], &fat["fat_high"], fat.get("added")),
        (&json!("tuk z přípravy"), &json!(14.0), None)
    );
    let recipe = json!({ "key": "meal-00002", "items": back["items"], "title": "Hrnec",
                         "flags": [], "portions": 2 });
    let recipe = admin.post("/api/meals", recipe).await.ok();
    assert_eq!(recipe["per_portion"]["fat_high"], 9.0);
    let eat = format!("/api/meals/{}/eat", recipe["id"]);
    let eaten = admin.post(&eat, json!({ "key": "eaten-0001" })).await.ok();
    assert_eq!(eaten["added_fat"], Value::Null);
    assert!(eaten["items"][1].get("added").is_none());

    // None of it is no ingredient.
    let none = say(&admin, &spoon, json!(0)).await;
    let kept = json!({ "key": "meal-00003", "entry_id": entry["id"], "title": "Nasucho" });
    let kept = admin.post("/api/meals", kept).await.ok();
    assert_eq!(kept["items"].as_array().map(Vec::len), Some(1));
    let mut only = as_shown(&none);
    only["items"] = json!([none["items"][1]]);
    let only = put(&admin, &none, only).await;
    let empty = json!({ "key": "meal-00004", "entry_id": only["id"], "title": "Nic" });
    assert_eq!(admin.post("/api/meals", empty).await.status, 422);
    let written = json!({ "key": "entry-0001", "items": none["items"] });
    let written = admin.post("/api/entries", written).await.ok();
    assert_eq!(written["items"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn sums_and_exports_have_it() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken(6.0, 14.0)).await;
    say(&admin, &entry, json!(27)).await;
    let day = entry["date"].as_str().expect("a date");
    let shown = admin.get(&format!("/api/days/{day}")).await.ok();
    assert_eq!(shown["totals"]["fat"], 29.7);
    let period = format!("from={day}&to={day}");
    let csv = admin.get(&format!("/api/export/csv?{period}")).await.text;
    assert!(csv.contains(";tuk z přípravy;27;243;0;0;27;27;0;"), "{csv}");
    let export = admin.get(&format!("/api/export/json?{period}")).await.ok();
    let exported = &export["entries"][0];
    assert_eq!(exported["totals"]["fat"], 29.7);
    assert_eq!(exported["items"][1]["added"], true);
    let sums = admin.get(&format!("/api/statistics?{period}")).await.ok();
    assert_eq!(sums["fat_sources"][0]["fat"], 29.7);
}
