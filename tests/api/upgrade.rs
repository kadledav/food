//! A database of an older release is taken over with everything in it.

use axum::body::Body;
use axum::http::Request;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::products::{YOGURT, yogurt};
use crate::read::program;
use crate::world::{PASSWORD, User, World, jpeg};

const RELEASE_1: &str = include_str!("release-0.1.0.sql");
const RELEASE_2: &str = include_str!("release-0.2.0.sql");
const SCHEMA_3: &str = include_str!("schema-3.sql");
const SCHEMA_4: &str = include_str!("schema-4.sql");
const SCHEMA_12: &str = include_str!("schema-12.sql");
const SCHEMA_13: &str = include_str!("schema-13.sql");
const PRESENT: u32 = 16;

fn version(world: &World) -> u32 {
    let database = Connection::open(world.database()).expect("the database");
    database
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("a version")
}

async fn log_in(world: &World, name: &str) -> User {
    let answer = world.log_in(name, PASSWORD).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
    world.visitor().logged_in(&answer)
}

fn titles(day: &Value) -> Vec<&str> {
    let entries = day["entries"].as_array().expect("entries");
    entries
        .iter()
        .filter_map(|entry| entry["title"].as_str())
        .collect()
}

#[tokio::test]
async fn a_database_of_0_1_0_keeps_all_it_had() {
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(RELEASE_1).expect("the dump");
    };
    let mut world = World::over(dump, |_| {}).await;
    assert!(world.setup_code.is_none(), "there are accounts");
    assert_eq!(version(&world), PRESENT);
    // The second start has nothing to do.
    world.restart().await;
    let eva = log_in(&world, "eva").await;

    let first = eva.get("/api/days/2026-03-01").await.ok();
    assert_eq!(titles(&first), ["Tvaroh s rohlíkem", "Kuřecí prsa s rýží"]);
    assert_eq!(first["entries"][0]["portion"], 1.5);
    let analysis = &first["entries"][1]["analysis"];
    assert_eq!(analysis["question"]["text"], "Je v omáčce smetana?");
    let photo = &analysis["photo"];
    let photo = format!("/api/photos/{}/large/{}", photo["id"], photo["version"]);
    assert_eq!(eva.get(&photo.replace('"', "")).await.status, 200);
    let second = eva.get("/api/days/2026-03-02").await.ok();
    assert_eq!(second["entries"].as_array().map(Vec::len), Some(3));

    let query = &eva.get("/api/queries").await.ok()[0];
    let eaten = query["dishes"].as_array().expect("dishes");
    let eaten: Vec<_> = eaten.iter().filter(|d| !d["written"].is_null()).collect();
    assert_eq!(eaten.len(), 1);
    assert_eq!(eaten[0]["written"]["portion"], 1.0);

    // What is new has its default, the rest is as it was.
    let shown = eva.get("/api/profile").await.ok();
    let profile = &shown["profile"];
    assert_eq!(
        (&profile["pace"], &profile["target_weight_kg"]),
        (&json!(0.25), &Value::Null)
    );
    assert_eq!(profile["hand_cm"], 17.5);
    assert_eq!(shown["target"]["protein"], 100.0);
    let change = json!({ "revision": shown["revision"], "profile": profile });
    eva.put("/api/profile", change).await.ok();
    assert_eq!(eva.get("/api/foods").await.ok()[1]["name"], "Tvaroh");
    let weights = eva
        .get("/api/weights?from=2026-01-01&to=2100-12-31")
        .await
        .ok();
    assert_eq!(weights.as_array().map(Vec::len), Some(4));
    eva.get("/api/weights/trend?from=2026-01-01&to=2026-12-31")
        .await
        .ok();

    // A phone may repeat a request it sent to the old version.
    let entry = json!({ "key": "by-hand-01", "items": [] });
    let repeated = eva.post("/api/entries", entry).await.ok();
    assert_eq!(repeated["id"], first["entries"][0]["id"]);
    let deleted = json!({ "key": "deleted-01", "items": [] });
    assert_eq!(eva.post("/api/entries", deleted).await.status, 409);

    // And the new tables work.
    let meal = json!({ "key": "new-meal-1", "entry_id": first["entries"][0]["id"] });
    eva.post("/api/meals", meal).await.ok();
    let copies = json!({ "key": "new-copies", "dates": ["2026-03-05", "2026-03-06"] });
    let path = format!("/api/entries/{}/copies", first["entries"][0]["id"]);
    assert_eq!(
        eva.post(&path, copies).await.ok().as_array().map(Vec::len),
        Some(2)
    );
}

