//! A note for a meal that has its values already: when it is estimated anew,
//! when only corrected, and the way back.

use std::sync::atomic::{AtomicU32, Ordering};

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

/// What a page sends: what the sheet has said it will do, and a key of this note.
fn said(mode: &str, words: &str) -> Value {
    static KEYS: AtomicU32 = AtomicU32::new(0);
    let key = KEYS.fetch_add(1, Ordering::Relaxed);
    json!({ "key": format!("note-{key:05}"), "mode": mode, "note": words })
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
    let sent = said("estimate", &format!(" {WORDS} "));
    let new = noted(&world, &admin, &entry, sent.clone()).await;
    assert_eq!(new["title"], "Kuře s rýží");
    assert_eq!(new["items"], chicken_items(&new), "nothing of the fish");
    assert_eq!(new["analysis"]["note"], WORDS);
    assert_eq!(new["analysis"]["correction"], Value::Null);
    assert_eq!(last_sent(&world), (1, json!({ "note": WORDS })));
    assert_eq!(new["on_note"], "estimate");

    // The same once more, after a lost answer, is neither done nor paid again.
    let same = note(&admin, &new, sent).await;
    assert_eq!(same.ok()["revision"], new["revision"]);
    assert_eq!(world.fake.requests().len(), 2);

    let before = &new["before_correction"];
    assert_eq!(
        (&before["title"], &before["totals"], &before["anew"]),
        (&entry["title"], &entry["totals"], &json!(true))
    );
    let back = undone(&admin, &new).await;
    assert_same_food(&back, &entry);
    assert_eq!(back["analysis"]["note"], "oběd");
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

    // Also when the page did not know yet that it was changed.
    let modes = ["correction", "estimate"].into_iter().cycle();
    for (entry, mode) in changed.iter().zip(modes) {
        assert_eq!(entry["on_note"], "either", "{entry}");
        let new = noted(&world, &admin, entry, said(mode, "na másle")).await;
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
        let anew = said("anew", WORDS);
        let new = noted(&world, &admin, &entry, anew.clone()).await;
        assert_eq!(last_sent(&world), (1, json!({ "note": WORDS })));
        assert_eq!(
            (&new["title"], &new["portion"]),
            (&json!("Kuře s rýží"), &json!(1.0))
        );
        note(&admin, &new, anew).await.ok();
        assert_eq!(world.fake.requests().len(), paid + 1);
        let back = undone(&admin, &new).await;
        assert_same_food(&back, &entry);
        assert_eq!(back["on_note"], "either", "still the user's");
    }
}

/// `entry` with so big a part of the items of `whole`.
fn part(entry: &Value, whole: &Value, portion: f64) -> Value {
    let mut entry = entry.clone();
    entry["items"] = whole["items"].clone();
    entry["portion"] = json!(portion);
    for item in entry["items"].as_array_mut().expect("items") {
        for name in [
            "grams", "kcal", "protein", "carbs", "fat", "fat_high", "fiber",
        ] {
            item[name] = json!(item[name].as_f64().expect("a number") * portion);
        }
    }
    entry
}

#[tokio::test]
async fn a_whole_portion_again_is_what_the_model_found() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let third = change(&admin, &part(&entry, &entry, 0.33)).await;
    assert_eq!(third["on_note"], "either");
    let whole = change(&admin, &part(&third, &entry, 1.0)).await;
    assert_eq!(whole["on_note"], "estimate");
    // Another time of the day is no other food.
    let mut later = whole;
    later["time"] = json!("10:00");
    let whole = change(&admin, &later).await;
    assert_eq!(whole["on_note"], "estimate");
}

#[tokio::test]
async fn two_parts_one_after_the_other_are_no_change() {
    let (world, admin) = World::new().await;
    // A third of the fat is 0.6 g and a half 1.0 g, both rounded.
    let cod = json!([item("treska", 150.0, 130.0, 1.9)]);
    world.fake.set(Reply::Json(meal("Treska", cod)));
    let entry = admin.eat("text-00001", "treska").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    let mut now = entry.clone();
    for portion in [0.33, 0.5, 1.0] {
        now = change(&admin, &part(&now, &entry, portion)).await;
    }
    assert_eq!(now["items"], entry["items"]);
    assert_eq!(now["on_note"], "estimate");
}

