//! What the model costs because of whom, who may see that, and the daily limit
//! of single accounts.

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{Reply, User, World};

/// Of the usual answer in these tests: 4000 tokens there and 1200 back.
const HAIKU: i64 = 1_000;

fn database(world: &World) -> Connection {
    Connection::open(world.database()).expect("the database")
}

async fn eaten(user: &User, key: &str) -> Value {
    let entry = user.eat(key, "polévka").await;
    user.finished("entries", &entry["id"]).await
}

async fn limit(admin: &User, id: i64, limit: Value) -> Value {
    let users = admin.get("/api/users").await.ok();
    let account = users.as_array().expect("accounts").iter();
    let account = account.clone().find(|account| account["id"] == id);
    let revision = &account.expect("the account")["revision"];
    let change = json!({ "revision": revision, "limit": limit });
    let path = format!("/api/users/{id}/daily-analyses");
    admin.put(&path, change).await.ok()
}

#[tokio::test]
async fn every_answer_is_paid_whatever_comes_of_it() {
    let (world, admin) = World::new().await;
    let numbers = || async {
        let week = admin.get("/api/usage").await.ok()["weeks"][0].clone();
        ["requests", "unusable", "failed", "cost", "unpriced"]
            .map(|name| week[name].as_i64().expect("a number"))
    };
    assert_eq!(numbers().await, [0, 0, 0, 0, 0]);
    world.fake.work("claude-haiku-5-5", 4_000, 1_200);
    eaten(&admin, "paid-meal").await;
    assert_eq!(numbers().await, [1, 0, 0, HAIKU, 0]);

    // Of no use, but paid; and once more.
    world.fake.set(Reply::Stop("max_tokens"));
    let entry = eaten(&admin, "paid-cut-off").await;
    assert_eq!(entry["analysis"]["state"], "failed");
    world.fake.set(Reply::Stop("refusal"));
    let again = json!({ "revision": entry["revision"] });
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    admin.post(&path, again).await.ok();
    admin.finished("entries", &entry["id"]).await;
    assert_eq!(numbers().await, [3, 2, 0, 3 * HAIKU, 0]);

    // Nobody knows what an attempt without an answer costs.
    for (at, reply) in [Reply::Status(500), Reply::Garbage].into_iter().enumerate() {
        world.fake.set(reply);
        eaten(&admin, &format!("paid-nothing-{at}")).await;
    }
    assert_eq!(numbers().await, [5, 2, 2, 3 * HAIKU, 0]);

    // Another model than was asked, and one without a price.
    world.fake.set(Reply::Json(crate::world::soup()));
    world.fake.work("claude-sonnet-5", 4_000, 1_200);
    eaten(&admin, "paid-other").await;
    world.fake.work("claude-new-9", 4_000, 1_200);
    eaten(&admin, "paid-unknown").await;
    let sonnet = 8_000 + 12_000;
    assert_eq!(numbers().await, [7, 2, 2, 3 * HAIKU + sonnet, 1]);

    let database = database(&world);
    let mut rows = database
        .prepare("SELECT task, precise, result, model, input, output FROM model_call ORDER BY id")
        .expect("a query");
    let read = |row: &rusqlite::Row<'_>| {
        let (task, precise): (String, bool) = (row.get(0)?, row.get(1)?);
        let (result, model): (String, Option<String>) = (row.get(2)?, row.get(3)?);
        let tokens: (i64, i64) = (row.get(4)?, row.get(5)?);
        Ok(format!("{task} {precise} {result} {model:?} {tokens:?}"))
    };
    let rows = rows.query_map([], read).expect("rows");
    let rows: Vec<_> = rows.collect::<Result<_, _>>().expect("rows");
    assert_eq!(
        [&rows[0], &rows[1], &rows[3], &rows[5]],
        [
            "meal false used Some(\"claude-haiku-5-5\") (4000, 1200)",
            "meal false unusable Some(\"claude-haiku-5-5\") (4000, 1200)",
            "meal false failed None (0, 0)",
            "meal false used Some(\"claude-sonnet-5\") (4000, 1200)",
        ]
    );
}

