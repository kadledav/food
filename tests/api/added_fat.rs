//! Oil, butter or a dressing that the user adds to a meal.

use serde_json::{Value, json};

use crate::world::{Reply, User, World, item, soup};

fn chicken() -> Value {
    json!({
        "title": "Kuřecí prsa",
        "items": [
            { "name": "kuřecí prsa", "grams": 150, "kcal": 165, "protein": 34,
              "carbs": 0, "fat": 2.7, "fat_high": 4, "fiber": 0 },
        ],
        "flags": [], "confidence": "medium", "question": null, "label": null,
    })
}

async fn estimate(world: &World, user: &User, key: &str, meal: Value) -> Value {
    world.fake.set(Reply::Json(meal));
    let entry = user.eat(key, "oběd").await;
    user.finished("entries", &entry["id"]).await
}

/// So much of it in one whole portion.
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
async fn one_tap_adds_it_changes_it_and_takes_it_back() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    assert_eq!(entry["added_fat"], Value::Null);
    assert_eq!(entry["verdict"]["level"], "ok", "{}", entry["verdict"]);

    let spoon = say(&admin, &entry, json!(13.5)).await;
    assert_eq!(spoon["added_fat"], json!({ "position": 1, "grams": 13.5 }));
    assert_eq!(
        spoon["items"][1],
        json!({ "name": "tuk navíc", "grams": 13.5, "kcal": 122.0, "protein": 0.0,
                "carbs": 0.0, "fat": 13.5, "fat_high": 13.5, "fiber": 0.0,
                "saturated_fat": 1.9, "sugars": 0.0, "salt": 0.0, "added": true })
    );
    // The rest stays as it was estimated.
    assert_eq!(spoon["items"][0], entry["items"][0]);
    let totals = &spoon["totals"];
    assert_eq!(
        (&totals["kcal"], &totals["fat"], &totals["fat_high"]),
        (&json!(287.0), &json!(16.2), &json!(17.5))
    );
    assert_ne!(spoon["verdict"]["level"], "ok");
    // Another amount replaces it.
    let two_spoons = say(&admin, &spoon, json!(27)).await;
    assert_eq!(two_spoons["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(two_spoons["verdict"]["level"], "avoid");
    let left = |entry: &Value| entry["after"]["fat"].as_f64().expect("a number");
    assert_eq!(left(&entry) - left(&two_spoons), 27.0);

    let back = say(&admin, &two_spoons, Value::Null).await;
    for name in ["added_fat", "items", "totals", "verdict", "after"] {
        assert_eq!(back[name], entry[name], "{name}");
    }
    let none = say(&admin, &back, json!(0)).await;
    assert_eq!(none["items"], entry["items"]);
    let spent = &admin.get("/api/session").await.ok()["analyses"]["spent"];
    assert_eq!(spent, &json!(1), "no model was asked");

    let path = format!("/api/entries/{}/added-fat", entry["id"]);
    let body = |revision: &Value, grams: Value| json!({ "revision": revision, "grams": grams });
    let revision = &none["revision"];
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
    assert_eq!(kept.ok(), none);
}

#[tokio::test]
async fn it_goes_to_every_entry_with_items() {
    let (world, admin) = World::new().await;
    let bread = json!({ "key": "written-01", "items": [item("chléb", 50.0, 120.0, 1.0)] });
    let bread = admin.post("/api/entries", bread).await.ok();
    // A page puts it there only by its own request.
    let mut change = as_shown(&bread);
    let fat = json!({ "name": "tuk navíc", "grams": 5, "kcal": 45, "protein": 0, "carbs": 0,
                      "fat": 5, "added": true });
    change["items"] = json!([bread["items"][0], fat]);
    let path = format!("/api/entries/{}", bread["id"]);
    assert_eq!(admin.put(&path, change).await.status, 422);
    let butter = say(&admin, &bread, json!(8)).await;
    assert_eq!(fat_of(&butter), [8.0, 8.0]);

    // Fat alone would look like the values of all of the meal.
    let nothing = estimate(&world, &admin, "nothing-01", json!("?")).await;
    assert_eq!(nothing["items"], json!([]));
    let path = format!("/api/entries/{}/added-fat", nothing["id"]);
    let body = json!({ "revision": nothing["revision"], "grams": 5 });
    assert_eq!(admin.post(&path, body).await.status, 422);
}

#[tokio::test]
async fn portions_multiply_it_there_and_back() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let mut shown = spoon.clone();
    for portion in [0.5, 0.1, 3.0, 0.3333, 1.0] {
        let mut body = as_shown(&shown);
        body["portion"] = json!(portion);
        // Whatever the page computed for it does not count.
        body["items"][1]["fat"] = json!(77);
        shown = put(&admin, &shown, body).await;
        let fat = (4.5_f64 * portion * 10.0).round() / 10.0;
        assert_eq!(fat_of(&shown), [fat, fat], "{portion}");
        assert_eq!(shown["added_fat"], spoon["added_fat"]);
    }
    assert_eq!(shown["items"][1], spoon["items"][1]);

    // At half a portion one says how much there was in all of it.
    let mut body = as_shown(&shown);
    body["portion"] = json!(0.5);
    let half = put(&admin, &shown, body).await;
    assert_eq!(fat_of(&say(&admin, &half, json!(27)).await), [13.5, 13.5]);
}

