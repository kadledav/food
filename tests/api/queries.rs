//! "May I eat this?"

use serde_json::{Value, json};

use crate::world::{Reply, World, dish, item, jpeg};

fn menu() -> Value {
    json!({ "dishes": [
        dish("Smažený řízek", 38.0, &["fried"]),
        dish("Kuře s rýží", 9.0, &[]),
        dish("Guláš", 14.0, &["spicy"]),
        dish("Vařená zelenina", 4.0, &[]),
    ] })
}

fn titles(query: &Value) -> Vec<&str> {
    let dishes = query["dishes"].as_array().expect("dishes");
    dishes
        .iter()
        .filter_map(|dish| dish["title"].as_str())
        .collect()
}

#[tokio::test]
async fn a_menu_is_sorted_by_how_well_it_suits() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.fake.set(Reply::Json(menu()));
    let photo = jpeg("", 1000);
    let meta = json!({ "key": "menu-00001", "note": "co z toho?" });
    let query = admin
        .upload("/api/queries", &meta, Some((&photo, &photo)))
        .await
        .ok();
    assert_eq!(query["analysis"]["state"], "pending");
    let query = admin.finished("queries", &query["id"]).await;
    assert_eq!(
        titles(&query),
        ["Vařená zelenina", "Kuře s rýží", "Guláš", "Smažený řízek"]
    );
    let levels: Vec<_> = (0..4)
        .map(|n| &query["dishes"][n]["verdict"]["level"])
        .collect();
    assert_eq!(levels, ["ok", "ok", "careful", "avoid"]);
    assert_eq!(
        (&query["dishes"][0]["tip"], &query["dishes"][0]["typical"]),
        (&json!("bez omáčky"), &json!(true))
    );
    let request = &world.fake.requests()[0].1;
    assert_eq!(request["max_tokens"], 16_000);
    assert_eq!(request["output_config"]["effort"], "medium");

    let portions: Vec<_> = (0..4)
        .map(|n| &query["dishes"][n]["verdict"]["portion"])
        .collect();
    // A third of 38 g fits into 15 g.
    assert_eq!(portions[..3], [&Value::Null; 3]);
    assert_eq!(portions[3], 0.33);

    // The verdict follows what was eaten since, with the fat left today.
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let earlier = json!({
        "key": "lunch-0001", "date": today, "time": "00:00", "meal": another_meal(&query),
        "items": [item("sýr", 150.0, 500.0, 43.0)],
    });
    admin.post("/api/entries", earlier).await.ok();
    let query = admin.get("/api/queries/1").await.ok();
    assert_eq!(query["diet"]["left"], 7.0);
    assert_eq!(query["dishes"][1]["title"], "Kuře s rýží");
    assert_eq!(query["dishes"][1]["verdict"]["level"], "careful");
    assert_eq!(query["dishes"][1]["verdict"]["portion"], 0.75);
    assert_eq!(admin.get("/api/queries").await.ok()[0], query);
}