#[tokio::test]
async fn a_deleted_meal_keeps_its_price() {
    let (world, admin) = World::new().await;
    world.fake.work("claude-haiku-5-5", 4_000, 1_200);
    let entry = eaten(&admin, "deleted-after").await;
    let gone = admin.delete(&format!("/api/entries/{}", entry["id"])).await;
    assert!(gone.status < 300, "{}", gone.text);
    // Another one goes while the model still thinks about it.
    world.fake.close();
    let entry = admin.eat("deleted-meanwhile", "polévka").await;
    let query = admin.ask("deleted-query", "menu").await;
    world.fake.received(3).await;
    for (kind, id) in [("entries", &entry["id"]), ("queries", &query["id"])] {
        let gone = admin.delete(&format!("/api/{kind}/{id}")).await;
        assert!(gone.status < 300, "{}", gone.text);
    }
    world.fake.open();
    let wait = async {
        loop {
            let usage = admin.get("/api/usage").await.ok();
            if usage["weeks"][0]["requests"] == 3 {
                return usage;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    let usage = tokio::time::timeout(std::time::Duration::from_secs(20), wait);
    let usage = usage.await.expect("the third answer");
    let (week, month) = (&usage["weeks"][0], &usage["months"][0]);
    assert_eq!(week["cost"], 3 * HAIKU);
    assert_eq!((&week["meals"], &week["days"]), (&json!(0), &json!(0)));
    assert_eq!(month["cost"], 3 * HAIKU);
}

#[tokio::test]
async fn an_interrupted_request_is_a_failed_one() {
    let (mut world, admin) = World::new().await;
    world.fake.close();
    admin.eat("interrupted", "polévka").await;
    // This one is deleted while the model thinks about it.
    let gone = admin.eat("interrupted-too", "polévka").await;
    world.fake.received(2).await;
    let gone = admin.delete(&format!("/api/entries/{}", gone["id"])).await;
    assert!(gone.status < 300, "{}", gone.text);
    let usage = admin.get("/api/usage").await.ok();
    assert_eq!(usage["weeks"][0]["requests"], 0, "they are not over");
    world.restart().await;
    let admin = world.again(&admin);
    let week = &admin.get("/api/usage").await.ok()["weeks"][0];
    assert_eq!(
        (&week["requests"], &week["failed"], &week["cost"]),
        (&json!(2), &json!(2), &json!(0))
    );
}

#[tokio::test]
async fn what_waits_is_not_sent_once_an_account_may_ask_nothing() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    world.fake.close();
    let mut waiting = Vec::new();
    for n in 0..5 {
        waiting.push(eva.eat(&format!("waiting-{n}"), "polévka").await);
    }
    let other = admin.eat("waiting-other", "polévka").await;
    world.fake.received(2).await;
    // Only a lower limit changes nothing for what was accepted.
    limit(&admin, 2, json!(1)).await;
    limit(&admin, 2, json!(0)).await;
    world.fake.open();
    for (at, entry) in waiting.iter().enumerate() {
        let entry = eva.finished("entries", &entry["id"]).await;
        let code = &entry["analysis"]["failure"]["code"];
        assert_eq!(code == "not_allowed", at >= 2, "{at}: {code}");
    }
    admin.finished("entries", &other["id"]).await;
    // Two that were with the model already, and the one of somebody else.
    assert_eq!(world.fake.requests().len(), 3);
    assert_eq!(eva.get("/api/usage").await.ok()["weeks"][0]["requests"], 2);
}

#[tokio::test]
async fn what_waits_is_refused_at_once_also_when_no_call_is_over() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let known = eaten(&eva, "refused-correction").await;
    world.fake.close();
    let mut running = Vec::new();
    for n in 0..2 {
        running.push(eva.eat(&format!("refused-running-{n}"), "polévka").await);
    }
    world.fake.received(3).await;
    let new = eva.eat("refused-new", "polévka").await;
    let change = json!({ "revision": known["revision"], "correction": "a rohlík" });
    let path = format!("/api/entries/{}/analyse", known["id"]);
    eva.post(&path, change).await.ok();
    let spent = || async { eva.get("/api/session").await.ok()["analyses"]["spent"].clone() };
    let before = spent().await;

    limit(&admin, 2, json!(0)).await;
    // The model still answers nobody.
    let new = eva.finished("entries", &new["id"]).await;
    assert_eq!(new["analysis"]["failure"]["code"], "not_allowed");
    let corrected = eva.finished("entries", &known["id"]).await;
    assert_eq!(
        corrected["analysis"]["failure"],
        json!({
            "code": "not_allowed",
            "message": "Rozbory má tvůj účet vypnuté, zapnout je může správce. \
                        Hodnoty zůstaly, jak byly, změnit je můžeš ručně."
        })
    );
    assert_eq!(corrected["items"], known["items"]);
    for entry in &running {
        let entry = eva.get(&format!("/api/entries/{}", entry["id"])).await.ok();
        assert_eq!(entry["analysis"]["state"], "running");
    }

    world.fake.open();
    for entry in &running {
        let entry = eva.finished("entries", &entry["id"]).await;
        assert_eq!(entry["analysis"]["state"], "done");
    }
    assert_eq!(world.fake.requests().len(), 3);
    assert_eq!(spent().await, before);
    assert_eq!(eva.get("/api/usage").await.ok()["weeks"][0]["requests"], 3);
}

#[tokio::test]
async fn a_lower_limit_lets_what_was_accepted_run() {
    let (world, admin) = World::new().await;
    world.fake.close();
    let mut waiting = Vec::new();
    for n in 0..4 {
        waiting.push(admin.eat(&format!("accepted-{n}"), "polévka").await);
    }
    world.fake.received(2).await;
    limit(&admin, 1, json!(1)).await;
    world.fake.open();
    for entry in waiting {
        let entry = admin.finished("entries", &entry["id"]).await;
        assert_eq!(entry["analysis"]["state"], "done");
    }
}

/// All names of members, at any depth.
fn names(value: &Value, all: &mut Vec<String>) {
    match value {
        Value::Object(members) => {
            for (name, value) in members {
                all.push(name.clone());
                names(value, all);
            }
        }
        Value::Array(values) => values.iter().for_each(|value| names(value, all)),
        _ => {}
    }
}

#[tokio::test]
async fn an_administrator_sees_numbers_and_others_only_their_own() {
    let (world, admin) = World::new().await;
    world.fake.work("claude-haiku-5-5", 4_000, 1_200);
    let eva = world.user(&admin, "eva").await;
    for key in ["seen-first", "seen-second"] {
        eaten(&eva, key).await;
    }
    let by_hand = json!({ "key": "seen-long-ago", "date": "2026-01-05", "time": "12:00",
        "title": "Rohlík", "flags": [], "items": [crate::world::item("rohlík", 50.0, 150.0, 1.0)] });
    eva.post("/api/entries", by_hand).await.ok();

    let all = admin.get("/api/activity").await.ok();
    let [first, second] = all["accounts"].as_array().expect("accounts").as_slice() else {
        panic!("{all}");
    };
    let (of_eva, of_admin) = if first["id"] == 2 {
        (first, second)
    } else {
        (second, first)
    };
    let week = &of_eva["week"];
    assert_eq!(
        (
            &week["days"],
            &week["meals"],
            &week["requests"],
            &week["cost"]
        ),
        (&json!(1), &json!(2), &json!(2), &json!(2 * HAIKU))
    );
    assert_eq!(of_admin["week"]["requests"], 0);
    assert!(of_eva["used_on"].is_string() && of_admin["used_on"].is_string());
    let past = admin.get("/api/activity/2").await.ok();
    assert_eq!(
        (&past["default_limit"], &past["most_limit"]),
        (&json!(30), &json!(200))
    );
    let size = |name: &str| all["database"][name].as_i64().expect("a size");
    assert!(size("bytes") > size("photos") && size("photos") == 0);

    let months = past["months"].as_array().expect("months");
    let oldest = months.last().expect("a month");
    assert_eq!(
        (
            &oldest["from"],
            &oldest["to"],
            &oldest["meals"],
            &oldest["requests"]
        ),
        (
            &json!("2026-01-01"),
            &json!("2026-01-31"),
            &json!(1),
            &json!(0)
        )
    );
    assert_eq!(past["weeks"][0], *week);
    assert_eq!(admin.get("/api/activity/9").await.status, 404);

    // Nothing but numbers, days and the id.
    let mut found = Vec::new();
    names(&all, &mut found);
    names(&past, &mut found);
    found.sort_unstable();
    found.dedup();
    assert_eq!(
        found,
        [
            "accounts",
            "bytes",
            "cost",
            "database",
            "days",
            "default_limit",
            "failed",
            "from",
            "id",
            "lost_models",
            "meals",
            "months",
            "most_limit",
            "photos",
            "preset",
            "requests",
            "since",
            "to",
            "unpriced",
            "unusable",
            "used_on",
            "week",
            "weeks"
        ]
    );

    for path in ["/api/activity", "/api/activity/1", "/api/activity/2"] {
        assert_eq!(eva.get(path).await.status, 403, "{path}");
        assert_eq!(world.visitor().get(path).await.status, 401, "{path}");
    }
    let own = eva.get("/api/usage").await.ok();
    assert_eq!((&own["spent"], &own["limit"]), (&json!(2), &json!(30)));
    assert_eq!(own["weeks"], past["weeks"]);
    assert_eq!(admin.get("/api/usage").await.ok()["spent"], 0);
}

#[tokio::test]
async fn the_last_use_is_a_day_written_once() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let used_on = || {
        let read = |row: &rusqlite::Row<'_>| row.get::<_, Option<String>>(0);
        let database = database(&world);
        database.query_row("SELECT used_on FROM user WHERE name = 'eva'", [], read)
    };
    assert_eq!(used_on(), Ok(None), "logging in alone is no use");
    let today = eva.get("/api/session").await.ok()["today"].clone();
    eva.get("/api/recent").await.ok();
    assert_eq!(used_on().expect("a day").as_deref(), today.as_str());
    // Nothing is written any more, so not even a locked database is in the way.
    let lock = world.locked();
    let started = std::time::Instant::now();
    eva.get("/api/recent").await.ok();
    assert!(started.elapsed() < std::time::Duration::from_millis(900));
    // And one that cannot be written does not keep anybody from reading.
    drop(lock);
    database(&world)
        .execute("UPDATE user SET used_on = '2026-01-01'", [])
        .expect("an older day");
    let _lock = world.locked();
    eva.get("/api/recent").await.ok();
}

