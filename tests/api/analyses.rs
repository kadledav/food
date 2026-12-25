//! Entries that the model fills in.

use std::time::Duration;

use serde_json::{Value, json};

use crate::world::{API_KEY, Reply, World, dish, item, jpeg, soup};

#[tokio::test]
async fn a_photo_becomes_an_entry() {
    let (world, admin) = World::new().await;
    let (small, large) = (jpeg("GPS 50.1", 100), jpeg("GPS 50.1", 200_000));
    let meta = json!({
        "key": "photo-0001", "note": " dva  talíře ", "date": "2026-03-01", "time": "12:10",
    });
    world.fake.close();
    let answer = admin
        .upload("/api/entries/analyse", &meta, Some((&small, &large)))
        .await
        .ok();
    // At once, without waiting for the model.
    assert_eq!(answer["analysis"]["state"], "pending");
    assert_eq!(answer["analysis"]["note"], "dva talíře");
    assert_eq!(
        (&answer["meal"], &answer["time"]),
        (&json!("lunch"), &json!("12:10"))
    );
    world.fake.received(1).await;
    world.fake.open();
    let entry = admin.finished("entries", &answer["id"]).await;
    assert_eq!(entry["title"], "Bramborová polévka");
    assert_eq!(entry["totals"]["fat_high"], 11.0);
    assert_eq!(entry["revision"], 2);
    assert_eq!(entry["verdict"], Value::Null, "the diet is off");

    let photo = &entry["analysis"]["photo"];
    let path = |size: &str| {
        let version = photo["version"].as_str().expect("a version");
        format!("/api/photos/{}/{size}/{version}", photo["id"])
    };
    let shown = admin.get(&path("large")).await;
    assert_eq!(shown.status, 200);
    assert!(shown.bytes.len() > 200_000 && !shown.text.contains("GPS"));
    assert!(!admin.get(&path("small")).await.text.contains("GPS"));

    let requests = world.fake.requests();
    let (headers, request) = &requests[0];
    assert_eq!(
        headers["authorization"],
        format!("Bearer {API_KEY}").as_str()
    );
    assert_eq!(request["model"], "claude-haiku-5-5");
    assert_eq!(request["output_config"]["effort"], "medium");
    assert_eq!(request["max_tokens"], 8000);
    assert_eq!(request["output_config"]["format"]["type"], "json_schema");
    assert_eq!(request.get("fallbacks"), None);
    assert_eq!(request.get("temperature"), None);
    let content = &request["messages"][0]["content"];
    assert_eq!(content[0]["source"]["media_type"], "image/jpeg");
    assert_eq!(content[1]["text"], r#"{"note":"dva talíře"}"#);
    // Nothing about who asks.
    assert!(!request.to_string().contains("sprava"));

    // The day has it, and deleting it deletes the photo.
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["totals"]["kcal"], 160.0);
    assert_eq!(
        admin
            .delete(&format!("/api/entries/{}", entry["id"]))
            .await
            .status,
        204
    );
    assert_eq!(admin.get(&path("small")).await.status, 404);
}

#[tokio::test]
async fn a_repeated_upload_is_sent_once() {
    let (world, admin) = World::new().await;
    world.fake.close();
    let uploads = (0..5).map(|_| {
        let admin = admin.clone();
        tokio::spawn(async move { admin.eat("same-key-1", "polévka").await["id"].clone() })
    });
    for upload in uploads.collect::<Vec<_>>() {
        assert_eq!(upload.await.expect("an answer"), 1);
    }
    world.fake.open();
    admin.finished("entries", &json!(1)).await;
    assert_eq!(
        admin.eat("same-key-1", "polévka").await["analysis"]["state"],
        "done"
    );
    assert_eq!(world.fake.requests().len(), 1);
    assert_eq!(admin.get("/api/session").await.ok()["analyses"]["spent"], 1);

    // A late repetition does not bring back what was deleted.
    admin.delete("/api/entries/1").await;
    let meta = json!({ "key": "same-key-1", "note": "polévka" });
    let late = admin.upload("/api/entries/analyse", &meta, None).await;
    assert_eq!(late.status, 409);
    // The key of somebody else is another key.
    let eva = world.user(&admin, "eva").await;
    assert_eq!(eva.eat("same-key-1", "chléb").await["id"], 2);
}

