//! What the user made of an estimate: remembered values and corrections by
//! a sentence.

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{Reply, User, World, item, soup};

/// An estimate with bread of 250 kcal and 3 g of fat in 100 g.
fn bread(name: &str, grams: f64) -> Value {
    let mut meal = soup();
    meal["title"] = json!(name);
    meal["items"][0] = json!({
        "name": name, "grams": grams, "kcal": 2.5 * grams, "protein": 0.08 * grams,
        "carbs": 0.5 * grams, "fat": 0.03 * grams, "fat_high": 0.03 * grams, "fiber": 3,
    });
    meal
}

async fn estimate(world: &World, user: &User, key: &str, meal: Value) -> Value {
    world.fake.set(Reply::Json(meal));
    let entry = user.eat(key, "chleba").await;
    user.finished("entries", &entry["id"]).await
}

async fn change(user: &User, entry: &Value) -> Value {
    let path = format!("/api/entries/{}", entry["id"]);
    user.put(&path, entry.clone()).await.ok()
}

async fn decide(user: &User, entry: &Value, apply: bool) -> crate::world::Answer {
    let path = format!("/api/entries/{}/proposal", entry["id"]);
    let decision = json!({ "revision": entry["revision"], "position": 0, "apply": apply });
    user.post(&path, decision).await
}

#[tokio::test]
async fn another_item_of_the_same_name_is_no_correction() {
    let (world, admin) = World::new().await;
    for (n, added) in ["Chléb", "chleb"].into_iter().enumerate() {
        let key = format!("second-000{n}");
        let mut entry = estimate(&world, &admin, &key, bread("Chléb", 100.0)).await;
        let items = entry["items"].as_array_mut().expect("items");
        items.push(item(added, 50.0, 200.0, 12.0));
        // Also when the new one is above.
        items.rotate_right(n);
        change(&admin, &entry).await;
        assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
    }
}

#[tokio::test]
async fn corrected_values_are_offered_the_next_time() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let mut first = estimate(&world, &admin, "bread-0001", bread("Domácí chléb", 100.0)).await;
    assert_eq!(first["proposals"], json!([]));
    // Only the amount is no correction.
    let twice = json!({ "revision": first["revision"], "portion": 2.0 });
    first["portion"] = twice["portion"].clone();
    for field in [
        "grams", "kcal", "protein", "carbs", "fat", "fat_high", "fiber",
    ] {
        let value = first["items"][0][field].as_f64().expect("a number");
        first["items"][0][field] = json!(value * 2.0);
    }
    first = change(&admin, &first).await;
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
    first["items"][0]["fat"] = json!(20.0);
    first["items"][0]["fat_high"] = json!(20.0);
    change(&admin, &first).await;
    let known = admin.get("/api/corrections").await.ok();
    assert_eq!(
        (&known[0]["name"], &known[0]["per_100"]["fat"]),
        (&json!("Domácí chléb"), &json!(10.0))
    );

    let next = estimate(&world, &admin, "bread-0002", bread("chleb domaci", 50.0)).await;
    assert_eq!(next["items"][0]["fat"], 1.5, "never silently");
    let proposal = &next["proposals"][0];
    assert_eq!(
        (&proposal["position"], &proposal["source"]),
        (&json!(0), &json!("correction"))
    );
    assert_eq!(
        (&proposal["item"]["grams"], &proposal["item"]["fat"]),
        (&json!(50.0), &json!(5.0)),
        "for this weight"
    );
    let applied = decide(&admin, &next, true).await.ok();
    assert_eq!(applied["items"][0], proposal["item"]);
    assert_eq!(applied["proposals"], json!([]));
    assert_eq!(decide(&admin, &next, true).await.status, 409);
    assert_eq!(decide(&admin, &applied, true).await.status, 409);

    // An own food goes first; refused, the estimate stays.
    let per_100 = json!({ "kcal": 240, "protein": 8, "carbs": 50, "fat": 14, "fiber": 3 });
    let food = json!({ "name": "Chléb domácí", "per_100": per_100, "flags": [] });
    admin.post("/api/foods", food).await.ok();
    let third = estimate(&world, &admin, "bread-0003", bread("Domácí chléb", 100.0)).await;
    assert_eq!(third["proposals"][0]["source"], "food");
    assert_eq!(third["proposals"][0]["item"]["name"], "Chléb domácí");
    let refused = decide(&admin, &third, false).await.ok();
    assert_eq!(
        (&refused["items"], &refused["proposals"]),
        (&third["items"], &json!([]))
    );

    // Others get none of it, the model neither.
    let hers = estimate(&world, &eva, "bread-0004", bread("Domácí chléb", 100.0)).await;
    assert_eq!(hers["proposals"], json!([]));
    assert_eq!(eva.get("/api/corrections").await.ok(), json!([]));
    let id = format!("/api/corrections/{}", known[0]["id"]);
    assert_eq!(eva.delete(&id).await.status, 404);
    assert_eq!(decide(&eva, &third, true).await.status, 404);
    let sent = world.fake.requests();
    let (_, last) = &sent[2];
    assert!(!last.to_string().contains("Domácí"));
    assert_eq!(admin.delete(&id).await.status, 204);
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
}