#[tokio::test]
async fn a_label_is_only_read() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let named = |name: Value, fat: f64| {
        Reply::Json(json!({ "label": {
            "name": name, "amount": 100, "unit": "ml", "prepared": false, "kj": 197, "kcal": 47,
            "fat": fat, "saturated_fat": null, "carbs": 4.8, "sugars": 4.8, "fiber": null,
            "protein": 3.4, "salt": 0.1,
        } }))
    };
    let table = |fat: f64| named(json!("Mléko krémové"), fat);
    let photo = jpeg("", 1000);
    let photo = Some((&photo[..], &photo[..]));
    let send = async |key: &str, reads: &str, photo| {
        let meta = json!({ "key": key, "reads": reads });
        admin.upload("/api/queries", &meta, photo).await
    };
    assert_eq!(send("label-0001", "label", None).await.status, 422);
    assert_eq!(send("label-0001", "meal", photo).await.status, 422);
    let noted = json!({ "key": "label-0001", "reads": "label", "note": "mléko" });
    let noted = admin.upload("/api/queries", &noted, None).await;
    assert_eq!(noted.status, 422, "a note has no table");

    world.fake.set(table(1.5));
    let query = send("label-0001", "label", photo).await.ok();
    assert_eq!(
        (
            &query["reads"],
            &query["label"],
            &query["analysis"]["state"]
        ),
        (&json!("label"), &Value::Null, &json!("pending"))
    );
    let repeated = send("label-0001", "label", photo).await.ok();
    assert_eq!(repeated["id"], query["id"]);
    let query = admin.finished("queries", &query["id"]).await;
    assert_eq!(query["dishes"], json!([]));
    let per_100 = json!({ "kcal": 47.0, "protein": 3.4, "carbs": 4.8, "fat": 1.5, "fat_high": 1.5,
                          "fiber": null, "saturated_fat": null, "sugars": 4.8, "salt": 0.1 });
    assert_eq!(
        query["label"],
        json!({ "name": "Mléko krémové", "unit": "ml", "per_100": per_100, "missing": [], "doubts": [],
                "flags": null, "is_open": true })
    );
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["analyses"]["spent"], 1);
    let request = &world.fake.requests()[0].1;
    assert_eq!(request["messages"][0]["content"][0]["type"], "image");

    // It is nowhere else.
    assert_eq!(admin.get("/api/queries").await.ok(), json!([]));
    let day = session["today"].as_str().expect("a date");
    let day = admin.get(&format!("/api/days/{day}")).await.ok();
    assert_eq!(day["entries"], json!([]));
    assert_eq!(admin.get("/api/foods").await.ok(), json!([]));

    // Another go, which says its doubts; then one that finds no table.
    let path = format!("/api/queries/{}/analyse", query["id"]);
    let again = async |query: &Value| {
        let change = json!({ "revision": query["revision"], "precise": true });
        admin.post(&path, change).await.ok();
        admin.finished("queries", &query["id"]).await
    };
    world.fake.set(table(0.0));
    let query = again(&query).await;
    let label = &query["label"];
    assert_eq!(label["doubts"][0]["code"], "more_energy");
    let message = label["doubts"][0]["message"].as_str().expect("a text");
    // It is milk, not a drink with alcohol.
    assert!(!message.contains("alkohol"), "{message}");
    assert!(label["per_100"]["fat_high"].as_f64() > Some(1.0), "{label}");
    // Without a name it says nothing against what is known of the product.
    world.fake.set(named(Value::Null, 1.5));
    let query = again(&query).await;
    let label = &query["label"];
    assert_eq!(
        json!([label["name"], label["flags"], label["is_open"]]),
        json!([null, null, false])
    );
    world.fake.set(Reply::Json(json!({ "label": null })));
    let query = again(&query).await;
    assert_eq!(query["analysis"]["failure"]["code"], "no_label");
    assert_eq!(admin.delete("/api/queries/1").await.status, 204);
}

#[tokio::test]
async fn a_query_is_not_eaten() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    let query = admin.ask("only-asked", "menu").await;
    let query = admin.finished("queries", &query["id"]).await;
    // Without the diet there is no verdict and the order stays.
    assert_eq!(titles(&query)[0], "Smažený řízek");
    assert_eq!(
        (&query["dishes"][0]["verdict"], &query["diet"]),
        (&Value::Null, &Value::Null)
    );
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today = today.as_str().expect("a date");
    let day = admin.get(&format!("/api/days/{today}")).await.ok();
    assert_eq!(
        (&day["entries"], &day["totals"]["kcal"]),
        (&json!([]), &json!(0.0))
    );
    let period = format!("from={today}&to={today}");
    let statistics = admin.get(&format!("/api/statistics?{period}")).await.ok();
    assert_eq!(statistics["days"], json!([]));
    let export = admin.get(&format!("/api/export/csv?{period}")).await;
    assert_eq!(export.text.lines().count(), 1);
    assert_eq!(
        admin.get("/api/recent").await.ok(),
        json!({ "items": [], "meals": [] })
    );
}

