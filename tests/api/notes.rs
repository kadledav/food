//! A note for a meal that has its values already: when it is estimated anew,
//! when only corrected, and the way back.

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{Answer, Reply, User, World, item, jpeg, soup};

fn meal(title: &str, items: Value) -> Value {
    json!({ "title": title, "items": items, "flags": [], "confidence": "low",
            "question": null, "label": null })
}

fn fish() -> Value {
    let fish = item("treska", 150.0, 130.0, 1.0);
    meal(
        "Treska s bramborem",
        json!([fish, item("brambor", 200.0, 150.0, 0.2)]),
    )
}

fn chicken() -> Value {
    let chicken = item("kuřecí prsa", 150.0, 165.0, 4.0);
    meal(
        "Kuře s rýží",
        json!([chicken, item("rýže", 180.0, 235.0, 1.0)]),
    )
}

/// A photo in which the model has found fish.
async fn photographed(world: &World, user: &User, key: &str) -> Value {
    world.fake.set(Reply::Json(fish()));
    let photo = jpeg("", 1000);
    let meta = json!({ "key": key, "note": "oběd" });
    let entry = user.upload("/api/entries/analyse", &meta, Some((&photo, &photo)));
    let entry = entry.await.ok();
    user.finished("entries", &entry["id"]).await
}

async fn note(user: &User, entry: &Value, body: Value) -> Answer {
    let path = format!("/api/entries/{}/note", entry["id"]);
    user.post(&path, body).await
}

/// The model finds chicken from now on.
async fn noted(world: &World, user: &User, entry: &Value, body: Value) -> Value {
    world.fake.set(Reply::Json(chicken()));
    note(user, entry, body).await.ok();
    user.finished("entries", &entry["id"]).await
}

async fn undone(user: &User, entry: &Value) -> Value {
    let path = format!("/api/entries/{}/undo-correction", entry["id"]);
    let shown = json!({ "revision": entry["revision"] });
    user.post(&path, shown).await.ok()
}

async fn change(user: &User, entry: &Value) -> Value {
    let path = format!("/api/entries/{}", entry["id"]);
    user.put(&path, entry.clone()).await.ok()
}

/// What the last request had: how many photos, and the data.
fn last_sent(world: &World) -> (usize, Value) {
    let requests = world.fake.requests();
    let (_, last) = requests.last().expect("a request");
    let content = last["messages"][0]["content"].as_array().expect("content");
    let text = content.last().and_then(|part| part["text"].as_str());
    let data = serde_json::from_str(text.expect("a text")).expect("JSON");
    (content.len() - 1, data)
}

fn assert_same_food(one: &Value, other: &Value) {
    for field in [
        "title",
        "items",
        "flags",
        "confidence",
        "portion",
        "added_fat",
        "label",
    ] {
        assert_eq!(one[field], other[field], "{field}");
    }
}

const WORDS: &str = "je to kuřecí s rýží";

#[tokio::test]
async fn a_note_estimates_the_photo_anew_and_replaces_the_food() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    assert_eq!(entry["on_note"], "estimate");
    let new = noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
    assert_eq!(new["title"], "Kuře s rýží");
    assert_eq!(new["items"], chicken_items(&new), "nothing of the fish");
    assert_eq!(new["analysis"]["note"], WORDS);
    assert_eq!(new["analysis"]["correction"], Value::Null);
    assert_eq!(last_sent(&world), (1, json!({ "note": WORDS })));
    assert_eq!(new["on_note"], "estimate");

    // The same once more, after a lost answer, is neither done nor paid again.
    let same = note(&admin, &new, json!({ "note": format!(" {WORDS} ") })).await;
    assert_eq!(same.ok()["revision"], new["revision"]);
    assert_eq!(world.fake.requests().len(), 2);

    let before = &new["before_correction"];
    assert_eq!(
        (&before["title"], &before["totals"], &before["anew"]),
        (&entry["title"], &entry["totals"], &json!(true))
    );
    let back = undone(&admin, &new).await;
    assert_same_food(&back, &entry);
    assert_eq!(back["before_correction"], Value::Null);
    assert_eq!(back["on_note"], "estimate");
}