#[tokio::test]
async fn a_database_of_0_2_0_keeps_all_it_had() {
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(RELEASE_2).expect("the dump");
    };
    let mut world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    world.restart().await;
    let eva = log_in(&world, "eva").await;

    let first = eva.get("/api/days/2026-03-01").await.ok();
    assert_eq!(titles(&first), ["Tvaroh s rohlíkem", "Kuřecí prsa s rýží"]);
    assert_eq!(first["troubles"], json!([]));
    for entry in first["entries"].as_array().expect("entries") {
        assert_eq!(
            (&entry["trouble"], &entry["proposals"]),
            (&Value::Null, &json!([]))
        );
    }
    let eaten = eva.get("/api/days/2026-03-03").await.ok();
    assert_eq!(titles(&eaten), ["Moje snídaně"]);
    let meals = eva.get("/api/meals").await.ok();
    assert_eq!(meals[0]["title"], "Moje snídaně");
    let shown = eva.get("/api/profile").await.ok();
    assert_eq!(
        (
            &shown["profile"]["pace"],
            &shown["profile"]["adjustment_kcal"]
        ),
        (&json!(0.5), &json!(0.0))
    );

    // Repeated requests still find what they made, also after a new kind of
    // key was written.
    let trouble = json!({ "key": "trouble-01", "date": "2026-03-03", "time": "10:00" });
    eva.post("/api/troubles", trouble.clone()).await.ok();
    let meal = json!({ "key": "own-meal-1", "entry_id": first["entries"][0]["id"] });
    let repeated = eva.post("/api/meals", meal).await.ok();
    assert_eq!(repeated["id"], meals[0]["id"]);
    let path = format!("/api/meals/{}/eat", meals[0]["id"]);
    let again = eva.post(&path, json!({ "key": "eat-meal-1" })).await.ok();
    assert_eq!(again["id"], eaten["entries"][0]["id"]);
    eva.delete("/api/keys/copies-001").await;
    let copies = eva.get("/api/days/2026-03-04").await.ok();
    assert_eq!(titles(&copies), Vec::<&str>::new());
    eva.delete("/api/keys/trouble-01").await;
    assert_eq!(eva.post("/api/troubles", trouble).await.status, 409);
    let day = eva.get("/api/days/2026-03-03").await.ok();
    assert_eq!(day["troubles"], json!([]));
}

#[tokio::test]
async fn a_database_of_schema_3_keeps_all_it_had() {
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_3).expect("the dump");
    };
    let mut world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    world.restart().await;
    let eva = log_in(&world, "eva").await;

    let first = eva.get("/api/days/2026-03-01").await.ok();
    assert_eq!(titles(&first), ["Tvaroh s rohlíkem", "Kuřecí prsa s rýží"]);
    assert_eq!(first["entries"][0]["trouble"]["note"], "tlak");
    let item = &first["entries"][0]["items"][0];
    assert_eq!(
        (item.get("unit"), item.get("source"), item.get("code")),
        (None, None, None)
    );
    let second = eva.get("/api/days/2026-03-02").await.ok();
    assert_eq!(second["troubles"][0]["note"], "večer");
    assert_eq!(eva.get("/api/corrections").await.ok()[0]["name"], "polévka");
    let corrected = &eva.get("/api/days/2026-03-08").await.ok()["entries"][0];
    assert_eq!(corrected["items"].as_array().map(Vec::len), Some(2));
    let path = format!("/api/entries/{}/undo-correction", corrected["id"]);
    let shown = json!({ "revision": corrected["revision"] });
    let before = eva.post(&path, shown).await.ok();
    assert_eq!(before["items"].as_array().map(Vec::len), Some(1));

    // Foods are for 100 g and have no codes, until they get one.
    let food = &eva.get("/api/foods").await.ok()[1];
    assert_eq!(
        (&food["name"], &food["unit"], &food["codes"]),
        (&json!("Tvaroh"), &json!("g"), &json!([]))
    );
    let mut change = food.clone();
    change["codes"] = json!([YOGURT]);
    let path = format!("/api/foods/{}", food["id"]);
    eva.put(&path, change).await.ok();
    let scan = format!("/api/barcodes/{YOGURT}");
    let found = eva.get(&scan).await.ok();
    assert_eq!(found["product"]["name"], "Tvaroh");
    world.products.set(YOGURT, yogurt());
    let admin = log_in(&world, "sprava").await;
    let found = admin.get(&scan).await.ok();
    assert_eq!(found["product"]["source"], "open_food_facts");

    // Old meals are eaten, and old keys still know what they made.
    let meal = &eva.get("/api/meals").await.ok()[0];
    let path = format!("/api/meals/{}/eat", meal["id"]);
    eva.post(&path, json!({ "key": "new-eaten-1" })).await.ok();
    let trouble = json!({ "key": "trouble-v4", "date": "2026-03-02", "time": "20:00" });
    let repeated = eva.post("/api/troubles", trouble).await.ok();
    assert_eq!(repeated["id"], second["troubles"][0]["id"]);
}