#[tokio::test]
async fn another_fat_with_a_part_of_the_meal_is_the_users() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    // A half of 1 g of fat, and 0.1 g more.
    let mut half = part(&entry, &entry, 0.5);
    half["items"][0]["fat"] = json!(0.6);
    half["items"][0]["fat_high"] = json!(0.6);
    let half = change(&admin, &half).await;
    let mut whole = part(&half, &half, 2.0);
    whole["portion"] = json!(1.0);
    let whole = change(&admin, &whole).await;
    assert_eq!(whole["items"][0]["fat"], 1.2);
    assert_eq!(whole["on_note"], "either");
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
    let new = noted(&world, &admin, &entry, said("estimate", WORDS)).await;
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
        let anew = note(&admin, &entry, said("anew", WORDS)).await;
        assert_eq!(anew.status, 422, "{}", anew.text);
        let new = noted(&world, &admin, &entry, said("estimate", WORDS)).await;
        assert_eq!(new["analysis"]["correction"], WORDS);
        assert_eq!(last_sent(&world).1["present"]["title"], entry["title"]);
    }
}

#[tokio::test]
async fn a_failure_keeps_the_values_and_their_way_back() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let new = noted(&world, &admin, &entry, said("estimate", WORDS)).await;
    world.fake.set(Reply::Json(json!({ "items": [] })));
    let nothing = said("estimate", "nic");
    note(&admin, &new, nothing.clone()).await.ok();
    let failed = admin.finished("entries", &entry["id"]).await;
    assert_eq!(failed["analysis"]["state"], "failed");
    assert_same_food(&failed, &new);
    assert_eq!(failed["before_correction"], new["before_correction"]);
    // An answer that got lost costs nothing more, but the same words by the
    // person are another try.
    note(&admin, &failed, nothing).await.ok();
    assert_eq!(world.fake.requests().len(), 3);
    assert_eq!(failed["on_note"], "estimate");
    for mode in ["estimate", "anew"] {
        note(&admin, &failed, said(mode, "nic")).await.ok();
        admin.finished("entries", &entry["id"]).await;
    }
    assert_eq!(world.fake.requests().len(), 5);
    let again = noted(&world, &admin, &failed, said("estimate", "nic")).await;
    assert_eq!(again["analysis"]["state"], "done");
    assert_same_food(&undone(&admin, &again).await, &new);
}

#[tokio::test]
async fn the_last_of_two_quick_notes_holds() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    world.fake.close();
    let first = said("estimate", "první");
    note(&admin, &entry, first.clone()).await.ok();
    world.fake.received(2).await;
    let running = note(&admin, &entry, said("estimate", "druhá")).await;
    assert_eq!(running.status, 409, "{}", running.text);
    let same = note(&admin, &entry, first).await;
    assert_eq!(same.status, 200, "{}", same.text);
    world.fake.open();
    let first = admin.finished("entries", &entry["id"]).await;
    let last = noted(&world, &admin, &first, said("estimate", "druhá")).await;
    assert_eq!(last["analysis"]["note"], "druhá");
    assert_eq!(last_sent(&world), (1, json!({ "note": "druhá" })));
    chicken_items(&last);
}

#[tokio::test]
async fn a_used_up_limit_is_said_and_changes_nothing() {
    let (world, admin) = World::with(|config| config.daily_analyses = 1).await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let refused = note(&admin, &entry, said("estimate", WORDS)).await;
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
    let new = noted(&world, &admin, &entry, said("estimate", WORDS)).await;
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
    noted(&world, &admin, &entry, said("estimate", WORDS)).await;
    let requests = world.fake.requests();
    let models: Vec<_> = requests.iter().map(|(_, sent)| &sent["model"]).collect();
    assert_eq!(models[1], models[2]);
    assert_ne!(models[0], models[1]);
}