/// Exactly the two items of `chicken`, by name.
fn chicken_items(entry: &Value) -> Value {
    let items = entry["items"].as_array().expect("items");
    let names: Vec<_> = items.iter().map(|item| &item["name"]).collect();
    assert_eq!(json!(names), json!(["kuřecí prsa", "rýže"]));
    entry["items"].clone()
}

#[tokio::test]
async fn what_the_user_has_changed_is_only_corrected() {
    let (world, admin) = World::new().await;
    let mut n = 0;
    let mut fresh = async || {
        n += 1;
        photographed(&world, &admin, &format!("photo-{n:04}")).await
    };

    let mut by_hand = fresh().await;
    by_hand["items"][0]["grams"] = json!(100);
    let mut renamed = fresh().await;
    renamed["title"] = json!("Moje ryba");
    let mut flagged = fresh().await;
    flagged["flags"] = json!(["fried"]);
    let mut half = fresh().await;
    half["portion"] = json!(0.5);
    for item in half["items"].as_array_mut().expect("items") {
        for name in ["grams", "kcal", "protein", "carbs", "fat", "fat_high"] {
            item[name] = json!(item[name].as_f64().expect("a number") / 2.0);
        }
    }
    let mut changed = Vec::new();
    for entry in [&by_hand, &renamed, &flagged, &half] {
        changed.push(change(&admin, entry).await);
    }
    let fat = fresh().await;
    let path = format!("/api/entries/{}/added-fat", fat["id"]);
    let spoon = json!({ "revision": fat["revision"], "grams": 10 });
    changed.push(admin.post(&path, spoon).await.ok());
    let corrected = fresh().await;
    let path = format!("/api/entries/{}/analyse", corrected["id"]);
    let sentence = json!({ "revision": corrected["revision"], "correction": "bez brambor" });
    admin.post(&path, sentence).await.ok();
    changed.push(admin.finished("entries", &corrected["id"]).await);

    for entry in &changed {
        assert_eq!(entry["on_note"], "either", "{entry}");
        let new = noted(&world, &admin, entry, json!({ "note": "na másle" })).await;
        assert_eq!(new["analysis"]["correction"], "na másle");
        assert_eq!(new["analysis"]["note"], "oběd");
        let (photos, sent) = last_sent(&world);
        assert_eq!((photos, &sent["correction"]), (0, &json!("na másle")));
        assert_eq!(new["before_correction"]["anew"], false);
        assert_eq!(new["on_note"], "either");
    }

    // Asked for, it is estimated anew, once, and can be taken back too.
    for entry in &changed {
        let entry = admin.get(&format!("/api/entries/{}", entry["id"])).await;
        let entry = entry.ok();
        let paid = world.fake.requests().len();
        let anew = json!({ "note": WORDS, "anew": true });
        let new = noted(&world, &admin, &entry, anew.clone()).await;
        assert_eq!(last_sent(&world), (1, json!({ "note": WORDS })));
        assert_eq!(
            (&new["title"], &new["portion"]),
            (&json!("Kuře s rýží"), &json!(1.0))
        );
        note(&admin, &new, anew).await.ok();
        assert_eq!(world.fake.requests().len(), paid + 1);
        let back = undone(&admin, &new).await;
        // How sure the model was of it nobody knows any more.
        for field in ["title", "items", "flags", "portion", "added_fat"] {
            assert_eq!(back[field], entry[field], "{field}");
        }
        assert_eq!(back["on_note"], "either", "still the user's");
    }
}