#[tokio::test]
async fn a_database_of_schema_4_keeps_all_it_had() {
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_4).expect("the dump");
    };
    let mut world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    world.restart().await;
    let eva = log_in(&world, "eva").await;

    // Nothing that was eaten looks incomplete now.
    let day = eva.get("/api/days/2026-03-09").await.ok();
    assert_eq!(titles(&day), ["Jogurt a limonáda"]);
    let entry = &day["entries"][0];
    assert_eq!(
        (&day["missing"], &entry["unknown"]),
        (&json!(0), &json!([]))
    );
    // Fat that was hidden in its items stays there.
    assert_eq!(entry["added_fat"], Value::Null);
    assert!(entry["items"][0].get("added").is_none());
    // Nobody had a second step of logging in before.
    let step = eva.get("/api/second-step").await.ok();
    assert_eq!(step, json!({ "state": "off" }));
    let sources: Vec<_> = (0..3).map(|n| &entry["items"][n]["source"]).collect();
    assert_eq!(sources, ["open_food_facts", "open_food_facts", "own_food"]);
    assert_eq!(entry["items"][1]["unit"], "ml");
    let half = &eva.get("/api/days/2026-03-10").await.ok()["entries"][0];
    assert_eq!(half["portion"], 0.5);

    // The tasks of the model got a new column.
    let asked = &eva.get("/api/days/2026-03-11").await.ok()["entries"][0];
    assert_eq!(
        asked["analysis"]["question"]["text"],
        "Je v omáčce smetana?"
    );
    let photo = &eva.get("/api/days/2026-03-01").await.ok()["entries"][1]["analysis"]["photo"];
    let photo = format!("/api/photos/{}/small/{}", photo["id"], photo["version"]);
    assert_eq!(eva.get(&photo.replace('"', "")).await.status, 200);
    let queries = eva.get("/api/queries").await.ok();
    assert_ne!(queries[0]["dishes"], json!([]));
    let path = format!("/api/queries/{}/analyse", queries[0]["id"]);
    let again = json!({ "revision": queries[0]["revision"], "note": "dort" });
    // Its dish was eaten, so it is refused, but it is still known what it was.
    assert_eq!(eva.post(&path, again).await.status, 422);
    let path = format!("/api/entries/{}/analyse", asked["id"]);
    let again = json!({ "revision": asked["revision"], "answer": "ne" });
    eva.post(&path, again).await.ok();
    assert_eq!(
        eva.finished("entries", &asked["id"]).await["analysis"]["state"],
        "done"
    );

    // An own meal is a recipe for one portion that nobody weighed.
    let meals = eva.get("/api/meals").await.ok();
    let meals = meals.as_array().expect("meals");
    assert_eq!(meals.len(), 2);
    for meal in meals {
        assert_eq!(
            (&meal["portions"], &meal["cooked_grams"]),
            (&json!(1), &Value::Null)
        );
        assert_eq!(
            (&meal["per_portion"], &meal["unknown"]),
            (&meal["totals"], &json!([]))
        );
    }
    let path = format!("/api/meals/{}/eat", meals[0]["id"]);
    let repeated = eva.post(&path, json!({ "key": "eat-meal-v4" })).await.ok();
    assert_eq!(repeated["id"], half["id"]);
    eva.delete("/api/keys/eat-meal-v4").await;
    assert_eq!(
        eva.get("/api/days/2026-03-10").await.ok()["entries"],
        json!([])
    );

    // Nobody had a key for shortcuts before.
    assert_eq!(eva.get("/api/shortcut-keys").await.ok(), json!([]));
    let made = eva.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    let made = made.await.ok();
    let today = Request::builder()
        .uri("/api/quick/today")
        .header(
            "authorization",
            format!("Bearer {}", made["secret"].as_str().unwrap_or_default()),
        )
        .body(Body::empty())
        .expect("a request");
    let said = world.visitor().send(today).await.ok();
    assert_eq!(said["ok"], true, "{said}");
}