#[tokio::test]
async fn a_limit_of_an_account_is_valid_at_once_and_only_for_it() {
    let (world, admin) = World::with(|config| config.daily_analyses = 1).await;
    let eva = world.user(&admin, "eva").await;
    let code = |entry: &Value| entry["analysis"]["failure"]["code"].clone();
    eaten(&eva, "own-limit-1").await;
    assert_eq!(code(&eaten(&eva, "own-limit-2").await), "daily_limit");

    let account = limit(&admin, 2, json!(4)).await;
    assert_eq!(account["daily_analyses"], 4);
    let session = eva.get("/api/session").await.ok();
    let analyses = ["available", "limit", "spent"].map(|name| &session["analyses"][name]);
    assert_eq!(analyses, [&json!(true), &json!(4), &json!(1)]);
    let eats = (0..8).map(|n| {
        let eva = eva.clone();
        tokio::spawn(async move { eaten(&eva, &format!("own-parallel-{n}")).await })
    });
    let mut done = 0;
    for eat in eats.collect::<Vec<_>>() {
        let analysis = eat.await.expect("an answer")["analysis"].clone();
        done += u32::from(analysis["state"] == "done");
    }
    assert_eq!((done, world.fake.requests().len()), (3, 4));

    // Less than was spent already: nothing more today.
    limit(&admin, 2, json!(2)).await;
    assert_eq!(code(&eaten(&eva, "own-limit-3").await), "daily_limit");
    assert_eq!(code(&eaten(&admin, "own-limit-1").await), Value::Null);
    // The default again.
    assert_eq!(
        limit(&admin, 2, Value::Null).await["daily_analyses"],
        Value::Null
    );
    assert_eq!(eva.get("/api/usage").await.ok()["limit"], 1);
}