#[tokio::test]
async fn broken_uploads_are_refused() {
    let (world, admin) = World::new().await;
    let photo = jpeg("", 100);
    let meta = json!({ "key": "broken-001" });
    let path = "/api/entries/analyse";
    let png = b"\x89PNG\r\n\x1a\n".as_slice();
    let too_large = jpeg("", 620 * 1024);
    for (meta, photo) in [
        (&meta, None),
        (&meta, Some((photo.as_slice(), &photo[..50]))),
        (&meta, Some((png, &photo))),
        (&meta, Some((&photo, png))),
        (&meta, Some((&photo, &too_large))),
        (&json!({ "note": "bez klíče" }), None),
        (&json!({ "key": "a b", "note": "chléb" }), None),
        (
            &json!({ "key": "long-note", "note": "a".repeat(501) }),
            None,
        ),
        (
            &json!({ "key": "wrong-time", "note": "chléb", "time": "25:00" }),
            None,
        ),
        (
            &json!({ "key": "wrong-date", "note": "chléb", "date": "1066-10-14" }),
            None,
        ),
    ] {
        let answer = admin.upload(path, meta, photo).await;
        assert_eq!(answer.status, 422, "{meta} {}", answer.text);
        assert!(!answer.message().is_empty(), "{}", answer.text);
    }
    assert!(world.fake.requests().is_empty());
}

#[tokio::test]
async fn an_edit_during_the_call_wins() {
    let (world, admin) = World::new().await;
    world.fake.close();
    let entry = admin.eat("edited-001", "polévka").await;
    world.fake.received(1).await;
    let mut change = json!({
        "revision": entry["revision"], "date": "2026-03-01", "time": "19:00", "meal": "dinner",
        "title": "", "flags": [], "items": [],
    });
    // Another time of the meal does not touch what the model works on.
    let moved = admin.put("/api/entries/1", change.clone()).await.ok();
    assert_eq!(moved["analysis"]["state"], "running");
    change["revision"] = moved["revision"].clone();
    change["items"] = json!([item("chléb", 60.0, 150.0, 1.0)]);
    let edited = admin.put("/api/entries/1", change).await.ok();
    assert_eq!(edited["analysis"]["state"], "done");
    world.fake.open();
    // When a second one is done, the first is certainly over too.
    let second = admin.eat("edited-002", "polévka").await;
    admin.finished("entries", &second["id"]).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let after = admin.get("/api/entries/1").await.ok();
    assert_eq!(after, edited);
    assert_eq!(after["title"], "chléb");
}