/// The steps after schema 4.
const LATER: [&str; 11] = [
    include_str!("../../src/store/schema-5.sql"),
    include_str!("../../src/store/schema-6.sql"),
    include_str!("../../src/store/schema-7.sql"),
    include_str!("../../src/store/schema-8.sql"),
    include_str!("../../src/store/schema-9.sql"),
    include_str!("../../src/store/schema-10.sql"),
    include_str!("../../src/store/schema-11.sql"),
    include_str!("../../src/store/schema-12.sql"),
    include_str!("../../src/store/schema-13.sql"),
    include_str!("../../src/store/schema-14.sql"),
    include_str!("../../src/store/schema-15.sql"),
];

/// Makes a database of schema 4 one of this later version.
fn move_on(database: &Connection, to: u32) {
    for (step, version) in LATER.iter().zip(5..=to) {
        let set = format!("PRAGMA user_version = {version}");
        database.execute_batch(step).expect("a step");
        database.execute_batch(&set).expect("a version");
    }
}

#[tokio::test]
async fn photos_of_schema_11_stay_as_they_were() {
    // A thumbnail alone, as after 30 days, and a photo of many pages.
    let (small, large) = (jpeg("", 5_000), jpeg("", 500_000));
    let rows = |database: &Connection| -> Vec<Vec<rusqlite::types::Value>> {
        let mut rows = database
            .prepare("SELECT * FROM photo ORDER BY analysis_id")
            .expect("a query");
        let read = |row: &rusqlite::Row<'_>| (0..5).map(|at| row.get(at)).collect();
        let rows = rows.query_map([], read).expect("the photos");
        rows.collect::<Result<_, _>>().expect("the photos")
    };
    let mut before = Vec::new();
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_4).expect("the dump");
        move_on(&database, 11);
        for (id, version, large) in [(901, "aa", None), (902, "bb", Some(&large))] {
            let analysis = "INSERT INTO analysis (id, user_id, task, state, note, queued)
                 SELECT ?1, id, 'meal', 'done', '', 4102444800 FROM user WHERE name = 'eva'";
            database.execute(analysis, [id]).expect("an analysis");
            let photo = "INSERT INTO photo VALUES (?1, ?2, 4102444800, ?3, ?4)";
            let photo = database.execute(photo, rusqlite::params![id, version, small, large]);
            photo.expect("a photo");
            let entry = "INSERT INTO entry (user_id, date, time, meal, title, flags, analysis_id)
                 SELECT id, '2026-03-20', '12:00', 'lunch', 'Oběd', '[]', ?1 FROM user
                 WHERE name = 'eva'";
            database.execute(entry, [id]).expect("an entry");
        }
        before = rows(&database);
    };
    let world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    assert!(before.len() >= 2);
    let database = Connection::open(world.database()).expect("the database");
    assert!(rows(&database) == before, "a photo is another one");

    let eva = log_in(&world, "eva").await;
    let day = eva.get("/api/days/2026-03-20").await.ok();
    let entries = day["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 2);
    for (entry, large) in entries.iter().zip([false, true]) {
        let analysis = &entry["analysis"];
        assert_eq!(analysis["photo"]["large"], large);
        assert_eq!(analysis["more_photos"], json!([]));
    }
    let shown = eva.get("/api/photos/902/large/bb").await;
    assert!(shown.status == 200 && shown.bytes == large);
}