/// Bread with this fat and with details, estimated and then changed by hand.
async fn corrected(world: &World, user: &User, key: &str, fat: f64, changes: &[(&str, i32)]) {
    let mut meal = bread("chléb", 100.0);
    let item = &mut meal["items"][0];
    (item["fat"], item["fat_high"]) = (json!(fat), json!(fat));
    (item["saturated_fat"], item["sugars"], item["salt"]) = (json!(0.5), json!(2), json!(1.1));
    let mut entry = estimate(world, user, key, meal).await;
    for (name, value) in changes {
        entry["items"][0][name] = json!(value);
    }
    change(user, &entry).await;
}

/// Energy, fat and upper fat of the only one that is remembered.
async fn remembered(user: &User) -> Value {
    let known = user.get("/api/corrections").await.ok();
    assert!(known.as_array().expect("a list").len() <= 1, "{known}");
    let per_100 = &known[0]["per_100"];
    json!([per_100["kcal"], per_100["fat"], per_100["fat_high"]])
}

const NOT_REMEMBERED: [(&str, i32); 6] = [
    ("protein", 20),
    ("carbs", 60),
    ("fiber", 9),
    ("saturated_fat", 1),
    ("sugars", 4),
    ("salt", 2),
];

#[tokio::test]
async fn only_another_fat_or_energy_is_a_correction() {
    let (world, admin) = World::new().await;
    for (n, other) in NOT_REMEMBERED.into_iter().enumerate() {
        corrected(&world, &admin, &format!("first-{n:04}"), 3.0, &[other]).await;
        assert_eq!(
            remembered(&admin).await,
            json!([null, null, null]),
            "{other:?}"
        );
    }
    let fat = [("fat", 12), ("fat_high", 14)];
    corrected(&world, &admin, "fat-000001", 3.0, &fat).await;
    assert_eq!(remembered(&admin).await, json!([250.0, 12.0, 14.0]));
    for (n, other) in NOT_REMEMBERED.into_iter().enumerate() {
        corrected(&world, &admin, &format!("next-{n:05}"), 3.0, &[other]).await;
        assert_eq!(
            remembered(&admin).await,
            json!([250.0, 12.0, 14.0]),
            "{other:?}"
        );
    }
    // The upper estimate is fat as well.
    corrected(&world, &admin, "high-00001", 3.0, &[("fat_high", 9)]).await;
    assert_eq!(remembered(&admin).await, json!([250.0, 3.0, 9.0]));
}