#[tokio::test]
async fn a_double_tap_eats_a_dish_once() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.fake.set(Reply::Json(menu()));
    admin.ask("eat-this-1", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let position = &query["dishes"][1]["position"];
    let path = format!("/api/queries/1/dishes/{position}/eat");
    let form = json!({ "revision": query["revision"], "time": "12:30" });
    let (one, two) = tokio::join!(
        admin.post(&path, form.clone()),
        admin.post(&path, form.clone())
    );
    let (one, two) = (one.ok(), two.ok());
    assert_eq!(one, two);
    assert_eq!(
        (&one["title"], &one["meal"]),
        (&json!("Kuře s rýží"), &json!("lunch"))
    );
    assert_eq!(
        (&one["analysis"], &one["totals"]["fat_high"]),
        (&Value::Null, &json!(9.0))
    );
    let day = admin
        .get(&format!(
            "/api/days/{}",
            one["date"].as_str().expect("a date")
        ))
        .await
        .ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(1));
    assert_eq!(world.fake.requests().len(), 1);
    let query = admin.get("/api/queries/1").await.ok();
    assert_eq!(query["dishes"][1]["entry_id"], one["id"]);
    // The entry lives on without the query, and the query without the entry.
    let deleted = admin.delete(&format!("/api/entries/{}", one["id"])).await;
    assert_eq!(deleted.status, 204);
    let again = admin.post(&path, form.clone()).await.ok();
    assert_ne!(again["id"], one["id"]);
    assert_eq!(admin.delete("/api/queries/1").await.status, 204);
    assert_eq!(
        admin
            .get(&format!("/api/entries/{}", again["id"]))
            .await
            .status,
        200
    );
    assert_eq!(admin.post(&path, form).await.status, 404);
}

#[tokio::test]
async fn a_new_estimate_replaces_the_dishes() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    admin.ask("again-0001", "menu").await;
    let old = admin.finished("queries", &json!(1)).await;
    world
        .fake
        .set(Reply::Json(json!({ "dishes": [dish("Kaše", 3.0, &[])] })));
    let again = json!({ "revision": old["revision"], "precise": true });
    admin
        .post("/api/queries/1/analyse", again.clone())
        .await
        .ok();
    assert_eq!(
        admin.post("/api/queries/1/analyse", again).await.status,
        409
    );
    let new = admin.finished("queries", &json!(1)).await;
    assert_eq!(titles(&new), ["Kaše"]);
    // The page still shows the old dishes.
    let form = json!({ "revision": old["revision"] });
    assert_eq!(
        admin.post("/api/queries/1/dishes/0/eat", form).await.status,
        409
    );
}

#[tokio::test]
async fn oversized_answers_are_cut() {
    let (world, admin) = World::new().await;
    let mut long = dish("Kaše", 3.0, &[]);
    long["tip"] = json!("a".repeat(100_000));
    let many = vec![dish("Kaše", 3.0, &[]); 21];
    let huge = vec![dish("Kaše", 3.0, &[]); 20_000];
    for (n, (dishes, kept)) in [(many, 20), (vec![long], 1), (huge, 0)]
        .into_iter()
        .enumerate()
    {
        world.fake.set(Reply::Json(json!({ "dishes": dishes })));
        let query = admin.ask(&format!("oversized-{n}"), "menu").await;
        let query = admin.finished("queries", &query["id"]).await;
        let state = if kept > 0 { "done" } else { "failed" };
        assert_eq!(query["analysis"]["state"], state);
        assert_eq!(query["dishes"].as_array().map(Vec::len), Some(kept));
        if kept == 1 {
            assert_eq!(query["dishes"][0]["tip"], Value::Null);
        }
    }
}

#[tokio::test]
async fn what_was_eaten_is_not_forgotten_by_a_new_estimate() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    admin.ask("eaten-0001", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let eat = "/api/queries/1/dishes/1/eat";
    let entry = admin
        .post(eat, json!({ "revision": query["revision"] }))
        .await
        .ok();
    let again = json!({ "revision": query["revision"], "precise": true });
    let refused = admin.post("/api/queries/1/analyse", again.clone()).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    let shown = admin.get("/api/queries/1").await.ok();
    assert_eq!(shown["dishes"][1]["entry_id"], entry["id"]);
    assert_eq!(shown["revision"], query["revision"]);
    assert_eq!(world.fake.requests().len(), 1);

    // Once the entry is deleted, it goes on; and nothing old is eaten then.
    admin.delete(&format!("/api/entries/{}", entry["id"])).await;
    world.fake.close();
    let running = admin.post("/api/queries/1/analyse", again).await.ok();
    let late = json!({ "revision": running["revision"] });
    assert_eq!(admin.post(eat, late).await.status, 409);
    world.fake.open();
    admin.finished("queries", &json!(1)).await;
}

#[tokio::test]
async fn dishes_from_before_the_diet_are_not_called_fine() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    admin.ask("before-001", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    assert_eq!(query["dishes"][0]["flags"], Value::Null);
    admin.start_diet().await;
    let query = admin.get("/api/queries/1").await.ok();
    assert_eq!(query["dishes"][0]["title"], "Vařená zelenina");
    assert_eq!(query["dishes"][0]["verdict"]["level"], "careful");
    let form = json!({ "revision": query["revision"] });
    let path = "/api/queries/1/dishes/3/eat";
    let entry = admin.post(path, form).await.ok();
    assert_eq!(
        (&entry["flags"], &entry["verdict"]["level"]),
        (&Value::Null, &json!("careful"))
    );
}