/// Saturated fat, sugars and salt of what was written before are unknown, and
/// nothing else of it is another.
#[tokio::test]
async fn what_schema_12_had_stays_and_the_rest_is_unknown() {
    // Everything but what a start may clean by its age.
    const TABLES: [(&str, &str); 5] = [
        (
            "item",
            "entry_id, position, name, grams, kcal, protein, carbs, fat, fat_high, fiber, unit,
                source, code, added",
        ),
        (
            "food",
            "id, user_id, revision, name, name_key, kcal, protein, carbs, fat, fat_high, fiber,
                flags, unit",
        ),
        (
            "entry",
            "id, user_id, revision, date, time, meal, title, portion, flags, confidence, label,
                analysis_id, proposals, before_correction, flags_said, unknown, added_fat",
        ),
        ("meal", "*"),
        ("correction", "*"),
    ];
    type Rows = Vec<Vec<rusqlite::types::Value>>;
    fn rows(database: &Connection, table: &str, columns: &str) -> Rows {
        let mut rows = database
            .prepare(&format!("SELECT {columns} FROM {table} ORDER BY 1, 2"))
            .expect("a query");
        let count = rows.column_count();
        let read = |row: &rusqlite::Row<'_>| (0..count).map(|at| row.get(at)).collect();
        let rows = rows.query_map([], read).expect("rows");
        rows.collect::<Result<_, _>>().expect("rows")
    }
    let mut before = Vec::new();
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_12).expect("the dump");
        before = TABLES
            .map(|(table, columns)| rows(&database, table, columns))
            .into();
    };
    let world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    let database = Connection::open(world.database()).expect("the database");
    for ((table, columns), before) in TABLES.into_iter().zip(before) {
        assert!(before.len() >= if table == "correction" { 1 } else { 2 });
        assert_eq!(rows(&database, table, columns), before, "{table}");
    }
    for table in ["item", "food"] {
        let new = rows(&database, table, "saturated_fat, sugars, salt");
        let unknown = |value: &rusqlite::types::Value| *value == rusqlite::types::Value::Null;
        assert!(new.iter().flatten().all(unknown), "{table}");
    }

    let eva = log_in(&world, "eva").await;
    let day = eva.get("/api/days/2026-05-04").await.ok();
    for values in [&day["totals"], &day["entries"][0]["totals"]] {
        for name in ["saturated_fat", "sugars", "salt"] {
            assert_eq!(values.get(name), Some(&Value::Null), "{name} in {values}");
        }
        assert_eq!(values.get("at_least"), None);
    }
    // Another amount of a product is counted from its package, as ever. That one
    // knows them, but the page says that they are unknown, and that holds.
    let snack = &day["entries"][1];
    let mut items = snack["items"].clone();
    for name in ["grams", "kcal", "protein", "carbs", "fat", "fat_high"] {
        let half = items[1][name].as_f64().expect("a number") / 2.0;
        items[1][name] = json!(half);
    }
    let change = json!({ "revision": snack["revision"], "date": "2026-05-04", "time": "16:00",
                         "title": "Svačina", "flags": [], "items": items });
    let path = format!("/api/entries/{}", snack["id"]);
    let changed = eva.put(&path, change).await.ok();
    let yogurt = &changed["items"][1];
    assert_eq!(
        (&yogurt["grams"], &yogurt["source"]),
        (&json!(75.0), &json!("open_food_facts"))
    );
    for name in ["saturated_fat", "sugars", "salt"] {
        assert_eq!(yogurt[name], Value::Null, "{name}");
    }
}