#[tokio::test]
async fn another_energy_keeps_a_corrected_fat() {
    let (world, admin) = World::new().await;
    // Nobody corrected the fat, so the latest estimate of it goes with the energy.
    corrected(&world, &admin, "energy-001", 3.0, &[("kcal", 300)]).await;
    assert_eq!(remembered(&admin).await, json!([300.0, 3.0, 3.0]));
    corrected(&world, &admin, "energy-002", 5.0, &[("kcal", 310)]).await;
    assert_eq!(remembered(&admin).await, json!([310.0, 5.0, 5.0]));

    let both = [("kcal", 340), ("fat", 12), ("fat_high", 14)];
    corrected(&world, &admin, "both-00001", 3.0, &both).await;
    assert_eq!(remembered(&admin).await, json!([340.0, 12.0, 14.0]));
    // More than once: the fat is still a corrected one.
    for (n, kcal) in [400, 380].into_iter().enumerate() {
        corrected(
            &world,
            &admin,
            &format!("later-{n:04}"),
            3.0,
            &[("kcal", kcal)],
        )
        .await;
        assert_eq!(remembered(&admin).await, json!([kcal as f64, 12.0, 14.0]));
    }
    let next = estimate(&world, &admin, "bread-0001", bread("chléb", 50.0)).await;
    let offered = &next["proposals"][0]["item"];
    assert_eq!(
        (&offered["kcal"], &offered["fat"]),
        (&json!(190.0), &json!(6.0))
    );

    // Another form of the name is offered the same fat, so that one stays too.
    let mut loaves = estimate(&world, &admin, "bread-0002", bread("chleby", 100.0)).await;
    assert_eq!(loaves["proposals"][0]["item"]["fat"], 12.0);
    loaves["items"][0]["kcal"] = json!(360);
    change(&admin, &loaves).await;
    let next = estimate(&world, &admin, "bread-0003", bread("chleby", 100.0)).await;
    let offered = &next["proposals"][0]["item"];
    assert_eq!(
        (&offered["kcal"], &offered["fat"]),
        (&json!(360.0), &json!(12.0))
    );

    // Older versions did not say whose the fat is: rather the user's.
    let forget = "UPDATE correction SET per_100 = json_remove(per_100, '$.is_fat_corrected')";
    let database = Connection::open(world.database()).expect("the database");
    assert_eq!(database.execute(forget, []), Ok(2));
    let mut old = estimate(&world, &admin, "bread-0004", bread("chléb", 100.0)).await;
    old["items"][0]["kcal"] = json!(300);
    change(&admin, &old).await;
    let next = estimate(&world, &admin, "bread-0005", bread("chléb", 100.0)).await;
    let offered = &next["proposals"][0]["item"];
    assert_eq!(
        (&offered["kcal"], &offered["fat"]),
        (&json!(300.0), &json!(12.0))
    );
}

#[tokio::test]
async fn a_fat_that_nobody_corrected_is_not_offered() {
    let (world, admin) = World::new().await;
    let grams = |fat: f64| {
        let mut meal = bread("chleby", 300.0);
        (meal["items"][0]["fat"], meal["items"][0]["fat_high"]) = (json!(fat), json!(fat + 1.0));
        meal
    };
    let mut first = estimate(&world, &admin, "rich-00001", grams(9.0)).await;
    first["items"][0]["kcal"] = json!(900);
    change(&admin, &first).await;
    // Only the energy is known better. The rest is of the new estimate, to a tenth.
    let next = estimate(&world, &admin, "rich-00002", grams(18.1)).await;
    let mut better = next["items"][0].clone();
    better["kcal"] = json!(900.0);
    assert_eq!(next["proposals"][0]["item"], better);
    let same = estimate(&world, &admin, "rich-00003", {
        let mut meal = grams(18.1);
        meal["items"][0]["kcal"] = json!(900);
        meal
    });
    assert_eq!(same.await["proposals"], json!([]));

    // A corrected fat of a similar name says more than the very name without one.
    let fat = [("fat", 12), ("fat_high", 12)];
    corrected(&world, &admin, "rich-00004", 3.0, &fat).await;
    let next = estimate(&world, &admin, "rich-00005", grams(9.0)).await;
    let offered = &next["proposals"][0]["item"];
    assert_eq!(
        (&offered["name"], &offered["fat"]),
        (&json!("chleby"), &json!(36.0))
    );
}