#[tokio::test]
async fn the_same_restart_rules_apply() {
    let (mut world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    world.fake.close();
    admin.ask("restarted1", "menu").await;
    assert_eq!(admin.ask("restarted1", "menu").await["id"], 1);
    world.fake.received(1).await;
    world.restart().await;
    world.fake.open();
    let admin = world.again(&admin);
    let query = admin.get("/api/queries/1").await.ok();
    assert_eq!(query["analysis"]["failure"]["code"], "interrupted");
    let again = json!({ "revision": query["revision"] });
    admin.post("/api/queries/1/analyse", again).await.ok();
    assert_eq!(titles(&admin.finished("queries", &json!(1)).await).len(), 4);
    // A key of a query makes no entry.
    let meta = json!({ "key": "restarted1", "note": "menu" });
    assert_eq!(
        admin
            .upload("/api/entries/analyse", &meta, None)
            .await
            .status,
        409
    );
}

#[tokio::test]
async fn eating_a_dish_moves_nothing_and_agrees_with_the_diary() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let day = today.as_str().expect("a date");
    // 16 g of fat are left.
    let lunch =
        json!({ "key": "lunch-0001", "date": day, "items": [item("sýr", 150.0, 500.0, 34.0)] });
    admin.post("/api/entries", lunch).await.ok();
    let dishes = [("A", 12.0), ("B", 14.0), ("C", 15.0), ("D", 20.0)];
    let dishes = dishes.map(|(title, fat)| dish(title, fat, &[]));
    world.fake.set(Reply::Json(json!({ "dishes": dishes })));
    let query = admin.ask("order-0001", "menu").await;
    let query = admin.finished("queries", &query["id"]).await;
    let order = titles(&query).join("");
    for dish in query["dishes"].as_array().expect("dishes") {
        let path = format!("/api/queries/1/dishes/{}/eat", dish["position"]);
        let form = json!({ "revision": query["revision"], "date": day, "portion": 0.7 });
        admin.post(&path, form).await.ok();
        let shown = admin.get("/api/queries/1").await.ok();
        assert_eq!(titles(&shown).join(""), order);
        let entries = admin.get(&format!("/api/days/{day}")).await.ok();
        for dish in shown["dishes"].as_array().expect("dishes") {
            let entries = entries["entries"].as_array().expect("entries");
            let Some(entry) = entries.iter().find(|entry| entry["id"] == dish["entry_id"]) else {
                continue;
            };
            assert_eq!(
                (&dish["verdict"], &dish["after"]),
                (&entry["verdict"], &entry["after"])
            );
        }
    }
}

#[tokio::test]
async fn a_dish_of_another_day_is_judged_by_that_day() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let menu = json!({ "dishes": [dish("Kuře", 9.0, &[]), dish("Ryba", 8.0, &[])] });
    world.fake.set(Reply::Json(menu));
    admin.ask("other-day", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let cheese = json!({ "key": "cheese-01", "date": "2026-03-01", "time": "08:00",
                "items": [item("sýr", 150.0, 500.0, 45.0)] });
    admin.post("/api/entries", cheese).await.ok();
    let chicken = &query["dishes"][1];
    let path = format!("/api/queries/1/dishes/{}/eat", chicken["position"]);
    let form = json!({ "revision": query["revision"], "date": "2026-03-01", "time": "12:00" });
    let entry = admin.post(&path, form).await.ok();
    assert_eq!(entry["verdict"]["level"], "careful");
    let shown = admin.get("/api/queries/1").await.ok();
    assert_eq!(shown["diet"], query["diet"], "nothing of it is from today");
    let eaten = &shown["dishes"][1];
    assert_eq!(
        (&eaten["verdict"], &eaten["after"]),
        (&entry["verdict"], &entry["after"])
    );
    assert_eq!(shown["dishes"][0], query["dishes"][0]);
}