#[tokio::test]
async fn deleting_during_the_call_is_final() {
    let (world, admin) = World::new().await;
    world.fake.close();
    admin.eat("deleted-01", "polévka").await;
    world.fake.received(1).await;
    assert_eq!(admin.delete("/api/entries/1").await.status, 204);
    // The next one must not get the answer for the deleted one.
    let next = admin.eat("deleted-02", "guláš").await;
    assert_eq!(next["id"], 2);
    world.fake.received(2).await;
    world.fake.open();
    admin.finished("entries", &next["id"]).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(admin.get("/api/entries/1").await.status, 404);
    assert_eq!(admin.get("/api/entries/2").await.ok()["revision"], 2);
    let day = next["date"].as_str().expect("a date");
    let day = admin.get(&format!("/api/days/{day}")).await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn a_restart_sends_only_what_was_not_sent() {
    let (mut world, admin) = World::new().await;
    world.fake.close();
    for n in 1..=3 {
        admin
            .eat(&format!("restart-{n}"), &format!("jídlo {n}"))
            .await;
    }
    // Two are on their way, the third waits.
    world.fake.received(2).await;
    world.restart().await;
    let admin = world.again(&admin);
    for id in [1, 2] {
        let entry = admin.get(&format!("/api/entries/{id}")).await.ok();
        assert_eq!(entry["analysis"]["state"], "failed");
        assert_eq!(entry["analysis"]["failure"]["code"], "interrupted");
    }
    world.fake.open();
    let third = admin.finished("entries", &json!(3)).await;
    assert_eq!(third["analysis"]["state"], "done");
    assert_eq!(world.fake.requests().len(), 3);

    // Only the user sends it again, and a double tap does it once.
    let again = json!({ "revision": 1 });
    admin
        .post("/api/entries/1/analyse", again.clone())
        .await
        .ok();
    assert_eq!(
        admin.post("/api/entries/1/analyse", again).await.status,
        409
    );
    let first = admin.finished("entries", &json!(1)).await;
    assert_eq!(first["title"], "Bramborová polévka");
    assert_eq!(world.fake.requests().len(), 4);
}

#[tokio::test]
async fn the_daily_limit_holds_at_once() {
    let (world, admin) = World::with(|config| config.daily_analyses = 3).await;
    let eats = (0..8).map(|n| {
        let admin = admin.clone();
        tokio::spawn(async move {
            let entry = admin.eat(&format!("limit-key-{n}"), "polévka").await;
            admin.finished("entries", &entry["id"]).await["analysis"].clone()
        })
    });
    let mut done = 0;
    for eat in eats.collect::<Vec<_>>() {
        let analysis = eat.await.expect("an answer");
        if analysis["state"] == "done" {
            done += 1;
        } else {
            // The meal is not lost.
            assert_eq!(analysis["failure"]["code"], "daily_limit");
        }
    }
    assert_eq!((done, world.fake.requests().len()), (3, 3));
    let again = admin
        .post("/api/entries/1/analyse", json!({ "revision": 2 }))
        .await;
    assert_eq!(again.status, 422, "{}", again.text);
    // Queries share the limit; other people have their own.
    let query = admin.ask("limit-query", "menu").await;
    assert_eq!(query["analysis"]["failure"]["code"], "daily_limit");
    let eva = world.user(&admin, "eva").await;
    let entry = eva.eat("limit-key-0", "polévka").await;
    assert_eq!(
        eva.finished("entries", &entry["id"]).await["analysis"]["state"],
        "done"
    );
}

/// Only a meal is written also without its values.
#[tokio::test]
async fn over_the_daily_limit_each_kind_of_work_is_told_what_became_of_it() {
    let (_world, admin) = World::with(|config| config.daily_analyses = 1).await;
    let eaten = admin.eat("told-0001", "polévka").await;
    let eaten = admin.finished("entries", &eaten["id"]).await;
    let said = |answer: &Value| {
        assert_eq!(answer["analysis"]["failure"]["code"], "daily_limit");
        let message = answer["analysis"]["failure"]["message"].as_str();
        message.expect("a message").to_owned()
    };
    let meal = said(&admin.eat("told-0002", "polévka").await);
    assert!(meal.contains("Jídlo zůstane uložené"), "{meal}");

    let question = said(&admin.ask("told-0003", "menu").await);
    assert!(question.contains("Nic se nezapsalo"), "{question}");
    let meta = json!({ "key": "told-0004", "note": "rizoto" });
    let recipe = admin.upload("/api/drafts", &meta, None).await.ok();
    let recipe = said(&recipe);
    assert!(recipe.contains("Recept zůstane uložený"), "{recipe}");
    let meta = json!({ "key": "told-0005", "reads": "label" });
    let photo = jpeg("", 1000);
    let photo = Some((&photo[..], &photo[..]));
    let table = admin.upload("/api/queries", &meta, photo).await.ok();
    let table = said(&table);
    assert!(table.contains("opiš z obalu"), "{table}");
    for other in [question, recipe, table] {
        assert!(!other.contains("Jídlo zůstane"), "{other}");
    }

    let path = format!("/api/entries/{}/analyse", eaten["id"]);
    let change = json!({ "revision": eaten["revision"], "correction": "a rohlík" });
    let refused = admin.post(&path, change).await;
    assert_eq!(refused.status, 422);
    let message = refused.json()["message"].to_string();
    assert!(message.contains("hodnoty zůstaly, jak byly"), "{message}");
}

#[tokio::test]
async fn what_is_stored_over_the_daily_limit_has_a_bound() {
    let (world, admin) = World::with(|config| config.daily_analyses = 1).await;
    for n in 0..200 {
        // A day has room for 60.
        let date = format!("2026-03-{:02}", n / 60 + 1);
        let meta = json!({ "key": format!("stored-{n:03}"), "note": "polévka", "date": date });
        let sent = admin.upload("/api/entries/analyse", &meta, None).await;
        sent.ok();
    }
    let photo = jpeg("", 100);
    for path in ["/api/entries/analyse", "/api/queries"] {
        let meta = json!({ "key": "stored-more" });
        let refused = admin.upload(path, &meta, Some((&photo, &photo))).await;
        assert_eq!(refused.status, 429, "{}", refused.text);
        assert!(refused.message().contains("nejvýš 200"));
    }
    // A repeated request finds what it made, and others have their own room.
    admin.eat("stored-199", "polévka").await;
    let eva = world.user(&admin, "eva").await;
    for n in 0..2 {
        eva.eat(&format!("stored-{n:03}"), "polévka").await;
    }
    // What was refused left nothing behind and comes through later.
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let photos = || database.query_row("SELECT count(*) FROM photo", [], |row| row.get(0));
    assert_eq!(photos(), Ok(0));
    database
        .execute("UPDATE analysis SET queued = queued - 86400", [])
        .expect("a day later");
    let meta = json!({ "key": "stored-more" });
    let sent = admin.upload("/api/entries/analyse", &meta, Some((&photo, &photo)));
    assert_eq!(
        sent.await.ok()["analysis"]["failure"]["code"],
        "daily_limit"
    );
    assert_eq!(photos(), Ok(1));
}

#[tokio::test]
async fn every_failure_is_explained_and_can_be_repeated() {
    let (world, admin) = World::with(|config| {
        config.analysis.as_mut().expect("a key").timeout = Duration::from_millis(400);
    })
    .await;
    admin.eat("failing-01", "polévka").await;
    admin.finished("entries", &json!(1)).await;
    let refused =
        json!({ "title": "x", "items": [], "confidence": "low", "question": null, "label": null });
    for (reply, code) in [
        (Reply::Status(400), "misconfigured"),
        (Reply::Redirect, "misconfigured"),
        (
            Reply::BadRequest("messages.0.content.0.image.source.base64: invalid image"),
            "bad_request",
        ),
        (
            Reply::BadRequest("Your credit balance is too low to access the API."),
            "bad_key",
        ),
        (Reply::BadRequest(OVER_THE_LIMIT), "spending_limit"),
        (
            Reply::BadRequest("This model does not support image input."),
            "misconfigured",
        ),
        (Reply::Status(401), "bad_key"),
        (Reply::Status(402), "bad_key"),
        (Reply::Status(403), "bad_key"),
        (Reply::Status(404), "misconfigured"),
        (Reply::Status(413), "bad_request"),
        (Reply::Status(422), "misconfigured"),
        (Reply::Status(429), "busy"),
        (Reply::Status(500), "unavailable"),
        (Reply::Status(503), "unavailable"),
        (Reply::Status(529), "busy"),
        (Reply::Garbage, "unusable"),
        (Reply::Silence, "timeout"),
        (Reply::Stop("refusal"), "refused"),
        (Reply::Stop("max_tokens"), "too_long"),
        (Reply::Stop("schema_enforcement_failed"), "unusable"),
        (Reply::Stop("tool_use"), "unusable"),
        (Reply::Json(json!({ "title": 1 })), "unusable"),
        (Reply::Json(refused), "no_food"),
    ] {
        world.fake.set(reply);
        let revision = admin.get("/api/entries/1").await.ok()["revision"].clone();
        let sent = world.fake.requests().len();
        let again = json!({ "revision": revision, "precise": false });
        admin.post("/api/entries/1/analyse", again).await.ok();
        let entry = admin.finished("entries", &json!(1)).await;
        let failure = &entry["analysis"]["failure"];
        assert_eq!(failure["code"], code);
        assert!(
            failure["message"]
                .as_str()
                .is_some_and(|text| text.len() > 10)
        );
        // Never repeated without asking, and the old values stay.
        assert_eq!(world.fake.requests().len(), sent + 1, "{code}");
        assert_eq!(entry["title"], "Bramborová polévka");
    }
    world.fake.set(Reply::Json(soup()));
    let revision = admin.get("/api/entries/1").await.ok()["revision"].clone();
    admin
        .post("/api/entries/1/analyse", json!({ "revision": revision }))
        .await
        .ok();
    assert_eq!(
        admin.finished("entries", &json!(1)).await["analysis"]["state"],
        "done"
    );
}

/// The API says it with the status of a wrong request.
const OVER_THE_LIMIT: &str = "You have reached your specified API usage limits. \
     You will regain access on 2026-03-01 at 00:00 UTC.";

#[tokio::test]
async fn a_used_up_spending_limit_is_said_and_costs_nothing() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::BadRequest(OVER_THE_LIMIT));
    let entry = admin.eat("over-the-limit", "polévka").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(
        entry["analysis"]["failure"],
        json!({
            "code": "spending_limit",
            "message": "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. \
                        Co je zapsané, zůstane. Zkus to později, nebo jídlo zapiš ručně."
        })
    );
    // The meal stays written, asked once and never again by itself.
    let query = admin.ask("over-the-limit-too", "menu").await;
    let query = admin.finished("queries", &query["id"]).await;
    assert_eq!(query["analysis"]["failure"]["code"], "spending_limit");
    assert_eq!(world.fake.requests().len(), 2);
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["analyses"]["spent"], 2);
    let week = &admin.get("/api/usage").await.ok()["weeks"][0];
    let numbers = ["requests", "failed", "unusable", "cost", "unpriced"].map(|name| &week[name]);
    assert_eq!(numbers, [2, 2, 0, 0, 0].map(|n| json!(n)).each_ref());

    world.fake.set(Reply::Json(soup()));
    let again = json!({ "revision": entry["revision"] });
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    admin.post(&path, again).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(entry["analysis"]["state"], "done");
}