#[tokio::test]
async fn words_that_only_add_never_become_the_whole_text() {
    let (world, admin) = World::new().await;
    const TEXT: &str = "dva rohlíky s máslem";
    world.fake.set(Reply::Json(fish()));
    let entry = admin.eat("text-00001", TEXT).await;
    let entry = admin.finished("entries", &entry["id"]).await;
    let id = &entry["id"];
    // Another phone corrects it just now, so the sheet promises a correction.
    world.fake.close();
    let sentence = json!({ "revision": entry["revision"], "correction": "na másle" });
    let path = format!("/api/entries/{id}/analyse");
    let corrected = admin.post(&path, sentence).await.ok();
    assert_eq!(corrected["on_note"], "either");
    world.fake.received(2).await;
    let addition = said("correction", "a k tomu jogurt");
    assert_eq!(note(&admin, &entry, addition.clone()).await.status, 409);
    world.fake.set(Reply::Status(400));
    world.fake.open();
    let failed = admin.finished("entries", id).await;
    assert_eq!(failed["analysis"]["state"], "failed");
    assert_eq!(failed["on_note"], "estimate", "it is the model's again");

    // A page of 0.11.1 says less: it makes a correction of it by itself.
    let old = note(&admin, &entry, json!({ "note": "a k tomu jogurt" })).await;
    assert_eq!(old.status, 409);
    let new = noted(&world, &admin, &failed, addition).await;
    assert_eq!(new["analysis"]["correction"], "a k tomu jogurt");
    assert_eq!(new["analysis"]["note"], TEXT);
    assert_eq!(last_sent(&world).1["present"]["title"], entry["title"]);
    let back = undone(&admin, &new).await;
    assert_same_food(&back, &entry);

    // A text that was replaced comes back too, also over a failure.
    let whole = noted(&world, &admin, &back, said("estimate", WORDS)).await;
    world.fake.set(Reply::Status(400));
    note(&admin, &whole, said("estimate", "nic")).await.ok();
    let failed = admin.finished("entries", id).await;
    let back = undone(&admin, &failed).await;
    assert_eq!(back["analysis"]["note"], TEXT);
    assert_same_food(&back, &entry);
}

#[tokio::test]
async fn the_same_words_are_another_note_and_the_same_key_is_not() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    let chicken = said("estimate", "kuře");
    let entry = noted(&world, &admin, &entry, chicken.clone()).await;
    let entry = noted(&world, &admin, &entry, said("correction", "je to ryba")).await;
    let paid = world.fake.requests().len();
    let entry = noted(&world, &admin, &entry, said("correction", "kuře")).await;
    assert_eq!(entry["analysis"]["correction"], "kuře");
    assert_eq!(world.fake.requests().len(), paid + 1);
    // A lost answer of any of them, whatever has come between.
    let same = note(&admin, &entry, chicken).await.ok();
    assert_eq!(same, entry);
    assert_eq!(world.fake.requests().len(), paid + 1);
    // The key is of this meal only, and without one nothing is done.
    let mut keyless = said("estimate", "kuře");
    keyless["key"] = Value::Null;
    assert_eq!(note(&admin, &entry, keyless).await.status, 422);
    let mut strange = said("estimate", "kuře");
    strange["key"] = json!("krátký");
    assert_eq!(note(&admin, &entry, strange).await.status, 422);
}

#[tokio::test]
async fn how_sure_the_model_was_stays_with_the_values() {
    let (world, admin) = World::new().await;
    let entry = photographed(&world, &admin, "photo-0001").await;
    assert_eq!(entry["confidence"], "low");
    let corrected = noted(&world, &admin, &entry, said("correction", "s kostmi")).await;
    world.fake.set(Reply::Status(400));
    for mode in ["correction", "anew"] {
        note(&admin, &corrected, said(mode, "nic")).await.ok();
        let failed = admin.finished("entries", &entry["id"]).await;
        assert_same_food(&failed, &corrected);
        assert_eq!(failed["on_note"], "either", "still by the sentence");
    }
    let again = noted(&world, &admin, &corrected, said("correction", "a solí")).await;
    let back = undone(&admin, &again).await;
    assert_same_food(&back, &corrected);
    assert_eq!(back["on_note"], "either");
}

/// Numbers that are the same in every run.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % sides
    }
}

/// What has to be true of the entry, by what was done with it.
#[derive(Clone)]
struct Expected {
    entry: Value,
    /// Are the values still the model's own?
    own: bool,
    /// The note that they were found by.
    note: Value,
}