#[tokio::test]
async fn changed_by_hand_it_is_an_item_as_any_other() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let entry = say(&admin, &entry, json!(4.5)).await;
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
    assert_eq!(fat_of(&more), [4.5, 4.5]);

    let mut twice = as_shown(&more);
    twice["items"] = json!([more["items"][0], more["items"][2], more["items"][2]]);
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.put(&path, twice).await.status, 422);

    let mut body = as_shown(&more);
    let fat = body["items"][2].as_object_mut().expect("the fat");
    fat.remove("added");
    fat.insert("grams".to_owned(), json!(10));
    fat.insert("fat".to_owned(), json!(10));
    fat.insert("fat_high".to_owned(), json!(10));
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
async fn a_page_that_says_how_much_it_means_gets_that() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(5)).await;
    let mut body = as_shown(&spoon);
    body["added_fat"] = spoon["added_fat"].clone();
    // Meanwhile another window has made it 10 g, and then taken it back.
    let more = say(&admin, &spoon, json!(10)).await;
    body["revision"] = more["revision"].clone();
    let five = put(&admin, &more, body.clone()).await;
    assert_eq!(five["added_fat"], spoon["added_fat"]);
    let none = say(&admin, &five, Value::Null).await;
    assert_eq!(none["added_fat"], Value::Null);
    body["revision"] = none["revision"].clone();
    body["portion"] = json!(0.5);
    let half = put(&admin, &none, body.clone()).await;
    assert_eq!(half["added_fat"], spoon["added_fat"]);
    assert_eq!(fat_of(&half), [2.5, 2.5]);

    body["revision"] = half["revision"].clone();
    body["added_fat"] = json!({ "grams": 101 });
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.put(&path, body.clone()).await.status, 422);
    // Without its item it is gone, whatever is said about it.
    body["added_fat"] = json!({ "grams": 5 });
    body["items"] = json!([spoon["items"][0]]);
    let gone = put(&admin, &half, body).await;
    assert_eq!(gone["added_fat"], Value::Null);
}

#[tokio::test]
async fn alone_in_a_meal_it_changes_but_does_not_leave_it_empty() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(5)).await;
    let mut body = as_shown(&spoon);
    body["items"] = json!([spoon["items"][1]]);
    let alone = put(&admin, &spoon, body).await;
    assert_eq!(alone["items"].as_array().map(Vec::len), Some(1));

    let more = say(&admin, &alone, json!(10)).await;
    assert_eq!(fat_of(&more), [10.0, 10.0]);
    let path = format!("/api/entries/{}/added-fat", more["id"]);
    let nothing = json!({ "revision": more["revision"], "grams": null });
    let refused = admin.post(&path, nothing).await;
    assert_eq!(refused.status, 422);
    assert!(
        refused.text.contains("Smaž celý záznam."),
        "{}",
        refused.text
    );
}