#[tokio::test]
async fn impossible_answers_do_not_get_in() {
    let (world, admin) = World::new().await;
    let mut negative = soup();
    negative["items"][0]["fat"] = json!(-50);
    let mut heavy = soup();
    heavy["items"][0]["grams"] = json!(1e12);
    for (n, reply) in [negative, heavy].into_iter().enumerate() {
        world.fake.set(Reply::Json(reply));
        let entry = admin.eat(&format!("malicious-{n}"), "polévka").await;
        let entry = admin.finished("entries", &entry["id"]).await;
        assert_eq!(entry["analysis"]["failure"]["code"], "unusable");
        assert_eq!(entry["items"], json!([]));
    }
}

#[tokio::test]
async fn the_rest_of_a_partly_wrong_answer_is_used() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut partly = soup();
    let mut wrong = item("houska", 50.0, 140.0, 1.0);
    wrong["kcal"] = json!(-1);
    partly["items"].as_array_mut().expect("items").push(wrong);
    partly["label"] =
        json!({ "name": "Sýr", "per_100": { "kcal": 9000, "protein": 1, "carbs": 1, "fat": 1 } });
    world.fake.set(Reply::Json(partly));
    admin.eat("partly-001", "polévka").await;
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["analysis"]["state"], "done");
    assert_eq!(entry["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        (&entry["label"], &entry["confidence"], &entry["flags"]),
        (&Value::Null, &json!("low"), &Value::Null)
    );
}