/// Every column of every table, before anything is cleaned by its age.
#[test]
fn schemas_14_and_15_take_no_value_away() {
    type Rows = Vec<Vec<rusqlite::types::Value>>;
    fn texts(database: &Connection, query: &str) -> Vec<String> {
        let mut texts = database.prepare(query).expect("a query");
        let texts = texts.query_map([], |row| row.get(0)).expect("texts");
        texts.collect::<Result<_, _>>().expect("texts")
    }
    fn rows(database: &Connection, table: &str, columns: &str) -> Rows {
        let mut rows = database
            .prepare(&format!("SELECT {columns} FROM {table} ORDER BY {columns}"))
            .expect("a query");
        let count = rows.column_count();
        let read = |row: &rusqlite::Row<'_>| (0..count).map(|at| row.get(at)).collect();
        let rows = rows.query_map([], read).expect("rows");
        rows.collect::<Result<_, _>>().expect("rows")
    }
    // One of 0.11, with a limit of an account and keys of shortcuts.
    let schema_14 = format!(
        "{SCHEMA_13};
         {};
         PRAGMA user_version = 14;
         UPDATE user SET daily_analyses = 7, used_on = '2026-05-04';
         INSERT INTO shortcut_key (user_id, name, digest, created, used)
         SELECT id, 'Telefon', 'digest of ' || id, 1767225600, 1767225700 FROM user;",
        LATER[9]
    );
    for (name, dump) in [
        ("12", SCHEMA_12),
        ("13", SCHEMA_13),
        ("14", schema_14.as_str()),
    ] {
        let path =
            std::env::temp_dir().join(format!("food-whole-{name}-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let database = Connection::open(&path).expect("a database");
        database.execute_batch(dump).expect("the dump");
        let tables = texts(
            &database,
            "SELECT name FROM sqlite_schema WHERE type = 'table'",
        );
        let before: Vec<_> = tables
            .iter()
            .map(|table| {
                let columns = format!("SELECT name FROM pragma_table_info('{table}')");
                let columns = texts(&database, &columns).join(", ");
                let rows = rows(&database, table, &columns);
                (table, columns, rows)
            })
            .collect();
        assert!(
            before
                .iter()
                .filter(|(_, _, rows)| !rows.is_empty())
                .count()
                > 10
        );
        // It only lists the accounts, but opens the database for that.
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_food"))
            .arg("google")
            .env("FOOD_DB", &path)
            .output()
            .expect("the command");
        assert!(run.status.success(), "{run:?}");
        let version = texts(
            &database,
            "SELECT CAST(user_version AS TEXT) FROM pragma_user_version",
        );
        assert_eq!(version, [PRESENT.to_string()]);
        for (table, columns, before) in before {
            assert_eq!(
                rows(&database, table, &columns),
                before,
                "{table} of {name}"
            );
        }
        let unknown = |value: &rusqlite::types::Value| *value == rusqlite::types::Value::Null;
        if name != "14" {
            let new = rows(&database, "user", "daily_analyses, models, used_on");
            assert!(
                new.iter().flatten().all(unknown),
                "the default, not used yet"
            );
        }
        // A key of a shortcut still never ends by itself, and none reads.
        let ends = rows(&database, "shortcut_key", "ends");
        assert!(ends.iter().flatten().all(unknown) && (name != "14" || !ends.is_empty()));
        assert!(rows(&database, "reading_key", "id").is_empty());
        drop(database);
        std::fs::remove_file(&path).expect("cleaned");
    }
}

/// What a model said before was written over, and nothing pretends to be it.
#[tokio::test]
async fn answers_from_before_schema_15_are_unknown() {
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_13).expect("the dump");
        // One still waits for its first answer.
        let waits = "UPDATE analysis SET state = 'pending', failure = NULL, note = 'polévka'
                     WHERE id = 8";
        assert_eq!(database.execute(waits, []).expect("it waits"), 1);
    };
    let world = World::over(dump, |_| {}).await;
    let read = async |user: &User| {
        let program = program(&world, user).await;
        let page = program.get("/api/read/entries?from=2026-05-01&to=2026-05-31");
        page.await.ok()["entries"].clone()
    };
    let answers = |entries: &Value, id: i64| {
        let mut entries = entries.as_array().expect("entries").iter();
        let entry = entries.find(|entry| entry["id"] == id).expect("the entry");
        ["first_answer", "last_answer"].map(|name| {
            let answer = entry["estimate"].get(name).expect("said");
            answer.get("title").cloned()
        })
    };
    let (eva, jan) = (log_in(&world, "eva").await, log_in(&world, "jan").await);
    assert_eq!(answers(&read(&eva).await, 5), [None, None]);

    let entry = eva.get("/api/entries/5").await.ok();
    let sentence = json!({ "revision": entry["revision"], "correction": "byla to polévka" });
    eva.post("/api/entries/5/analyse", sentence).await.ok();
    eva.finished("entries", &json!(5)).await;
    let soup = Some(json!("Bramborová polévka"));
    // It is not the first one, and only that is sure.
    assert_eq!(answers(&read(&eva).await, 5), [None, soup.clone()]);
    jan.finished("entries", &json!(11)).await;
    assert_eq!(answers(&read(&jan).await, 11), [soup, None]);
}

/// Whatever version a database had, its tables are those of a new one: also of
/// one of 0.5.0, which skips over 0.6.0.
#[tokio::test]
async fn every_database_ends_the_same() {
    async fn ends_as(version_before: u32) -> Vec<(String, String, Option<String>)> {
        let world = World::over(
            |path| {
                let database = Connection::open(path).expect("a database");
                if version_before == 0 {
                    return;
                }
                database.execute_batch(SCHEMA_4).expect("the dump");
                move_on(&database, version_before);
            },
            |_| {},
        )
        .await;
        assert_eq!(version(&world), PRESENT);
        let database = Connection::open(world.database()).expect("the database");
        let whole: String = database
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("a check");
        assert_eq!(whole, "ok");
        let mut objects = database
            .prepare("SELECT type, name, sql FROM sqlite_schema ORDER BY type, name")
            .expect("a query");
        objects
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("the schema")
            .collect::<Result<_, _>>()
            .expect("the schema")
    }

    let new = ends_as(0).await;
    for table in [
        "shortcut_key",
        "reading_key",
        "waist",
        "keeping",
        "second_step",
        "google",
        "further_photo",
        "model_call",
        "model_answer",
    ] {
        assert!(new.iter().any(|(_, name, _)| name == table), "{table}");
    }
    for before in [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] {
        assert_eq!(ends_as(before).await, new, "from version {before}");
    }
}