#[tokio::test]
async fn it_is_nothing_to_remember() {
    let (world, admin) = World::new().await;
    let first = estimate(&world, &admin, "chicken-01", chicken()).await;
    say(&admin, &first, json!(13.5)).await;
    // Not even with an own food of that name.
    let food = json!({ "name": "tuk navíc", "per_100": {
        "kcal": 900, "protein": 0, "carbs": 0, "fat": 100, "fiber": 0 } });
    admin.post("/api/foods", food).await.ok();
    let second = estimate(&world, &admin, "chicken-02", chicken()).await;
    assert_eq!(second["proposals"], json!([]));
    assert_eq!(second["added_fat"], Value::Null);
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
    let recent = admin.get("/api/recent").await.ok();
    let items = recent["items"].as_array().expect("items");
    let names: Vec<_> = items.iter().map(|item| &item["name"]).collect();
    assert_eq!(names, ["kuřecí prsa"]);
}

#[tokio::test]
async fn a_new_estimate_leaves_it_and_it_waits_for_one() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    world.fake.set(Reply::Json(soup()));
    world.fake.close();
    let id = &entry["id"];
    let again = json!({ "revision": spoon["revision"], "precise": true });
    let path = format!("/api/entries/{id}/analyse");
    let running = admin.post(&path, again).await.ok();
    let body = json!({ "revision": running["revision"], "grams": 5 });
    let say = format!("/api/entries/{id}/added-fat");
    assert_eq!(admin.post(&say, body).await.status, 409);
    world.fake.open();
    let new = admin.finished("entries", id).await;
    assert_ne!(new["items"][0], spoon["items"][0]);
    assert_eq!(new["items"][1], spoon["items"][1]);
    assert_eq!(new["added_fat"], spoon["added_fat"]);
}

#[tokio::test]
async fn a_correction_by_a_sentence_has_it_as_an_ingredient() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let answer = |fat: f64| {
        let mut answer = chicken();
        answer["title"] = json!("Kuře");
        if fat > 0.0 {
            let items = answer["items"].as_array_mut().expect("items");
            items.push(
                json!({ "name": "tuk navíc", "grams": fat, "kcal": 9.0 * fat,
                "protein": 0, "carbs": 0, "fat": fat, "fat_high": fat, "fiber": 0 }),
            );
        }
        answer
    };
    let named = correct(&world, &admin, &spoon, answer(4.5)).await;
    assert_eq!(named["title"], "Kuře");
    assert_eq!(named["added_fat"], spoon["added_fat"]);
    assert_eq!(named["items"], spoon["items"]);
    let requests = world.fake.requests();
    let (_, asked) = requests.last().expect("a request");
    let data = asked["messages"][0]["content"][0]["text"].as_str();
    let data: Value = serde_json::from_str(data.expect("a text")).expect("JSON");
    let told = &data["present"]["items"][1];
    assert_eq!(
        (&told["name"], &told["fat"], told.get("added")),
        (&json!("tuk navíc"), &json!(4.5), None)
    );

    let half = correct(&world, &admin, &named, answer(2.3)).await;
    assert_eq!(half["added_fat"]["grams"], 2.3);
    let dry = correct(&world, &admin, &half, answer(0.0)).await;
    assert_eq!(dry["added_fat"], Value::Null);
    assert_eq!(dry["items"].as_array().map(Vec::len), Some(1));
    let undo = format!("/api/entries/{}/undo-correction", entry["id"]);
    let undone = json!({ "revision": dry["revision"] });
    let undone = admin.post(&undo, undone).await.ok();
    assert_eq!(undone["added_fat"], half["added_fat"]);
    assert_eq!(undone["items"], half["items"]);

    // What is said later is not to be lost by the way back.
    let more = correct(&world, &admin, &undone, answer(9.0)).await;
    assert!(more["before_correction"].is_object());
    let said = say(&admin, &more, json!(1)).await;
    assert_eq!(said["before_correction"], Value::Null);
}