#[tokio::test]
async fn a_question_keeps_the_time_it_was_asked() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    let now = jiff::Timestamp::now().as_second();
    let hour = 3600;
    for (n, asked, expected) in [
        (1, now - 5 * hour, now - 5 * hour),
        (2, now + 5 * hour, now),
        (3, 0, now - 7 * 24 * hour),
    ] {
        let meta = json!({ "key": format!("asked-000{n}"), "note": "menu", "asked": asked });
        let query = admin.upload("/api/queries", &meta, None).await.ok();
        let created = query["created"].as_i64().expect("a time");
        assert!(
            (expected..expected + 60).contains(&created),
            "{n} {created}"
        );
    }
}

/// The meal that is usual at the time of the test.
fn meal_now(query: &Value) -> Value {
    query["diet"]["meal_so_far"]["meal"].clone()
}

/// One that is neither now nor next.
fn another_meal(query: &Value) -> &'static str {
    match meal_now(query).as_str() {
        Some("breakfast" | "morning_snack" | "late_snack") => "dinner",
        _ => "breakfast",
    }
}

#[tokio::test]
async fn soup_counts_before_the_main_course() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let day = today.as_str().expect("a date");
    let menu = json!({ "dishes": [dish("Hlavní", 5.0, &[]), dish("Ovoce", 0.0, &[])] });
    world.fake.set(Reply::Json(menu));
    admin.ask("course-001", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let meal = meal_now(&query);
    assert_eq!(
        query["diet"]["meal_so_far"],
        json!({ "meal": meal, "fat": 0.0, "fat_high": 0.0, "missing": 0 })
    );
    let main = |query: &Value| {
        let dishes = query["dishes"].as_array().expect("dishes");
        let main = dishes.iter().find(|dish| dish["title"] == "Hlavní");
        main.expect("the main course").clone()
    };
    assert_eq!(main(&query)["verdict"]["level"], "ok");
    assert_eq!(main(&query)["verdict"]["meal_so_far"], Value::Null);

    // Soup at this meal, something else at another one, and a mystery.
    let write = async |key: &str, meal: &Value, fat: f64| {
        let items = json!([item("jídlo", 300.0, 300.0, fat)]);
        let entry = json!({ "key": key, "date": day, "meal": meal, "items": items });
        admin.post("/api/entries", entry).await.ok()
    };
    write("course-002", &meal, 14.0).await;
    write("course-003", &json!(another_meal(&query)), 9.0).await;
    world.fake.set(Reply::Status(500));
    let mystery = json!({ "key": "course-004", "note": "něco", "date": day, "meal": meal });
    admin
        .upload("/api/entries/analyse", &mystery, None)
        .await
        .ok();
    let query = admin.get("/api/queries/1").await.ok();
    if meal_now(&query) != meal {
        // The next meal of the day has just begun.
        return;
    }
    let so_far = json!({ "meal": meal, "fat": 14.0, "fat_high": 14.0, "missing": 1 });
    assert_eq!(query["diet"]["meal_so_far"], so_far);
    let verdict = &main(&query)["verdict"];
    assert_eq!(verdict["causes"], json!(["meal_so_far"]), "{verdict}");
    assert_eq!(verdict["meal_so_far"], so_far);

    let path = format!("/api/queries/1/dishes/{}/eat", main(&query)["position"]);
    let form = json!({ "key": "course-005", "revision": query["revision"], "meal": meal });
    let entry = admin.post(&path, form).await.ok();
    let shown = admin.get("/api/queries/1").await.ok();
    assert_eq!(main(&shown)["verdict"], entry["verdict"]);
    let whole = admin.get(&format!("/api/days/{day}")).await.ok();
    let meals = whole["meals"].as_array().expect("meals");
    let sum = meals
        .iter()
        .find(|sum| sum["meal"] == meal)
        .expect("a meal");
    assert_eq!(sum["verdict"]["level"], entry["verdict"]["level"], "{sum}");
}