/// Schema 5 was in no release, but a development database may have it.
#[tokio::test]
async fn a_database_of_schema_5_keeps_its_recipes() {
    const RECIPE: &str = r#"{"title":"Rizoto","items":[],"flags":[],"unknown":["pasta"],
        "portions":4,"cooked_grams":null,"confidence":"low"}"#;
    let dump = |path: &std::path::Path| {
        let database = Connection::open(path).expect("a database");
        database.execute_batch(SCHEMA_4).expect("the dump");
        database
            .execute_batch(include_str!("../../src/store/schema-5.sql"))
            .expect("schema 5");
        let user: i64 = database
            .query_row("SELECT id FROM user WHERE name = 'eva'", [], |row| {
                row.get(0)
            })
            .expect("eva");
        database
            .execute(
                "INSERT INTO analysis (user_id, task, state, note, queued)
                 VALUES (?1, 'recipe', 'done', '300 g rýže\n2 lžíce pasty', 1770000000)",
                [user],
            )
            .expect("an analysis");
        let analysis = database.last_insert_rowid();
        database
            .execute(
                "INSERT INTO draft (user_id, created, analysis_id, recipe)
                 VALUES (?1, unixepoch(), ?2, ?3)",
                (user, analysis, RECIPE),
            )
            .expect("a draft");
        database
            .execute_batch(
                "UPDATE meal SET portions = 4, cooked_grams = 900, unknown = '[\"pasta\"]';
                 PRAGMA user_version = 5",
            )
            .expect("a recipe");
    };
    let world = World::over(dump, |_| {}).await;
    assert_eq!(version(&world), PRESENT);
    let eva = log_in(&world, "eva").await;
    let meals = eva.get("/api/meals").await.ok();
    for meal in meals.as_array().expect("meals") {
        assert_eq!(
            (&meal["portions"], &meal["cooked_grams"], &meal["unknown"]),
            (&json!(4), &json!(900.0), &json!(["pasta"]))
        );
    }
    let draft = &eva.get("/api/drafts/1").await.ok();
    assert_eq!(draft["analysis"]["note"], "300 g rýže\n2 lžíce pasty");

    // Its task is still a recipe: the model is asked for one.
    let again = json!({ "revision": draft["revision"], "precise": true });
    eva.post("/api/drafts/1/analyse", again).await.ok();
    eva.finished("drafts", &json!(1)).await;
    let requests = world.fake.requests();
    let (_, asked) = requests.last().expect("a request");
    let schema = &asked["output_config"]["format"]["schema"]["properties"];
    assert!(schema["cooked_grams"].is_object(), "{schema}");
}