#[tokio::test]
async fn a_whole_portion_again_is_what_the_model_found() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let times = |entry: &Value, whole: &Value, portion: f64| {
        let mut entry = entry.clone();
        entry["items"] = whole["items"].clone();
        entry["portion"] = json!(portion);
        for item in entry["items"].as_array_mut().expect("items") {
            for name in ["grams", "kcal", "protein", "carbs", "fat", "fat_high"] {
                item[name] = json!(item[name].as_f64().expect("a number") * portion);
            }
        }
        entry
    };
    let third = change(&admin, &times(&entry, &entry, 0.33)).await;
    assert_eq!(third["on_note"], "either");
    let whole = change(&admin, &times(&third, &entry, 1.0)).await;
    assert_eq!(whole["on_note"], "estimate");
    // Another time of the day is no other food.
    let mut later = whole;
    later["time"] = json!("10:00");
    assert_eq!(change(&admin, &later).await["on_note"], "estimate");
}

#[tokio::test]
async fn an_accepted_proposal_is_the_users() {
    let (world, admin) = World::new().await;
    let per_100 = json!({ "kcal": 200, "protein": 18, "carbs": 0, "fat": 9, "fiber": 0 });
    let food = json!({ "name": "Treska", "per_100": per_100, "flags": [] });
    admin.post("/api/foods", food).await.ok();
    let entry = photographed(&world, &admin, "photo-0001").await;
    assert_eq!(entry["on_note"], "estimate");
    let path = format!("/api/entries/{}/proposal", entry["id"]);
    let accept = json!({ "revision": entry["revision"], "position": 0, "apply": true });
    let accepted = admin.post(&path, accept).await.ok();
    assert_eq!(accepted["on_note"], "either");
}

#[tokio::test]
async fn a_text_is_estimated_anew_and_the_rest_only_corrected() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(fish()));
    let entry = admin.eat("text-00001", "treska s bramborem").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(entry["on_note"], "estimate");
    let new = noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
    assert_eq!(last_sent(&world), (0, json!({ "note": WORDS })));
    chicken_items(&new);

    let by_hand = json!({ "key": "by-hand-01", "items": [item("chléb", 60.0, 150.0, 1.0)] });
    let by_hand = admin.post("/api/entries", by_hand).await.ok();
    assert_eq!(by_hand["on_note"], "correction");
    let old = photographed(&world, &admin, "photo-0001").await;
    let database = Connection::open(world.database()).expect("the database");
    let forget = "UPDATE photo SET large = NULL";
    assert_eq!(database.execute(forget, []), Ok(1));
    let old = admin.get(&format!("/api/entries/{}", old["id"])).await.ok();
    assert_eq!(old["on_note"], "correction");
    for entry in [by_hand, old] {
        // Nobody can be asked for what is gone.
        let anew = note(&admin, &entry, json!({ "note": WORDS, "anew": true })).await;
        assert_eq!(anew.status, 422, "{}", anew.text);
        let new = noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
        assert_eq!(new["analysis"]["correction"], WORDS);
        assert_eq!(last_sent(&world).1["present"]["title"], entry["title"]);
    }
}

#[tokio::test]
async fn a_failure_keeps_the_values_and_their_way_back() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let new = noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
    world.fake.set(Reply::Json(json!({ "items": [] })));
    note(&admin, &new, json!({ "note": "nic" })).await.ok();
    let failed = admin.finished("entries", &entry["id"]).await;
    assert_eq!(failed["analysis"]["state"], "failed");
    assert_same_food(&failed, &new);
    assert_eq!(failed["before_correction"], new["before_correction"]);
    // An answer that got lost costs nothing more, other words are another try.
    note(&admin, &failed, json!({ "note": "nic" })).await.ok();
    assert_eq!(world.fake.requests().len(), 3);
    assert_eq!(failed["on_note"], "estimate");
    let again = noted(&world, &admin, &failed, json!({ "note": "kuře" })).await;
    assert_eq!(again["analysis"]["state"], "done");
    assert_same_food(&undone(&admin, &again).await, &new);
}