#[tokio::test]
async fn a_paid_answer_waits_for_a_locked_database() {
    let (world, admin) = World::new().await;
    world.fake.close();
    admin.eat("locked-001", "polévka").await;
    world.fake.received(1).await;
    let lock = world.locked();
    world.fake.open();
    // Long enough for at least one attempt, which gives up after a second.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        admin.get("/api/entries/1").await.ok()["analysis"]["state"],
        "running"
    );
    drop(lock);
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["title"], "Bramborová polévka");
    assert_eq!(world.fake.requests().len(), 1, "paid once");
}

#[tokio::test]
async fn a_stop_stores_a_waiting_answer_at_once() {
    let (mut world, admin) = World::new().await;
    world.fake.close();
    admin.eat("stopped-01", "polévka").await;
    world.fake.received(1).await;
    let lock = world.locked();
    world.fake.open();
    // The first attempts fail, and a longer and longer pause follows.
    tokio::time::sleep(Duration::from_millis(3500)).await;
    drop(lock);
    let begun = std::time::Instant::now();
    world.stop().await;
    assert!(begun.elapsed() < Duration::from_millis(500));
    let entry = admin.get("/api/entries/1").await.ok();
    assert_eq!(entry["title"], "Bramborová polévka");
}

#[tokio::test]
async fn an_answer_that_cannot_be_stored_blocks_nobody() {
    let (world, admin) = World::new().await;
    let other = rusqlite::Connection::open(world.database()).expect("the database");
    other
        .execute_batch(
            "CREATE TRIGGER trouble BEFORE UPDATE OF state ON analysis
             WHEN new.state = 'done' AND new.id <= 2
             BEGIN SELECT raise(ABORT, 'trouble'); END",
        )
        .expect("a trigger");
    // As many as there are calls at once.
    admin.eat("trouble-01", "polévka").await;
    admin.eat("trouble-02", "polévka").await;
    world.fake.received(2).await;
    admin.eat("trouble-03", "polévka").await;
    let begun = std::time::Instant::now();
    let third = admin.finished("entries", &json!(3)).await;
    assert!(begun.elapsed() < Duration::from_millis(800), "no pause");
    assert_eq!(third["analysis"]["state"], "done");
    other.execute_batch("DROP TRIGGER trouble").expect("calm");
    for id in [1, 2] {
        let entry = admin.finished("entries", &json!(id)).await;
        assert_eq!(entry["title"], "Bramborová polévka");
    }
    assert_eq!(world.fake.requests().len(), 3, "each paid once");
}