/// What was put right besides the fat stays right when the fat is accepted.
#[tokio::test]
async fn a_proposed_fat_waits_while_the_rest_is_put_right() {
    let (world, admin) = World::new().await;
    let fat = [("fat", 12), ("fat_high", 14)];
    corrected(&world, &admin, "wait-00001", 3.0, &fat).await;
    let mut entry = estimate(&world, &admin, "wait-00002", bread("chléb", 200.0)).await;
    for (name, value) in [
        ("salt", 3.5),
        ("protein", 20.0),
        ("fiber", 7.0),
        ("sugars", 4.0),
    ] {
        entry["items"][0][name] = json!(value);
        entry = change(&admin, &entry).await;
        let offered = &entry["proposals"][0]["item"];
        assert_eq!(
            (&offered["fat"], &offered["fat_high"]),
            (&json!(24.0), &json!(28.0))
        );
        assert_eq!(offered[name], value);
    }
    let applied = decide(&admin, &entry, true).await.ok();
    let item = &applied["items"][0];
    let values = ["fat", "salt", "protein", "fiber", "sugars", "kcal"].map(|name| &item[name]);
    assert_eq!(json!(values), json!([24.0, 3.5, 20.0, 7.0, 4.0, 500.0]));

    // Who says the fat or the energy needs no other.
    for (n, name) in ["fat", "fat_high", "kcal"].into_iter().enumerate() {
        let mut entry = estimate(
            &world,
            &admin,
            &format!("said-{n:05}"),
            bread("chléb", 200.0),
        )
        .await;
        assert_ne!(entry["proposals"], json!([]), "{name}");
        entry["items"][0][name] = json!(if name == "kcal" { 700 } else { 16 });
        entry["items"][0]["fat_high"] = json!(16);
        if name == "kcal" {
            entry["items"][0]["fat_high"] = entry["items"][0]["fat"].clone();
        }
        assert_eq!(
            change(&admin, &entry).await["proposals"],
            json!([]),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_proposal_lives_as_long_as_its_item() {
    let (world, admin) = World::new().await;
    let mut first = estimate(&world, &admin, "bread-0001", bread("chléb", 100.0)).await;
    first["items"][0]["kcal"] = json!(300);
    change(&admin, &first).await;
    let mut next = estimate(&world, &admin, "bread-0002", bread("chléb", 60.0)).await;
    // Another item and another time change nothing about it.
    next["time"] = json!("10:00");
    let butter = item("máslo", 10.0, 75.0, 8.0);
    next["items"].as_array_mut().expect("items").push(butter);
    let kept = change(&admin, &next).await;
    assert_eq!(kept["proposals"][0]["item"]["kcal"], 180.0);
    let mut renamed = kept.clone();
    renamed["items"][0]["name"] = json!("houska");
    let renamed = change(&admin, &renamed).await;
    assert_eq!(renamed["proposals"], json!([]));

    // What nobody estimated is not corrected.
    let mut by_hand = json!({ "key": "by-hand-01", "date": "2026-03-01", "time": "10:00",
                              "items": [item("sýr", 100.0, 300.0, 20.0)] });
    let written = admin.post("/api/entries", by_hand.clone()).await.ok();
    by_hand["revision"] = written["revision"].clone();
    by_hand["items"] = json!([item("sýr", 100.0, 300.0, 30.0)]);
    let path = format!("/api/entries/{}", written["id"]);
    admin.put(&path, by_hand).await.ok();
    let known = admin.get("/api/corrections").await.ok();
    assert_eq!(known.as_array().map(Vec::len), Some(1), "{known}");
}

#[tokio::test]
async fn a_sentence_corrects_an_entry() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let entry = estimate(&world, &admin, "soup-00001", soup()).await;
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let ask = |revision: &Value, sentence: &str| {
        let body = json!({ "revision": revision, "correction": sentence });
        admin.post(&path, body)
    };
    for wrong in ["", "  ", &"ř".repeat(201)] {
        assert_eq!(ask(&entry["revision"], wrong).await.status, 422);
    }
    let mixed = json!({ "revision": entry["revision"], "correction": "x", "note": "y" });
    assert_eq!(admin.post(&path, mixed).await.status, 422);
    let theft = json!({ "revision": entry["revision"], "correction": "x" });
    assert_eq!(eva.post(&path, theft).await.status, 404);

    let mut with_cream = soup();
    with_cream["items"][0]["fat"] = json!(15);
    with_cream["items"][0]["fat_high"] = json!(20);
    world.fake.set(Reply::Json(with_cream));
    let running = ask(&entry["revision"], "byla v ní smetana").await.ok();
    assert_eq!(running["analysis"]["correction"], "byla v ní smetana");
    let corrected = admin.finished("entries", &entry["id"]).await;
    assert_eq!(corrected["totals"]["fat_high"], 20.0);
    let sent = world.fake.requests();
    let (_, last) = sent.last().expect("a request");
    let content = last["messages"][0]["content"].as_array().expect("content");
    assert_eq!(content.len(), 1, "no photo");
    let text = content[0]["text"].as_str().expect("a text");
    let data: Value = serde_json::from_str(text).expect("JSON");
    assert_eq!(data["correction"], "byla v ní smetana");
    assert_eq!(data["present"]["title"], entry["title"]);
    assert_eq!(data["present"]["items"], entry["items"]);
    assert!(!text.contains("chleba"), "no note: {text}");

    // Only a meal of the diary can be corrected.
    let query = admin.ask("query-0001", "můžu?").await;
    let query = admin.finished("queries", &query["id"]).await;
    let body = json!({ "revision": query["revision"], "correction": "x" });
    let path = format!("/api/queries/{}/analyse", query["id"]);
    assert_eq!(admin.post(&path, body).await.status, 422);

    // A failure leaves the values.
    world.fake.set(Reply::Status(400));
    ask(&corrected["revision"], "bez smetany").await.ok();
    let failed = admin.finished("entries", &entry["id"]).await;
    assert_eq!(failed["analysis"]["state"], "failed");
    assert_eq!(failed["items"], corrected["items"]);
}

#[tokio::test]
async fn an_entry_by_hand_can_be_corrected_too() {
    let (world, admin) = World::new().await;
    let written = json!({ "key": "by-hand-01", "date": "2026-03-01", "time": "10:00",
                          "title": "Chléb", "items": [item("chléb", 60.0, 150.0, 1.0)] });
    let entry = admin.post("/api/entries", written).await.ok();
    world.fake.set(Reply::Json(bread("Chléb s máslem", 70.0)));
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let change = json!({ "revision": entry["revision"], "correction": "bylo na něm máslo" });
    admin.post(&path, change).await.ok();
    let corrected = admin.finished("entries", &entry["id"]).await;
    assert_eq!(corrected["title"], "Chléb s máslem");
    assert_eq!(
        (&corrected["date"], &corrected["time"]),
        (&entry["date"], &entry["time"])
    );
    // There is neither a photo nor a note to start from again.
    let again = json!({ "revision": corrected["revision"] });
    assert_eq!(admin.post(&path, again).await.status, 422);
}

#[tokio::test]
async fn numbers_in_a_name_are_part_of_it() {
    let (world, admin) = World::new().await;
    let food = |name: &str, fat: f64| {
        let per_100 = json!({ "kcal": 60, "protein": 4, "carbs": 5, "fat": fat, "fiber": 0 });
        admin.post(
            "/api/foods",
            json!({ "name": name, "per_100": per_100, "flags": [] }),
        )
    };
    food("Jogurt 0 %", 0.0).await.ok();
    food("Jogurt 3,5 %", 3.5).await.ok();
    for (key, name, offered) in [
        ("yogurt-001", "jogurt 10 %", None),
        ("yogurt-002", "Jogurt", None),
        ("yogurt-003", "jogurt 3.5%", Some("Jogurt 3,5 %")),
        ("yogurt-004", "150 g jogurtu 0 %", Some("Jogurt 0 %")),
    ] {
        let entry = estimate(&world, &admin, key, bread(name, 100.0)).await;
        let proposal = &entry["proposals"][0]["item"]["name"];
        assert_eq!(proposal, &json!(offered), "{name}");
    }
    // The very name goes before a similar one, whichever is older.
    food("Rohlíky", 1.0).await.ok();
    food("Rohlík", 2.0).await.ok();
    for (key, name) in [("roll-00001", "Rohlík"), ("roll-00002", "rohlíky")] {
        let entry = estimate(&world, &admin, key, bread(name, 100.0)).await;
        let proposal = entry["proposals"][0]["item"]["name"].as_str();
        let proposal = proposal.expect("a proposal").to_lowercase();
        assert_eq!(proposal, name.to_lowercase());
    }
}

/// The weight of an estimate is of the cooked food, so values from a package of
/// the dry one would be more than twice as much.
#[tokio::test]
async fn values_of_the_dry_food_are_not_offered_for_the_cooked_one() {
    let (world, admin) = World::new().await;
    let cooked = || {
        let mut meal = soup();
        meal["title"] = json!("Těstoviny");
        meal["items"][0] = json!({ "name": "těstoviny", "grams": 230, "kcal": 371, "protein": 13,
            "carbs": 73, "fat": 2, "fat_high": 2, "fiber": 4 });
        meal
    };
    let own = |name: &str, per_100: Value| {
        admin.post(
            "/api/foods",
            json!({ "name": name, "per_100": per_100, "flags": [] }),
        )
    };
    let dry = json!({ "kcal": 371, "protein": 13, "carbs": 75, "fat": 1.5, "fiber": 3 });
    own("Těstoviny", dry).await.ok();
    let entry = estimate(&world, &admin, "pasta-0001", cooked()).await;
    assert_eq!(entry["proposals"], json!([]));

    // One of a similar name that is cooked too is still offered.
    let fatter = json!({ "kcal": 200, "protein": 6, "carbs": 30, "fat": 6, "fiber": 2 });
    own("Těstovina", fatter).await.ok();
    let entry = estimate(&world, &admin, "pasta-0002", cooked()).await;
    let offered = &entry["proposals"][0]["item"];
    assert_eq!(
        (&offered["name"], &offered["kcal"]),
        (&json!("Těstovina"), &json!(460.0))
    );

    // A package may say nothing about fiber, and that is stored as none.
    let own_chickpeas = json!({ "kcal": 336, "protein": 20, "carbs": 44, "fat": 5, "fiber": 0 });
    own("Cizrna", own_chickpeas).await.ok();
    let mut chickpeas = cooked();
    chickpeas["items"][0] = json!({ "name": "cizrna", "grams": 240, "kcal": 360, "protein": 20,
        "carbs": 43, "fat": 6, "fat_high": 6, "fiber": 18 });
    let entry = estimate(&world, &admin, "pasta-0005", chickpeas).await;
    assert_eq!(entry["proposals"], json!([]));

    // The same with what was corrected before, when it was of the dry food.
    let mut dry = cooked();
    dry["items"][0]["name"] = json!("kuskus");
    dry["items"][0]["grams"] = json!(100);
    let mut entry = estimate(&world, &admin, "pasta-0003", dry).await;
    entry["items"][0]["fat"] = json!(6);
    entry["items"][0]["fat_high"] = json!(6);
    change(&admin, &entry).await;
    let mut now = cooked();
    now["items"][0]["name"] = json!("kuskus");
    let entry = estimate(&world, &admin, "pasta-0004", now).await;
    assert_eq!(entry["proposals"], json!([]));

    // Also when only the energy was corrected to that of the dry food.
    let mut taken_for_cooked = cooked();
    taken_for_cooked["items"][0]["name"] = json!("bulgur");
    let mut entry = estimate(&world, &admin, "pasta-0006", taken_for_cooked.clone()).await;
    entry["items"][0]["kcal"] = json!(805);
    change(&admin, &entry).await;
    let entry = estimate(&world, &admin, "pasta-0007", taken_for_cooked).await;
    assert_eq!(entry["proposals"], json!([]));
}

/// With a question of the model.
fn unsure() -> Value {
    let mut meal = soup();
    meal["question"] = json!({ "text": "Byla v ní smetana?", "options": ["ano", "ne"] });
    meal
}

#[tokio::test]
async fn a_correction_loses_nothing() {
    let (world, admin) = World::new().await;
    // Values as somebody may write them: they do not fit together.
    let written = json!({ "key": "by-hand-01", "date": "2026-03-01", "time": "10:00",
        "items": [item("čokoláda", 50.0, 270.0, 0.0), item("máslo", 20.0, 0.0, 16.0)] });
    let entry = admin.post("/api/entries", written).await.ok();
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let correct = async |entry: &Value, meal: Value| {
        world.fake.set(Reply::Json(meal));
        let change = json!({ "revision": entry["revision"], "correction": "a k tomu rohlík" });
        admin.post(&path, change).await.ok();
        admin.finished("entries", &entry["id"]).await
    };
    let mut meal = soup();
    meal["items"] = entry["items"].clone();
    let items = meal["items"].as_array_mut().expect("items");
    items.push(item("rohlík", 40.0, 4000.0, 1.0));
    let failed = correct(&entry, meal.clone()).await;
    assert_eq!(failed["analysis"]["failure"]["code"], "unusable");
    let message = failed["analysis"]["failure"]["message"].as_str();
    assert!(message.expect("a message").contains("hodnoty zůstaly"));
    assert_eq!(failed["items"], entry["items"]);
    assert_eq!(failed["before_correction"], Value::Null);

    meal["items"][2] = item("rohlík", 40.0, 9.0, 1.0);
    let done = correct(&failed, meal).await;
    assert_eq!(done["analysis"]["state"], "done", "{done}");
    assert_eq!(done["items"].as_array().map(Vec::len), Some(3));
    assert_eq!(done["items"][0], entry["items"][0]);
}

#[tokio::test]
async fn a_correction_can_be_taken_back_once() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let entry = estimate(&world, &admin, "soup-00001", soup()).await;
    let analyse = format!("/api/entries/{}/analyse", entry["id"]);
    let undo = format!("/api/entries/{}/undo-correction", entry["id"]);
    let shown = |entry: &Value| json!({ "revision": entry["revision"] });
    assert_eq!(admin.post(&undo, shown(&entry)).await.status, 409);
    let correct = async |entry: &Value| {
        world.fake.set(Reply::Json(bread("Chléb s máslem", 70.0)));
        let change = json!({ "revision": entry["revision"], "correction": "byl to chléb" });
        admin.post(&analyse, change).await.ok();
        admin.finished("entries", &entry["id"]).await
    };
    let corrected = correct(&entry).await;
    let before = &corrected["before_correction"];
    assert_eq!(
        (&before["title"], &before["totals"]),
        (&entry["title"], &entry["totals"])
    );
    assert_eq!(eva.post(&undo, shown(&corrected)).await.status, 404);
    assert_eq!(admin.post(&undo, shown(&entry)).await.status, 409);
    let back = admin.post(&undo, shown(&corrected)).await.ok();
    for field in ["title", "items", "flags", "confidence", "portion"] {
        assert_eq!(back[field], entry[field], "{field}");
    }
    assert_eq!(back["analysis"]["correction"], Value::Null);
    assert_eq!(back["before_correction"], Value::Null);
    assert_eq!(admin.post(&undo, shown(&back)).await.status, 409);

    // A change by hand is not to be lost by it.
    let mut again = correct(&back).await;
    again["items"][0]["fat"] = json!(5.0);
    let changed = change(&admin, &again).await;
    assert_eq!(changed["before_correction"], Value::Null);
}

#[tokio::test]
async fn a_running_correction_keeps_the_rest_as_it_is() {
    let (world, admin) = World::new().await;
    let mut first = estimate(&world, &admin, "soup-00001", unsure()).await;
    let question = first["analysis"]["question"].clone();
    assert!(question.is_object(), "{first}");
    first["items"][0]["fat"] = json!(1.0);
    first["items"][0]["fat_high"] = json!(1.0);
    change(&admin, &first).await;
    let next = estimate(&world, &admin, "soup-00002", unsure()).await;
    assert_eq!(next["proposals"].as_array().map(Vec::len), Some(1));

    world.fake.close();
    let path = format!("/api/entries/{}/analyse", next["id"]);
    let ask = json!({ "revision": next["revision"], "correction": "bez smetany" });
    let running = admin.post(&path, ask).await.ok();
    assert_eq!(running["analysis"]["question"], Value::Null);
    let taken = decide(&admin, &running, true).await;
    assert_eq!(taken.status, 409, "{}", taken.text);
    world.fake.set(Reply::Json(json!({ "items": [] })));
    world.fake.open();
    let failed = admin.finished("entries", &next["id"]).await;
    assert_eq!(failed["analysis"]["state"], "failed");
    assert_eq!(failed["analysis"]["question"], question);
    assert_eq!(failed["proposals"], next["proposals"]);
}

#[tokio::test]
async fn an_undo_brings_the_question_back_but_nothing_refused() {
    let (world, admin) = World::new().await;
    let mut first = estimate(&world, &admin, "soup-00001", unsure()).await;
    first["items"][0]["fat"] = json!(1.0);
    first["items"][0]["fat_high"] = json!(1.0);
    change(&admin, &first).await;
    let entry = estimate(&world, &admin, "soup-00002", unsure()).await;
    assert!(entry["analysis"]["question"].is_object(), "{entry}");
    let correct = async |entry: &Value| {
        let mut meal = soup();
        let bread = item("chléb", 50.0, 125.0, 1.0);
        meal["items"].as_array_mut().expect("items").push(bread);
        world.fake.set(Reply::Json(meal));
        let ask = json!({ "revision": entry["revision"], "correction": "a chléb" });
        let path = format!("/api/entries/{}/analyse", entry["id"]);
        admin.post(&path, ask).await.ok();
        admin.finished("entries", &entry["id"]).await
    };
    let undo = async |entry: &Value| {
        let path = format!("/api/entries/{}/undo-correction", entry["id"]);
        let shown = json!({ "revision": entry["revision"] });
        admin.post(&path, shown).await.ok()
    };
    let corrected = correct(&entry).await;
    assert_eq!(corrected["analysis"]["question"], Value::Null);
    assert_eq!(corrected["proposals"], entry["proposals"]);
    let back = undo(&corrected).await;
    assert_eq!(back["analysis"]["question"], entry["analysis"]["question"]);
    assert_eq!(back["proposals"], entry["proposals"]);

    let corrected = correct(&back).await;
    let refused = decide(&admin, &corrected, false).await.ok();
    assert!(refused["before_correction"].is_object(), "{refused}");
    let back = undo(&refused).await;
    assert_eq!(back["proposals"], json!([]));
    assert_eq!(back["items"], entry["items"]);
}

#[tokio::test]
async fn millilitres_are_never_mixed_with_grams() {
    let (world, admin) = World::new().await;
    // An own food for 100 ml is not offered for grams.
    let per_100 = json!({ "kcal": 240, "protein": 8, "carbs": 50, "fat": 14, "fiber": 3 });
    let mut own = json!({ "name": "Chléb", "per_100": per_100, "flags": [], "unit": "ml" });
    let own = {
        let made = admin.post("/api/foods", own.clone()).await.ok();
        own["revision"] = made["revision"].clone();
        own["unit"] = json!("g");
        (format!("/api/foods/{}", made["id"]), own)
    };
    let entry = estimate(&world, &admin, "units-0001", bread("Chléb", 100.0)).await;
    assert_eq!(entry["proposals"], json!([]));
    admin.put(&own.0, own.1).await.ok();
    let mut entry = estimate(&world, &admin, "units-0002", bread("Chléb", 100.0)).await;
    assert_eq!(entry["proposals"][0]["source"], "food");
    // Now they are millilitres, and the proposal was for grams.
    entry["items"][0]["unit"] = json!("ml");
    let entry = change(&admin, &entry).await;
    assert_eq!(
        (&entry["items"][0]["unit"], &entry["proposals"]),
        (&json!("ml"), &json!([]))
    );

    // Values for 100 ml are not remembered as if they were for 100 g.
    let mut entry = estimate(&world, &admin, "units-0003", bread("Kaše", 100.0)).await;
    entry["items"][0]["unit"] = json!("ml");
    entry["items"][0]["fat"] = json!(20.0);
    entry["items"][0]["fat_high"] = json!(20.0);
    change(&admin, &entry).await;
    assert_eq!(admin.get("/api/corrections").await.ok(), json!([]));
}