#[tokio::test]
async fn an_account_without_estimates_writes_on_by_hand() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    limit(&admin, 2, json!(0)).await;
    let entry = eaten(&eva, "none-first").await;
    let failure = &entry["analysis"]["failure"];
    assert_eq!(failure["code"], "not_allowed");
    let message = failure["message"].as_str().expect("a message");
    assert!(message.contains("vypnuté"), "{message}");
    let again = json!({ "revision": entry["revision"] });
    let again = eva.post("/api/entries/1/analyse", again).await;
    assert_eq!((again.status, again.message().as_str()), (422, message));
    let query = eva.ask("none-query", "menu").await;
    assert_eq!(query["analysis"]["failure"]["code"], "not_allowed");
    let by_hand = json!({ "key": "none-by-hand", "title": "Rohlík", "flags": [],
        "items": [crate::world::item("rohlík", 50.0, 150.0, 1.0)] });
    eva.post("/api/entries", by_hand).await.ok();
    assert_eq!(world.fake.requests().len(), 0);
    let usage = eva.get("/api/usage").await.ok();
    assert_eq!(
        (
            &usage["spent"],
            &usage["limit"],
            &usage["weeks"][0]["requests"]
        ),
        (&json!(0), &json!(0), &json!(0))
    );
    // Allowed again, the stored one can be estimated.
    limit(&admin, 2, json!(1)).await;
    let again = json!({ "revision": entry["revision"] });
    eva.post("/api/entries/1/analyse", again).await.ok();
    let entry = eva.finished("entries", &json!(1)).await;
    assert_eq!(entry["analysis"]["state"], "done");
}

#[tokio::test]
async fn only_an_administrator_sets_a_sensible_limit_over_the_present_state() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let path = "/api/users/2/daily-analyses";
    let change = |limit: Value| json!({ "revision": 1, "limit": limit });
    assert_eq!(eva.put(path, change(json!(200))).await.status, 403);
    for wrong in [json!(201), json!(-1), json!(1.5), json!("5")] {
        assert_eq!(admin.put(path, change(wrong)).await.status, 422);
    }
    // A forgotten limit is no default.
    assert_eq!(admin.put(path, json!({ "revision": 1 })).await.status, 422);
    admin.put(path, change(json!(200))).await.ok();
    assert_eq!(admin.put(path, change(json!(5))).await.status, 409);
    let missing = admin.put("/api/users/9/daily-analyses", change(json!(5)));
    assert_eq!(missing.await.status, 404);
    // It is a change of the account like the others, and they leave it alone.
    let blocked = json!({ "revision": 2, "role": "user", "blocked": true });
    let blocked = admin.put("/api/users/2", blocked).await.ok();
    assert_eq!(
        (&blocked["daily_analyses"], &blocked["revision"]),
        (&json!(200), &json!(3))
    );
}