#[tokio::test]
async fn the_queue_is_read_again_after_an_error() {
    let (world, admin) = World::new().await;
    admin.eat("queued-001", "polévka").await;
    let entry = admin.finished("entries", &json!(1)).await;
    // It waits, but the only ring comes while the database is locked.
    let lock = world.locked();
    lock.execute("UPDATE analysis SET state = 'pending'", [])
        .expect("waiting");
    let again = json!({ "revision": entry["revision"] });
    let refused = admin.post("/api/entries/1/analyse", again).await;
    assert_eq!(refused.status, 500);
    tokio::time::sleep(Duration::from_millis(100)).await;
    lock.execute_batch("COMMIT").expect("unlocked");
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["analysis"]["state"], "done");
    assert_eq!(world.fake.requests().len(), 2);
}

#[tokio::test]
async fn a_new_note_replaces_the_old_one() {
    let (world, admin) = World::new().await;
    admin.eat("noted-0001", "něco").await;
    let entry = admin.finished("entries", &json!(1)).await;
    let path = "/api/entries/1/analyse";
    let revision = &entry["revision"];
    for (note, status) in [("a".repeat(501), 422), (" ".to_owned(), 422)] {
        let again = json!({ "revision": revision, "note": note });
        assert_eq!(admin.post(path, again).await.status, status);
    }
    let again = json!({ "revision": revision, "note": " dva  rohlíky " });
    let entry = admin.post(path, again).await.ok();
    assert_eq!(entry["analysis"]["note"], "dva rohlíky");
    let entry = admin.finished("entries", &json!(1)).await;
    // Without a note the last one stays.
    let again = json!({ "revision": entry["revision"] });
    admin.post(path, again).await.ok();
    admin.finished("entries", &json!(1)).await;
    let requests = world.fake.requests();
    assert_eq!(requests.len(), 3);
    for (_, request) in &requests[1..] {
        let sent = &request["messages"][0]["content"][0]["text"];
        assert_eq!(sent, r#"{"note":"dva rohlíky"}"#);
    }

    admin.ask("noted-0002", "menu").await;
    let query = admin.finished("queries", &json!(1)).await;
    let again = json!({ "revision": query["revision"], "note": "jen polévky" });
    let query = admin.post("/api/queries/1/analyse", again).await.ok();
    assert_eq!(query["analysis"]["note"], "jen polévky");
}

#[tokio::test]
async fn an_answer_goes_to_the_model_that_asked() {
    let (world, admin) = World::new().await;
    let mut asking = soup();
    asking["question"] = json!({ "text": "Je v ní smetana?", "options": ["ano", "ne"] });
    world.fake.set(Reply::Json(asking));
    admin.eat("asked-0001", "polévka").await;
    let mut entry = admin.finished("entries", &json!(1)).await;
    for change in [
        json!({ "precise": true }),
        json!({ "answer": "ne" }),
        json!({}),
    ] {
        let mut again = change;
        again["revision"] = entry["revision"].clone();
        admin.post("/api/entries/1/analyse", again).await.ok();
        entry = admin.finished("entries", &json!(1)).await;
    }
    let requests = world.fake.requests();
    let models: Vec<_> = requests
        .iter()
        .map(|(_, request)| (&request["model"], &request["output_config"]["effort"]))
        .collect();
    let usual = (&json!("claude-haiku-5-5"), &json!("medium"));
    let precise = (&json!("claude-sonnet-5-6"), &json!("low"));
    assert_eq!(models, [usual, precise, precise, usual]);
}

#[tokio::test]
async fn a_question_is_asked_once() {
    let (world, admin) = World::new().await;
    let mut asking = soup();
    asking["question"] = json!({ "text": "Je v ní smetana?", "options": ["ano", "ne"] });
    world.fake.set(Reply::Json(asking));
    admin.eat("question-1", "polévka").await;
    let entry = admin.finished("entries", &json!(1)).await;
    // The entry is valid without an answer.
    assert_eq!(entry["totals"]["kcal"], 160.0);
    assert_eq!(
        entry["analysis"]["question"]["options"],
        json!(["ano", "ne"])
    );
    let answer = json!({ "revision": entry["revision"], "answer": "ne" });
    admin.post("/api/entries/1/analyse", answer).await.ok();
    let entry = admin.finished("entries", &json!(1)).await;
    // The model asked again, but the user is not bothered.
    assert_eq!(entry["analysis"]["question"], Value::Null);
    assert_eq!(entry["analysis"]["answer"], "ne");
    let sent = world.fake.requests()[1].1["messages"][0]["content"][0]["text"].clone();
    let sent: Value = serde_json::from_str(sent.as_str().expect("a text")).expect("JSON");
    assert_eq!(
        sent,
        json!({ "note": "polévka", "question": "Je v ní smetana?", "answer": "ne" })
    );
    let answer = json!({ "revision": entry["revision"], "answer": "ano" });
    assert_eq!(
        admin.post("/api/entries/1/analyse", answer).await.status,
        409
    );

    admin.eat("question-2", "polévka").await;
    let entry = admin.finished("entries", &json!(2)).await;
    let skip = json!({ "revision": entry["revision"] });
    let entry = admin.post("/api/entries/2/skip-question", skip).await.ok();
    assert_eq!(entry["analysis"]["question"], Value::Null);
    assert_eq!(world.fake.requests().len(), 3);
}

#[tokio::test]
async fn a_precise_estimate_uses_the_stronger_model() {
    let (world, admin) = World::new().await;
    let profile = json!({ "hand_cm": 18.5, "diet": { "enabled": true } });
    admin
        .put("/api/profile", json!({ "revision": 0, "profile": profile }))
        .await
        .ok();
    admin.eat("precise-01", "polévka").await;
    let entry = admin.finished("entries", &json!(1)).await;
    let mut better = soup();
    better["title"] = json!("Zelňačka");
    better["flags"] = json!(["bloating"]);
    world.fake.set(Reply::Fallback(better));
    let again = json!({ "revision": entry["revision"], "precise": true });
    admin.post("/api/entries/1/analyse", again).await.ok();
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(
        (&entry["title"], &entry["analysis"]["precise"]),
        (&json!("Zelňačka"), &json!(true))
    );
    assert_eq!(entry["verdict"]["level"], "careful");
    let (headers, request) = &world.fake.requests()[1];
    assert_eq!(request["model"], "claude-sonnet-5-6");
    assert_eq!(request["fallbacks"], "default");
    assert_eq!(headers["anthropic-beta"], "server-side-fallback-2026-07-01");
    let text = request["messages"][0]["content"][0]["text"]
        .as_str()
        .expect("a text");
    assert!(text.contains("18.5"), "{text}");
}

#[tokio::test]
async fn a_product_from_its_package_can_be_saved() {
    let (world, admin) = World::new().await;
    let mut reply = soup();
    reply["label"] = json!({
        "name": "Sušenky", "per_100": { "kcal": 480, "protein": 6, "carbs": 65, "fat": 21, "fiber": 3 },
    });
    world.fake.set(Reply::Json(reply));
    admin.eat("label-0001", "balíček").await;
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["label"]["name"], "Sušenky");
    let save = json!({ "revision": entry["revision"], "save": true });
    let saved = admin.post("/api/entries/1/label", save.clone()).await.ok();
    assert_eq!(saved["food"]["per_100"]["fat"], 21.0);
    assert_eq!(saved["entry"]["label"], Value::Null);
    assert_eq!(admin.post("/api/entries/1/label", save).await.status, 409);
    assert_eq!(
        admin.get("/api/foods").await.ok().as_array().map(Vec::len),
        Some(1)
    );
}