/// Whatever comes one after another: values of the person are never estimated
/// over unasked, a failure and a request that came twice change nothing, and
/// the way back gives all of it back.
#[tokio::test]
async fn any_order_of_notes_and_changes_keeps_the_rules() {
    let (world, admin) = World::with(|config| config.daily_analyses = 100_000).await;
    for seed in 0..40 {
        let mut dice = Dice(seed);
        world.fake.set(Reply::Json(fish()));
        let key = format!("fuzz-{seed:05}");
        let entry = if seed % 2 == 0 {
            photographed(&world, &admin, &key).await
        } else {
            let entry = admin.eat(&key, "treska").await;
            admin.finished("entries", &entry["id"]).await
        };
        let id = entry["id"].clone();
        let mut now = Expected {
            note: entry["analysis"]["note"].clone(),
            entry,
            own: true,
        };
        let mut before: Option<(Expected, bool)> = None;
        let mut sent: Vec<Value> = Vec::new();
        let mut steps = Vec::new();
        for step in 0..9 {
            let paid = world.fake.requests().len();
            let what = dice.roll(9);
            steps.push(what);
            let told = format!("seed {seed}, steps {steps:?}");
            match what {
                0..=4 => {
                    let mode = ["estimate", "correction", "anew"][dice.roll(3) as usize];
                    let is_failure = dice.roll(4) == 0;
                    let mut meal = [fish(), chicken()][dice.roll(2) as usize].clone();
                    meal["title"] = json!(format!("Jídlo {step}"));
                    let reply = Reply::Json(meal);
                    let fails = Reply::Status(400);
                    world.fake.set(if is_failure { fails } else { reply });
                    let words = ["kuře", "ryba", "půl"][dice.roll(3) as usize];
                    let body = said(mode, words);
                    sent.push(body.clone());
                    note(&admin, &now.entry, body).await.ok();
                    let entry = admin.finished("entries", &id).await;
                    assert_eq!(world.fake.requests().len(), paid + 1, "{told}");
                    let is_plain = now.entry["portion"] == 1.0 && now.entry["added_fat"].is_null();
                    let is_found = now.own && is_plain;
                    let is_estimate = mode == "anew" || (mode == "estimate" && is_found);
                    let asked = last_sent(&world).1;
                    assert_eq!(asked["correction"].is_null(), is_estimate, "{told}");
                    if is_failure {
                        assert_same_food(&entry, &now.entry);
                        now.entry = entry;
                    } else {
                        let old = now.clone();
                        now.entry = entry;
                        now.own = is_estimate;
                        if is_estimate {
                            now.note = json!(words);
                        }
                        before = Some((old, is_estimate));
                    }
                }
                5 => {
                    let mut other = now.entry.clone();
                    other["title"] = json!(format!("Moje {step}"));
                    now.entry = change(&admin, &other).await;
                    now.own = false;
                    before = None;
                }
                6 => {
                    let path = format!("/api/entries/{id}/added-fat");
                    let grams = [json!(5), Value::Null][dice.roll(2) as usize].clone();
                    let fat = json!({ "revision": now.entry["revision"], "grams": grams });
                    now.entry = admin.post(&path, fat).await.ok();
                    before = None;
                }
                7 if !sent.is_empty() => {
                    let again = sent[dice.roll(100) as usize % sent.len()].clone();
                    let same = note(&admin, &now.entry, again).await.ok();
                    assert_eq!(same, now.entry, "{told}");
                    assert_eq!(world.fake.requests().len(), paid, "{told}");
                }
                _ => {
                    let Some((old, was_estimate)) = before.take() else {
                        continue;
                    };
                    let entry = undone(&admin, &now.entry).await;
                    assert_same_food(&entry, &old.entry);
                    if was_estimate {
                        assert_eq!(entry["analysis"]["note"], old.note, "{told}");
                    }
                    now = Expected { entry, ..old };
                }
            }
            let is_plain = now.entry["portion"] == 1.0 && now.entry["added_fat"].is_null();
            let leads = if now.own && is_plain {
                "estimate"
            } else {
                "either"
            };
            assert_eq!(now.entry["on_note"], leads, "{told}");
        }
    }
}