#[tokio::test]
async fn a_dish_is_eaten_once_with_any_key() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(menu()));
    admin.ask("eat-key-01", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let path = "/api/queries/1/dishes/1/eat";
    let form = |key: &str, portion: f64| {
        json!({ "key": key, "revision": query["revision"], "portion": portion,
                "date": "2026-03-01" })
    };
    let entry = admin.post(path, form("tap-00001", 1.0)).await.ok();
    // The answer got lost; the user wants a half now, and in another window.
    for key in ["tap-00001", "tap-00002"] {
        let again = admin.post(path, form(key, 0.5)).await.ok();
        assert_eq!(again, entry, "{key}");
    }
    // The key goes before the revision and the query.
    let mut stale = form("tap-00001", 1.0);
    stale["revision"] = json!(0);
    assert_eq!(admin.post(path, stale).await.ok(), entry);
    assert_eq!(admin.delete("/api/queries/1").await.status, 204);
    assert_eq!(admin.post(path, form("tap-00002", 1.0)).await.ok(), entry);
    assert_eq!(admin.post(path, form("tap-00003", 1.0)).await.status, 404);
    let by_hand = |key: &str| {
        json!({ "key": key, "date": "2026-03-01", "title": "Kuře s rýží",
                "items": [item("kuře", 100.0, 200.0, 9.0)] })
    };
    let same = admin.post("/api/entries", by_hand("tap-00002")).await.ok();
    assert_eq!(same["id"], entry["id"]);
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(1));

    // Undo with one key uses up both.
    assert_eq!(admin.delete("/api/keys/tap-00002").await.status, 204);
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["entries"], json!([]));
    for key in ["tap-00001", "tap-00002"] {
        assert_eq!(admin.post(path, form(key, 1.0)).await.status, 409, "{key}");
        let late = admin.post("/api/entries", by_hand(key)).await;
        assert_eq!(late.status, 409, "{key}");
        assert!(late.message().contains("smazané"));
    }
}

#[tokio::test]
async fn with_nothing_left_the_lightest_dish_comes_first() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let session = admin.get("/api/session").await.ok();
    let day = session["today"].as_str().expect("a date").to_owned();
    // By the verdict cream would go before the fried one, by grams after it.
    let dishes = [
        dish("Rizoto", 21.0, &["cream"]),
        dish("Placky", 14.0, &["fried"]),
        dish("Polévka", 5.0, &[]),
    ];
    world.fake.set(Reply::Json(json!({ "dishes": dishes })));
    admin.ask("spent-0001", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    assert_eq!(query["nothing_left"], Value::Null);
    let now = &query["diet"]["now"];
    assert_eq!(now, &json!({ "meal": meal_now(&query), "left": 15.0 }));
    let day_path = format!("/api/days/{day}");
    let shown = admin.get(&day_path).await.ok();
    assert_eq!(shown["now"]["left"], 15.0);
    let other = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(
        (&other["now"], &other["diet"]["left"]),
        (&Value::Null, &json!(50.0))
    );

    // At another meal, so only the day is spent.
    let eaten = json!({
        "key": "spent-0002", "date": day, "meal": another_meal(&query), "flags": [],
        "items": [item("řízek", 300.0, 900.0, 60.0)],
    });
    admin.post("/api/entries", eaten).await.ok();
    let titles = |query: &Value| -> Vec<String> {
        let dishes = query["dishes"].as_array().expect("dishes").iter();
        dishes
            .map(|dish| dish["title"].as_str().expect("a title").to_owned())
            .collect()
    };
    let query = admin.get("/api/queries/1").await.ok();
    assert_eq!(titles(&query), ["Polévka", "Placky", "Rizoto"]);
    let position = |query: &Value, dish: usize| query["dishes"][dish]["position"].clone();
    let expected = json!({ "limit": "day", "lightest": position(&query, 0) });
    assert_eq!(query["nothing_left"], expected);
    let too_fat = |dish: usize| query["dishes"][dish]["verdict"]["too_fat"].clone();
    assert_eq!([too_fat(0), too_fat(1), too_fat(2)], [false, false, true]);
    let shown = admin.get(&day_path).await.ok();
    assert_eq!(shown["now"]["left"], 0.0);

    // Eating one of them moves nothing.
    let path = format!("/api/queries/1/dishes/{}/eat", position(&query, 0));
    let form = json!({ "key": "spent-0003", "revision": query["revision"] });
    admin.post(&path, form).await.ok();
    let after = admin.get("/api/queries/1").await.ok();
    assert_eq!(titles(&after), titles(&query));
    assert_eq!(after["nothing_left"], expected);

    // Nothing light.
    let menu =
        json!({ "dishes": [dish("Řízek", 30.0, &["fried"]), dish("Rizoto", 21.0, &["cream"])] });
    world.fake.set(Reply::Json(menu));
    admin.ask("spent-0012", "menu").await;
    let query = admin.finished("queries", &json!(2)).await;
    assert_eq!(titles(&query), ["Rizoto", "Řízek"]);
    let nothing = json!({ "limit": "day", "lightest": null });
    assert_eq!(query["nothing_left"], nothing);
}