#[tokio::test]
async fn without_a_key_the_rest_works() {
    let (_world, admin) = World::with(|config| config.analysis = None).await;
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["analyses"]["available"], false);
    for path in ["/api/entries/analyse", "/api/queries"] {
        let meta = json!({ "key": "no-key-001", "note": "polévka" });
        assert_eq!(admin.upload(path, &meta, None).await.status, 422);
    }
    let entry = json!({ "key": "no-key-002", "items": [item("chléb", 60.0, 150.0, 1.0)] });
    admin.post("/api/entries", entry).await.ok();
}

#[tokio::test]
async fn an_answer_for_another_task_is_refused() {
    let (world, admin) = World::new().await;
    world
        .fake
        .set(Reply::Json(json!({ "dishes": [dish("Kaše", 3.0, &[])] })));
    admin.eat("other-task", "kaše").await;
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["analysis"]["failure"]["code"], "unusable");
}

#[tokio::test]
async fn a_note_in_time_is_a_part_of_the_one_analysis() {
    let (world, admin) = World::new().await;
    world.fake.close();
    // As many as there are calls at once, so the third one waits.
    admin.eat("before-001", "polévka").await;
    admin.eat("before-002", "polévka").await;
    world.fake.received(2).await;
    let photo = jpeg("", 1000);
    let meta = json!({ "key": "photo-0001" });
    let path = "/api/entries/analyse";
    let entry = admin.upload(path, &meta, Some((&photo, &photo))).await.ok();
    assert_eq!(entry["analysis"]["state"], "pending");
    let id = &entry["id"];
    let path = format!("/api/entries/{id}/note");
    let note = |note: &str| json!({ "note": note });
    let too_long = admin.post(&path, note(&"a".repeat(501))).await;
    assert_eq!(too_long.status, 422);
    admin.post(&path, note("celá porce")).await.ok();
    let noted = admin.post(&path, note(" jen  půlka ")).await.ok();
    assert_eq!(noted["analysis"]["note"], "jen půlka");
    assert_eq!(noted["analysis"]["state"], "pending");

    // Too late for one that has started, and not for anybody else.
    let late = admin.post("/api/entries/1/note", note("jen půlka")).await;
    assert_eq!(late.status, 409);
    let running = admin.get("/api/entries/1").await.ok();
    assert_eq!(running["revision"], 1, "nothing changed");
    let eva = world.user(&admin, "eva").await;
    assert_eq!(eva.post(&path, note("moje")).await.status, 404);

    world.fake.open();
    let done = admin.finished("entries", id).await;
    assert_eq!(done["analysis"]["note"], "jen půlka");
    let requests = world.fake.requests();
    assert_eq!(requests.len(), 3, "paid once each");
    let sent = requests[2].1.to_string();
    assert!(
        sent.contains("jen půlka") && !sent.contains("celá"),
        "{sent}"
    );
    assert_eq!(admin.post(&path, note("pozdě")).await.status, 409);
    let by_hand = json!({ "key": "by-hand-01", "items": [item("chléb", 60.0, 150.0, 1.0)] });
    let by_hand = admin.post("/api/entries", by_hand).await.ok();
    let path = format!("/api/entries/{}/note", by_hand["id"]);
    assert_eq!(admin.post(&path, note("na másle")).await.status, 409);
}

#[tokio::test]
async fn an_analysis_taken_back_before_its_turn_is_not_paid_for() {
    let (world, admin) = World::new().await;
    world.fake.close();
    admin.eat("before-001", "polévka").await;
    admin.eat("before-002", "polévka").await;
    world.fake.received(2).await;
    let entry = admin.eat("waiting-01", "chléb").await;
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.delete(&path).await.status, 204);
    world.fake.open();
    for id in [1, 2] {
        admin.finished("entries", &json!(id)).await;
    }
    let last = admin.eat("after-0001", "rohlík").await;
    admin.finished("entries", &last["id"]).await;
    assert_eq!(world.fake.requests().len(), 3);
}