#[tokio::test]
async fn the_last_of_two_quick_notes_holds() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    world.fake.close();
    note(&admin, &entry, json!({ "note": "první" })).await.ok();
    world.fake.received(2).await;
    let running = note(&admin, &entry, json!({ "note": "druhá" })).await;
    assert_eq!(running.status, 409, "{}", running.text);
    let same = note(&admin, &entry, json!({ "note": "první" })).await;
    assert_eq!(same.status, 200, "{}", same.text);
    world.fake.open();
    let first = admin.finished("entries", &entry["id"]).await;
    let last = noted(&world, &admin, &first, json!({ "note": "druhá" })).await;
    assert_eq!(last["analysis"]["note"], "druhá");
    assert_eq!(last_sent(&world), (1, json!({ "note": "druhá" })));
    chicken_items(&last);
}

#[tokio::test]
async fn a_used_up_limit_is_said_and_changes_nothing() {
    let (world, admin) = World::with(|config| config.daily_analyses = 1).await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let refused = note(&admin, &entry, json!({ "note": WORDS })).await;
    assert_eq!(refused.status, 422);
    assert!(refused.message().contains("Dnešní počet rozborů"));
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.get(&path).await.ok(), entry);
}

#[tokio::test]
async fn the_question_of_the_values_goes_and_comes_with_them() {
    let (world, admin) = World::new().await;
    let mut asking = fish();
    asking["question"] = json!({ "text": "Byla na másle?", "options": ["ano", "ne"] });
    world.fake.set(Reply::Json(asking));
    let entry = admin.eat("text-00001", "treska").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    let question = &entry["analysis"]["question"];
    assert!(question.is_object(), "{entry}");
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    for body in [json!({ "note": WORDS }), json!({ "answer": "ano" })] {
        // A failure answers nothing.
        world.fake.set(Reply::Status(400));
        let now = admin
            .get(&format!("/api/entries/{}", entry["id"]))
            .await
            .ok();
        let mut again = body.clone();
        again["revision"] = now["revision"].clone();
        admin.post(&path, again.clone()).await.ok();
        let failed = admin.finished("entries", &entry["id"]).await;
        assert_eq!(&failed["analysis"]["question"], question);

        world.fake.set(Reply::Json(chicken()));
        again["revision"] = failed["revision"].clone();
        admin.post(&path, again).await.ok();
        let new = admin.finished("entries", &entry["id"]).await;
        assert_eq!(new["analysis"]["question"], Value::Null);
        let back = undone(&admin, &new).await;
        assert_same_food(&back, &entry);
        assert_eq!(&back["analysis"]["question"], question);
        assert_eq!(back["analysis"]["answer"], Value::Null);
    }
}

#[tokio::test]
async fn a_package_comes_back_with_its_values() {
    let (world, admin) = World::new().await;
    let mut package = soup();
    package["label"] = json!({ "name": "Sušenky", "per_100": {
        "kcal": 452, "protein": 7.5, "carbs": 62, "fat": 18, "fiber": 6 } });
    world.fake.set(Reply::Json(package));
    let entry = admin.eat("label-0001", "sušenky").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(entry["label"]["name"], "Sušenky");
    let new = noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
    assert_eq!(new["label"], Value::Null);
    assert_same_food(&undone(&admin, &new).await, &entry);
}

#[tokio::test]
async fn the_model_that_was_chosen_for_a_meal_stays() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let precise = json!({ "revision": entry["revision"], "precise": true });
    admin.post(&path, precise).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    noted(&world, &admin, &entry, json!({ "note": WORDS })).await;
    let requests = world.fake.requests();
    let models: Vec<_> = requests.iter().map(|(_, sent)| &sent["model"]).collect();
    assert_eq!(models[1], models[2]);
    assert_ne!(models[0], models[1]);
}