#[tokio::test]
async fn a_failed_update_changes_nothing() {
    let path = std::env::temp_dir().join(format!("food-upgrade-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let database = Connection::open(&path).expect("a database");
    database.execute_batch(RELEASE_1).expect("the dump");
    // The second table of the update is in the way, so the first one is made.
    database
        .execute_batch("CREATE TABLE request_copy (x)")
        .expect("a table");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_food"))
        .args(["reset-password", "eva"])
        .env("FOOD_DB", &path)
        .output()
        .expect("the command");
    assert!(!run.status.success());
    let state: (u32, u32) = database
        .query_row(
            "SELECT (SELECT user_version FROM pragma_user_version),
                (SELECT count(*) FROM sqlite_schema WHERE name = 'meal')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the state");
    assert_eq!(state, (1, 0));
    drop(database);
    std::fs::remove_file(&path).expect("cleaned");
}

/// Whose the values are nobody has stored before schema 16. What shows a change
/// counts as one, and what shows nothing is left open.
#[tokio::test]
async fn whose_the_old_values_are_is_told_by_what_is_left_of_it() {
    // State, attempt, correction, revision, other columns of the entry, what
    // a note leads to, and whether it was changed by hand.
    type Old = (
        &'static str,
        u32,
        &'static str,
        u32,
        &'static str,
        &'static str,
        Option<bool>,
    );
    const OLD: [Old; 12] = [
        ("done", 1, "NULL", 2, "portion = 1", "estimate", Some(false)),
        // Moved to another day, or with values of an own food.
        ("done", 1, "NULL", 3, "portion = 1", "unsure", None),
        // Estimated twice; or once, changed and moved.
        ("done", 2, "NULL", 4, "portion = 1", "unsure", None),
        // A new estimate that failed says nothing about a change.
        ("failed", 2, "NULL", 3, "portion = 1", "unsure", None),
        // Changed by hand.
        ("done", 2, "NULL", 3, "portion = 1", "either", None),
        ("failed", 3, "NULL", 4, "portion = 1", "either", None),
        ("done", 1, "NULL", 3, "portion = 0.5", "either", Some(true)),
        ("done", 1, "NULL", 3, "flags_said = 1", "either", None),
        (
            "done",
            2,
            "NULL",
            3,
            "confidence = NULL",
            "either",
            Some(true),
        ),
        (
            "done",
            2,
            "'na másle'",
            4,
            "portion = 1",
            "either",
            Some(true),
        ),
        (
            "failed",
            3,
            "'nic'",
            5,
            "before_correction = '{\"title\":\"Oběd\",\"items\":[],\"flags\":[],\"confidence\":\"low\",\"portion\":1.0,\"proposals\":[],\"question\":null}'",
            "either",
            None,
        ),
        (
            "done",
            2,
            "'na másle'",
            4,
            "before_correction = '{\"title\":\"Oběd\",\"items\":[],\"flags\":[],\"confidence\":\"low\",\"portion\":1.0,\"proposals\":[],\"question\":null}'",
            "either",
            Some(false),
        ),
    ];
    for from in [14, 15] {
        let dump = |path: &std::path::Path| {
            let database = Connection::open(path).expect("a database");
            database.execute_batch(SCHEMA_4).expect("the dump");
            move_on(&database, from);
            for (id, (state, attempt, correction, revision, other, ..)) in (901..).zip(OLD) {
                database
                    .execute_batch(&format!(
                        "INSERT INTO analysis
                            (id, user_id, task, state, attempt, note, queued, correction)
                         SELECT {id}, id, 'meal', '{state}', {attempt}, 'dva rohlíky',
                            1770000000, {correction} FROM user WHERE name = 'eva';
                         INSERT INTO entry (id, user_id, revision, date, time, meal, title,
                            flags, confidence, analysis_id)
                         SELECT {id}, id, {revision}, '2026-03-20', '12:00', 'lunch', 'Oběd',
                            '[]', 'low', {id} FROM user WHERE name = 'eva';
                         INSERT INTO item (entry_id, position, name, grams, kcal, protein,
                            carbs, fat, fat_high, fiber)
                         VALUES ({id}, 0, 'rohlík', 80, 240, 8, 45, 2, 3, 2);
                         UPDATE entry SET {other} WHERE id = {id};"
                    ))
                    .expect("an entry");
            }
            if from == 15 {
                let answer =
                    "INSERT INTO model_answer VALUES (902, 1, NULL, 0, 'Oběd', 'low', '[]')";
                database.execute_batch(answer).expect("an answer");
            }
        };
        let world = World::over(dump, |_| {}).await;
        assert_eq!(version(&world), PRESENT);
        let eva = log_in(&world, "eva").await;
        let program = program(&world, &eva).await;
        let read = program.get("/api/read/entries?from=2026-03-20&to=2026-03-20");
        let read = read.await.ok()["entries"].clone();
        for (place, (id, old)) in (901..).zip(OLD).enumerate() {
            let entry = eva.get(&format!("/api/entries/{id}")).await.ok();
            assert_eq!(entry["on_note"], old.5, "from {from}: {old:?}");
            assert_eq!(read[place]["id"], id);
            assert_eq!(
                read[place]["changed_by_hand"],
                json!(old.6),
                "from {from}: {old:?}"
            );
        }
        // Nobody knows what an answer from before was made from.
        let answer = &read[1]["estimate"]["last_answer"];
        assert_eq!(answer["title"].is_string(), from == 15);
        assert_eq!(answer.get("note").is_some(), from == 15);
        assert_eq!(answer["note"], Value::Null);
        // The text of the old values comes back with them.
        let path = "/api/entries/902/note";
        let whole = json!({ "key": "note-00001", "mode": "estimate", "note": "polévka" });
        eva.post(path, whole).await.ok();
        let new = eva.finished("entries", &json!(902)).await;
        assert_eq!(new["on_note"], "estimate");
        let shown = json!({ "revision": new["revision"] });
        let back = eva
            .post("/api/entries/902/undo-correction", shown)
            .await
            .ok();
        assert_eq!(back["analysis"]["note"], "dva rohlíky");
        assert_eq!(
            (&back["title"], &back["on_note"]),
            (&json!("Oběd"), &json!("unsure"))
        );
    }
}