#[tokio::test]
async fn it_is_there_twice_only_when_a_correction_brings_fat_of_its_own() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let fat = |name: &str| {
        json!({ "name": name, "grams": 4.5, "kcal": 41, "protein": 0, "carbs": 0,
                "fat": 4.5, "fat_high": 4.5, "fiber": 0 })
    };
    // Twice as much of the chicken, and these beside it.
    let with = |others: &[Value]| {
        let mut answer = chicken();
        let items = answer["items"].as_array_mut().expect("items");
        items[0]["fat"] = json!(5.4);
        items[0]["fat_high"] = json!(8);
        items.extend_from_slice(others);
        answer
    };
    // The added one is among the items under its own name.
    let more = correct(&world, &admin, &spoon, with(&[fat("tuk navíc")])).await;
    assert_eq!(more["added_fat"], spoon["added_fat"]);
    assert_eq!(more["before_correction"]["fat_twice"], false, "{more}");

    let butter = with(&[fat("tuk navíc"), fat("máslo")]);
    let butter = correct(&world, &admin, &more, butter).await;
    assert_eq!(butter["added_fat"]["grams"], 4.5);
    assert_eq!(butter["before_correction"]["fat_twice"], true, "{butter}");
}

#[tokio::test]
async fn copies_have_it_and_recipes_have_an_ingredient() {
    let (world, admin) = World::new().await;
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    let spoon = say(&admin, &entry, json!(4.5)).await;
    let path = format!("/api/entries/{}", entry["id"]);
    let copy = json!({ "key": "copy-00001" });
    let copy = admin.post(&format!("{path}/copy"), copy).await.ok();
    assert_eq!(copy["added_fat"], spoon["added_fat"]);
    let days = json!({ "key": "copy-00002", "dates": ["2026-03-01"] });
    let copies = admin.post(&format!("{path}/copies"), days).await.ok();
    let back = say(&admin, &copies[0], json!(14)).await;
    assert_eq!(fat_of(&back), [14.0, 14.0]);

    let kept = json!({ "key": "meal-00001", "entry_id": copies[0]["id"], "title": "Kuře" });
    let kept = admin.post("/api/meals", kept).await.ok();
    let fat = &kept["items"][1];
    assert_eq!(
        (&fat["name"], &fat["fat_high"], fat.get("added")),
        (&json!("tuk navíc"), &json!(14.0), None)
    );
    let recipe = json!({ "key": "meal-00002", "items": back["items"], "title": "Hrnec",
                         "flags": [], "portions": 2 });
    let recipe = admin.post("/api/meals", recipe).await.ok();
    assert_eq!(recipe["per_portion"]["fat_high"], 9.0);
    let eat = format!("/api/meals/{}/eat", recipe["id"]);
    let eaten = admin.post(&eat, json!({ "key": "eaten-0001" })).await.ok();
    assert_eq!(eaten["added_fat"], Value::Null);
    assert!(eaten["items"][1].get("added").is_none());

    // A crumb of it in a small portion is no ingredient.
    let crumb = say(&admin, &spoon, json!(0.1)).await;
    let mut small = as_shown(&crumb);
    small["portion"] = json!(0.1);
    let none = put(&admin, &crumb, small).await;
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
    let entry = estimate(&world, &admin, "chicken-01", chicken()).await;
    say(&admin, &entry, json!(27)).await;
    let day = entry["date"].as_str().expect("a date");
    let shown = admin.get(&format!("/api/days/{day}")).await.ok();
    assert_eq!(shown["totals"]["fat"], 29.7);
    let period = format!("from={day}&to={day}");
    let csv = admin.get(&format!("/api/export/csv?{period}")).await.text;
    assert!(csv.contains(";\"tuk navíc\";27;243;0;0;27;27;0;"), "{csv}");
    let export = admin.get(&format!("/api/export/json?{period}")).await.ok();
    let exported = &export["entries"][0];
    assert_eq!(exported["totals"]["fat"], 29.7);
    assert_eq!(exported["items"][1]["added"], true);
    let sums = admin.get(&format!("/api/statistics?{period}")).await.ok();
    assert_eq!(sums["fat_sources"][0]["fat"], 29.7);
}
