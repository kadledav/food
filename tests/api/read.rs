//! Keys with which a program reads the diary of its owner, and nothing else.

use axum::body::{Body, Bytes};
use axum::http::{Request, header};
use jiff::Timestamp;
use rusqlite::Connection;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::time::{Duration, sleep, timeout};

use crate::keys::Later;
use crate::quick::addresses;
use crate::second_step::{Log, alone, code_of, turn_on, wrong_code};
use crate::world::{Answer, PASSWORD, Reply, User, World, item, jpeg, soup};

const INVALID: &str = "Klíč už neplatí. V aplikaci v Nastavení vytvoř nový.";
const DAY: i64 = 24 * 3600;
const MARCH: &str = "/api/read/entries?from=2026-03-01&to=2026-03-31";

/// A program with a key and no cookie.
#[derive(Clone)]
pub struct Program {
    visitor: User,
    secret: String,
}

fn wanted(more: Value) -> Value {
    let mut new = json!({ "name": "Program", "proof": { "password": PASSWORD } });
    for (name, value) in more.as_object().expect("an object") {
        new[name] = value.clone();
    }
    new
}

pub async fn program(world: &World, user: &User) -> Program {
    let made = user.post("/api/reading-keys", wanted(json!({}))).await.ok();
    with_key(world, &made)
}

fn with_key(world: &World, made: &Value) -> Program {
    Program {
        visitor: world.visitor(),
        secret: made["secret"].as_str().expect("a secret").to_owned(),
    }
}

impl Program {
    async fn send(&self, method: &str, path: &str) -> Answer {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.secret))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .expect("a request");
        self.visitor.send(request).await
    }

    pub async fn get(&self, path: &str) -> Answer {
        self.send("GET", path).await
    }

    /// Entries of that March.
    async fn march(&self) -> Vec<Value> {
        let page = self.get(MARCH).await.ok();
        page["entries"].as_array().expect("entries").clone()
    }
}

fn assert_ended(answer: &Answer) {
    assert_eq!(
        (answer.status, answer.message().as_str()),
        (401, INVALID),
        "{}",
        answer.text
    );
}

fn database(world: &World) -> Connection {
    Connection::open(world.database()).expect("the database")
}

/// Sends a photo and waits for its estimate.
async fn photographed(user: &User, key: &str, note: &str) -> Value {
    let meta = json!({ "key": key, "note": note, "date": "2026-03-10", "time": "12:00" });
    let (small, large) = (jpeg("", 60), jpeg("", 40_000));
    let photo = Some((small.as_slice(), large.as_slice()));
    let sent = user.upload("/api/entries/analyse", &meta, photo).await.ok();
    user.finished("entries", &sent["id"]).await
}

fn photo_of(entry: &Value, size: &str) -> String {
    let photo = &entry["estimate"]["photos"][0];
    let version = photo["version"].as_str().expect("a version");
    format!("/api/read/photos/{}/{size}/{version}", photo["id"])
}

// ── making a key ───────────────────────────────────────────────────────────

#[tokio::test]
async fn a_key_is_shown_once_has_an_end_and_can_be_deleted() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let new = wanted(json!({ "name": "  Můj  program " }));
    let answer = eva.post("/api/reading-keys", new).await;
    assert_eq!(answer.headers[header::CACHE_CONTROL], "private, no-store");
    let made = answer.ok();
    let secret = made["secret"].as_str().expect("a secret");
    assert_eq!((&made["name"], secret.len()), (&json!("Můj program"), 64));
    let time = |name: &str| made[name].as_i64().expect("a time");
    assert_eq!(time("ends") - time("created"), 30 * DAY);
    assert_eq!(made["used"], Value::Null);
    let list = eva.get("/api/reading-keys").await;
    assert!(!list.text.contains(secret) && !list.text.contains("digest"));
    // Only a digest is stored, in no form the key itself.
    let found = std::process::Command::new("grep")
        .args(["-c", secret])
        .arg(world.database())
        .arg(world.database().with_extension("sqlite-wal"))
        .output()
        .expect("grep");
    assert_eq!(found.status.code(), Some(1), "{found:?}");

    let program = with_key(&world, &made);
    assert_eq!(program.march().await, Vec::<Value>::new());
    let used = eva.get("/api/reading-keys").await.ok()[0]["used"].clone();
    let now = Timestamp::now().as_second();
    assert!((now - 5..=now).contains(&used.as_i64().expect("a time")));

    let path = format!("/api/reading-keys/{}", made["id"]);
    assert_eq!(admin.delete(&path).await.status, 404);
    // Neither is it one of a shortcut.
    let other = format!("/api/shortcut-keys/{}", made["id"]);
    assert_eq!(eva.delete(&other).await.status, 404);
    program.get(MARCH).await.ok();
    assert_eq!(eva.delete(&path).await.status, 204);
    assert_ended(&program.get(MARCH).await);
}

#[tokio::test]
async fn no_key_is_without_an_end_and_none_lasts_longer_than_90_days() {
    let (_world, admin) = World::new().await;
    for days in [json!(0), json!(91), json!(4_000_000_000_u32)] {
        let answer = admin.post("/api/reading-keys", wanted(json!({ "days": days })));
        let answer = answer.await;
        assert_eq!(answer.status, 422);
        assert_eq!(answer.message(), "Klíč může platit 1 až 90 dní.");
    }
    for days in [json!(-1), json!(1.5), json!("30")] {
        let answer = admin.post("/api/reading-keys", wanted(json!({ "days": days })));
        assert_eq!(answer.await.status, 422, "{days}");
    }
    assert_eq!(admin.get("/api/reading-keys").await.ok(), json!([]));
    let made = admin.post("/api/reading-keys", wanted(json!({ "days": 90 })));
    let made = made.await.ok();
    let time = |name: &str| made[name].as_i64().expect("a time");
    assert_eq!(time("ends") - time("created"), 90 * DAY);
}

#[tokio::test]
async fn a_phone_left_open_makes_no_key() {
    let (world, admin) = World::new().await;
    let make = async |proof: Value| {
        let new = json!({ "name": "Program", "proof": proof });
        admin.post("/api/reading-keys", new).await
    };
    let bare = admin.post("/api/reading-keys", json!({ "name": "Program" }));
    assert_eq!(bare.await.json()["code"], "proof_needed");
    assert_eq!(make(json!({})).await.json()["code"], "proof_needed");
    let wrong = make(json!({ "password": "neni to ono" })).await;
    assert_eq!(wrong.message(), "Tvoje heslo nesouhlasí.");

    let (secret, _) = turn_on(&world, &admin).await;
    let half = make(json!({ "password": PASSWORD })).await;
    assert_eq!(half.json()["code"], "code_needed");
    let wrong = make(json!({ "password": PASSWORD, "code": wrong_code(&secret) })).await;
    assert_eq!(wrong.json()["code"], "wrong_code");
    assert_eq!(admin.get("/api/reading-keys").await.ok(), json!([]));
    let both = json!({ "password": PASSWORD, "code": code_of(&secret, 0) });
    let program = with_key(&world, &make(both).await.ok());
    program.get(MARCH).await.ok();
}

/// So that a page finds what its own request has made when the answer got lost.
#[tokio::test]
async fn a_key_says_by_which_attempt_it_was_made() {
    let (_world, admin) = World::new().await;
    let attempt = "0b0e8c0e-1111-4222-8333-444455556666";
    for path in ["/api/reading-keys", "/api/shortcut-keys"] {
        let made = admin.post(path, wanted(json!({ "attempt": attempt })));
        assert_eq!(made.await.ok()["attempt"], attempt);
        admin.post(path, wanted(json!({}))).await.ok();
        let list = admin.get(path).await.ok();
        assert_eq!(list[0]["attempt"], attempt);
        assert_eq!(list[1]["attempt"], Value::Null);
        for wrong in ["", "short", "with a space", &"a".repeat(65)] {
            let answer = admin.post(path, wanted(json!({ "attempt": wrong }))).await;
            assert_eq!(answer.status, 422, "{wrong}");
        }
    }
}

#[tokio::test]
async fn three_keys_are_the_most_and_an_ended_one_makes_room() {
    let (world, admin) = World::new().await;
    let make = || async { admin.post("/api/reading-keys", wanted(json!({}))).await };
    let (a, b, c, d, e) = tokio::join!(make(), make(), make(), make(), make());
    let mut all = [a.status, b.status, c.status, d.status, e.status];
    all.sort_unstable();
    assert_eq!(all, [200, 200, 200, 422, 422]);
    let full = "Klíčů může být nejvýš 3. Nejdřív nějaký zruš.";
    assert_eq!(make().await.message(), full);
    // The other kind has its own places.
    let shortcut = admin.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    shortcut.await.ok();

    let end = "UPDATE reading_key SET ends = unixepoch() WHERE id = 2";
    database(&world).execute(end, []).expect("an end");
    // Its owner sees why it does not work, until there is another one.
    let ids = async || {
        let keys = admin.get("/api/reading-keys").await.ok();
        let keys = keys.as_array().expect("keys").iter();
        keys.map(|key| key["id"].as_i64()).collect::<Vec<_>>()
    };
    assert_eq!(ids().await, [Some(1), Some(2), Some(3)]);
    make().await.ok();
    assert_eq!(ids().await, [Some(1), Some(3), Some(4)]);
}

#[tokio::test]
async fn a_key_asked_for_before_a_new_password_is_not_made_after_it() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let (send, body) = oneshot::channel();
    let mut request = eva.bare("POST", "/api/reading-keys");
    let json = "application/json".parse().expect("a type");
    request.headers_mut().insert(header::CONTENT_TYPE, json);
    *request.body_mut() = Body::new(Later::new(body));
    let thief = eva.clone();
    let late = tokio::spawn(async move { thief.send(request).await.status });
    sleep(Duration::from_millis(50)).await;
    let reset = json!({ "password": "modra lampa 1", "proof": { "password": PASSWORD } });
    assert_eq!(admin.put("/api/users/2/password", reset).await.status, 204);
    let new = wanted(json!({ "proof": { "password": "modra lampa 1" } }));
    send.send(Bytes::from(new.to_string())).expect("waiting");
    assert_eq!(late.await.expect("an answer"), 401);
}

// ── its end ────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_key_ends_by_itself() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let ends_in = |seconds: i64| {
        let end = "UPDATE reading_key SET ends = unixepoch() + ?1";
        database(&world).execute(end, [seconds]).expect("an end");
    };
    ends_in(60);
    program.get(MARCH).await.ok();
    ends_in(0);
    assert_ended(&program.get(MARCH).await);
}

#[tokio::test]
async fn a_new_password_a_blocked_and_a_deleted_account_end_the_keys() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let others = program(&world, &admin).await;

    let first = program(&world, &eva).await;
    let change = json!({ "old": PASSWORD, "new": "modra lampa 1" });
    assert_eq!(eva.put("/api/password", change).await.status, 204);
    assert_ended(&first.get(MARCH).await);
    assert_eq!(eva.get("/api/reading-keys").await.ok(), json!([]));

    let back = json!({ "old": "modra lampa 1", "new": PASSWORD });
    assert_eq!(eva.put("/api/password", back).await.status, 204);
    let second = program(&world, &eva).await;
    let reset = json!({ "password": PASSWORD, "proof": { "password": PASSWORD } });
    assert_eq!(admin.put("/api/users/2/password", reset).await.status, 204);
    assert_ended(&second.get(MARCH).await);

    let answer = world.log_in("eva", PASSWORD).await;
    let eva = world.visitor().logged_in(&answer);
    let third = program(&world, &eva).await;
    let mut account = admin.get("/api/users").await.ok()[0].clone();
    for blocked in [true, false] {
        account["blocked"] = json!(blocked);
        account = admin.put("/api/users/2", account.clone()).await.ok();
        // Neither does it come back with the account.
        assert_ended(&third.get(MARCH).await);
    }

    let answer = world.log_in("eva", PASSWORD).await;
    let eva = world.visitor().logged_in(&answer);
    let fourth = program(&world, &eva).await;
    fourth.get(MARCH).await.ok();
    let gone = "PRAGMA foreign_keys = ON; DELETE FROM user WHERE id = 2";
    database(&world).execute_batch(gone).expect("deleted");
    assert_ended(&fourth.get(MARCH).await);
    others.get(MARCH).await.ok();
}

#[tokio::test]
async fn logging_out_elsewhere_ends_the_keys_when_that_is_wanted() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    admin
        .post("/api/logout/others", json!({ "keys": false }))
        .await;
    program.get(MARCH).await.ok();
    admin
        .post("/api/logout/others", json!({ "keys": true }))
        .await;
    assert_ended(&program.get(MARCH).await);
}

// ── what it opens ──────────────────────────────────────────────────────────

/// Also the key of an administrator.
#[tokio::test]
async fn the_key_opens_nothing_else_and_no_other_way_leads_here() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let methods = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"];
    let public = [
        "/session",
        "/setup",
        "/login",
        "/login/google",
        "/login/google/finish",
        "/setup/google",
    ];
    let before = admin.get("/api/users").await.text;
    let addresses = addresses();
    assert!(addresses.contains("/reading-keys") && addresses.contains("/activity"));
    for path in addresses.iter().filter(|path| !public.contains(&&***path)) {
        let mut statuses = Vec::new();
        for method in methods {
            let answer = program.send(method, &format!("/api{path}")).await;
            assert!([401, 405].contains(&answer.status), "{method} {path}");
            statuses.push(answer.status);
        }
        assert!(statuses.contains(&401), "{path}");
    }
    let session = program.get("/api/session").await.ok();
    assert_eq!(session, json!({ "state": "login" }));

    // The other kind of key, which writes.
    for (method, path) in [
        ("POST", "meal"),
        ("POST", "question"),
        ("PUT", "weight"),
        ("GET", "today"),
    ] {
        let answer = program.send(method, &format!("/api/quick/{path}")).await;
        assert_eq!(answer.ok()["code"], "wrong_key", "{path}");
    }
    let shortcut = admin.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    let shortcut = with_key(&world, &shortcut.await.ok());
    for path in [MARCH, "/api/read/photos/1/small/aa", "/api/read/jinam"] {
        assert_ended(&shortcut.get(path).await);
        // The login cookie is no key.
        assert_ended(&admin.get(path).await);
        assert_ended(&world.visitor().get(path).await);
    }
    assert_eq!(admin.get("/api/users").await.text, before);
}

#[tokio::test]
async fn the_key_only_gets() {
    let (world, admin) = World::new().await;
    let entry = photographed(&admin, "photo-0001", "polévka").await;
    let program = program(&world, &admin).await;
    let photo = photo_of(&program.march().await[0], "large");
    for path in [MARCH, &photo, "/api/read/jinam"] {
        for method in ["HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            let answer = program.send(method, path).await;
            assert_eq!(answer.status, 405, "{method} {path}");
            assert_eq!(answer.headers[header::ALLOW], "GET");
            assert!(answer.bytes.is_empty());
        }
    }
    assert_eq!(program.get("/api/read/jinam").await.status, 404);
    assert_eq!(program.get("/api/read").await.status, 404);
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(admin.get(&path).await.ok()["revision"], entry["revision"]);
}

#[tokio::test]
async fn what_belongs_to_others_is_not_there_for_an_administrator_either() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    photographed(&eva, "photo-eva1", "polévka").await;
    photographed(&admin, "photo-own1", "polévka").await;
    let own = program(&world, &admin).await;
    let hers = program(&world, &eva).await;
    let (one, other) = (own.march().await, hers.march().await);
    assert_eq!((one.len(), other.len()), (1, 1));
    assert_ne!(one[0]["id"], other[0]["id"]);
    for size in ["small", "large"] {
        let foreign = photo_of(&other[0], size);
        assert_eq!(hers.get(&foreign).await.status, 200);
        assert_eq!(own.get(&foreign).await.status, 404);
    }
    // A place among the entries of somebody else is only a time and a number.
    let after = format!("{MARCH}&after=2026-03-10,11:59,{}", other[0]["id"]);
    let page = own.get(&after).await.ok();
    assert_eq!(page["entries"], json!(one));
}

// ── what it reads ──────────────────────────────────────────────────────────

#[tokio::test]
async fn an_entry_has_what_is_needed_to_judge_the_estimate() {
    let (world, admin) = World::new().await;
    let mut meal = soup();
    meal["question"] = json!({ "text": "Je v ní smetana?", "options": ["ano", "ne"] });
    world.fake.set(Reply::Json(meal));
    let first = photographed(&admin, "photo-0001", "polévka od babičky").await;
    let program = program(&world, &admin).await;
    let read = program.march().await.remove(0);
    assert_eq!(
        (&read["id"], &read["revision"], &read["date"], &read["time"]),
        (
            &first["id"],
            &first["revision"],
            &json!("2026-03-10"),
            &json!("12:00")
        )
    );
    for name in ["title", "items", "totals", "flags", "portion", "unknown"] {
        assert_eq!(read[name], first[name], "{name}");
    }
    assert!(
        read["items"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );
    let estimate = &read["estimate"];
    assert_eq!(estimate["state"], "done");
    assert_eq!(estimate["precise"], false);
    assert_eq!(estimate["note"], "polévka od babičky");
    assert_eq!(estimate["confidence"], first["confidence"]);
    assert_eq!(estimate["question"]["text"], "Je v ní smetana?");
    assert_eq!(estimate["failure"], Value::Null);
    assert_eq!(read["changed_by_hand"], false);
    assert_eq!(read["before_correction"], Value::Null);

    // An answer to the question, by the stronger model.
    let path = format!("/api/entries/{}/analyse", first["id"]);
    let again = json!({ "revision": first["revision"], "answer": "ano", "precise": true });
    admin.post(&path, again).await.ok();
    let second = admin.finished("entries", &first["id"]).await;
    let read = program.march().await.remove(0);
    assert_eq!(read["estimate"]["precise"], true);
    let answered = json!({ "question": "Je v ní smetana?", "answer": "ano" });
    assert_eq!(read["estimate"]["answered"], answered);
    assert_eq!(read["estimate"]["question"], Value::Null);

    // A sentence that corrects it.
    let mut meal = soup();
    meal["title"] = json!("Vývar");
    world.fake.set(Reply::Json(meal));
    let sentence = json!({ "revision": second["revision"], "correction": "byl to vývar" });
    admin.post(&path, sentence).await.ok();
    admin.finished("entries", &first["id"]).await;
    let read = program.march().await.remove(0);
    assert_eq!(read["title"], "Vývar");
    assert_eq!(read["estimate"]["correction"], "byl to vývar");
    let before = &read["before_correction"];
    assert_eq!(
        (&before["title"], &before["items"], &before["totals"]),
        (&second["title"], &second["items"], &second["totals"])
    );
}

/// The title that the model gives next, and which model it is.
fn next_answer(world: &World, model: &'static str, title: &str) {
    let mut meal = soup();
    meal["title"] = json!(title);
    world.fake.set(Reply::Json(meal));
    world.fake.work(model, 1000, 100);
}

#[tokio::test]
async fn the_first_and_the_last_answer_stay_as_the_model_gave_them() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let estimate = async || program.march().await.remove(0)["estimate"].clone();
    next_answer(&world, "claude-haiku-5-5", "Polévka");
    let entry = photographed(&admin, "photo-0001", "polévka").await;
    let path = format!("/api/entries/{}", entry["id"]);
    let first = json!({
        "model": "claude-haiku-5-5", "correction": false, "title": "Polévka",
        "note": "polévka", "confidence": "medium", "items": entry["items"],
    });
    let read = estimate().await;
    assert_eq!(read["first_answer"], first);
    assert_eq!(read["last_answer"], Value::Null, "there was only one");
    assert_eq!(first["items"][0]["fat_high"], 11.0);

    // By hand, and with fat that the user added.
    let mut changed = entry.clone();
    changed["title"] = json!("Guláš");
    changed["items"] = json!([item("guláš", 300.0, 500.0, 30.0)]);
    let entry = admin.put(&path, changed).await.ok();
    let fat = json!({ "revision": entry["revision"], "grams": 10.0 });
    let entry = admin.post(&format!("{path}/added-fat"), fat).await.ok();
    let read = estimate().await;
    assert_eq!(read["first_answer"], first);
    assert_eq!(read["last_answer"], Value::Null);

    // By a sentence.
    next_answer(&world, "claude-sonnet-5-6", "Vývar");
    let sentence = json!({ "revision": entry["revision"], "correction": "byl to vývar" });
    admin.post(&format!("{path}/analyse"), sentence).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    let corrected = estimate().await;
    assert_eq!(corrected["first_answer"], first);
    let last = &corrected["last_answer"];
    assert_eq!(
        (&last["model"], &last["correction"], &last["title"]),
        (&json!("claude-sonnet-5-6"), &json!(true), &json!("Vývar"))
    );
    assert_eq!(last["note"], "byl to vývar", "what it was asked with");
    // The way back changes the entry and not what the model said.
    let undo = json!({ "revision": entry["revision"] });
    let undone = admin.post(&format!("{path}/undo-correction"), undo).await;
    let entry = undone.ok();
    assert_eq!(entry["title"], "Guláš");
    assert_eq!(estimate().await["last_answer"], *last);

    // Anew: only the last one is another, and a failure says nothing.
    next_answer(&world, "claude-haiku-5-5", "Boršč");
    let again = json!({ "revision": entry["revision"] });
    admin.post(&format!("{path}/analyse"), again).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    world.fake.set(Reply::Stop("refusal"));
    let again = json!({ "revision": entry["revision"] });
    admin.post(&format!("{path}/analyse"), again).await.ok();
    admin.finished("entries", &entry["id"]).await;
    let read = estimate().await;
    assert_eq!(read["state"], "failed");
    assert_eq!(read["first_answer"], first);
    assert_eq!(
        (
            &read["last_answer"]["title"],
            &read["last_answer"]["correction"]
        ),
        (&json!("Boršč"), &json!(false))
    );

    // Only a program gets it, and it goes with the entry.
    for other in [
        path.as_str(),
        "/api/days/2026-03-10",
        "/api/export/json?from=2026-03-01&to=2026-03-31",
        "/api/export/csv?from=2026-03-01&to=2026-03-31",
    ] {
        let answer = admin.get(other).await;
        assert_eq!(answer.status, 200, "{other}");
        for kept in ["_answer", "claude-", "Boršč\",\"confidence"] {
            assert!(!answer.text.contains(kept), "{kept} in {other}");
        }
    }
    let kept = || -> i64 {
        let count = "SELECT count(*) FROM model_answer";
        let database = database(&world);
        database
            .query_row(count, [], |row| row.get(0))
            .expect("a count")
    };
    assert_eq!(kept(), 2);
    assert_eq!(admin.delete(&path).await.status, 204);
    assert_eq!(kept(), 0);
}

/// What each answer was made from stays with it, whatever the note is now.
#[tokio::test]
async fn an_answer_has_the_note_that_it_was_made_from() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let notes = async || {
        let estimate = program.march().await.remove(0)["estimate"].clone();
        let answers = ["first_answer", "last_answer"].map(|name| estimate[name]["note"].clone());
        (estimate["note"].clone(), answers)
    };
    let entry = photographed(&admin, "photo-0001", "dva rohlíky").await;
    let path = format!("/api/entries/{}", entry["id"]);
    let note = json!({ "key": "note-00001", "mode": "estimate", "note": "kuře" });
    admin.post(&format!("{path}/note"), note).await.ok();
    let new = admin.finished("entries", &entry["id"]).await;
    let made_from = [json!("dva rohlíky"), json!("kuře")];
    assert_eq!(notes().await, (json!("kuře"), made_from.clone()));
    let shown = json!({ "revision": new["revision"] });
    let undone = admin.post(&format!("{path}/undo-correction"), shown).await;
    undone.ok();
    assert_eq!(notes().await, (json!("dva rohlíky"), made_from));
}

#[tokio::test]
async fn an_answer_that_comes_too_late_has_its_own_note() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    world.fake.close();
    let photo = jpeg("", 1000);
    let meta = json!({ "key": "photo-0001", "note": "rohlíky", "date": "2026-03-10",
                       "time": "12:00" });
    let photo = Some((photo.as_slice(), photo.as_slice()));
    let sent = admin.upload("/api/entries/analyse", &meta, photo).await;
    let mut entry = sent.ok();
    world.fake.received(1).await;
    let path = format!("/api/entries/{}", entry["id"]);
    entry["items"] = json!([item("guláš", 300.0, 500.0, 30.0)]);
    admin.put(&path, entry.clone()).await.ok();
    let note = json!({ "key": "note-00001", "mode": "anew", "note": "kuře" });
    admin.post(&format!("{path}/note"), note).await.ok();
    world.fake.open();
    admin.finished("entries", &entry["id"]).await;
    let kept = async {
        loop {
            let estimate = program.march().await.remove(0)["estimate"].clone();
            if !estimate["last_answer"].is_null() {
                break estimate;
            }
            sleep(Duration::from_millis(100)).await;
        }
    };
    let kept = timeout(Duration::from_secs(5), kept).await.expect("kept");
    assert_eq!(kept["first_answer"]["note"], "rohlíky");
    assert_eq!(kept["last_answer"]["note"], "kuře");
}

#[tokio::test]
async fn an_answer_that_comes_too_late_for_the_entry_is_kept() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let titles = async || {
        let estimate = program.march().await.remove(0)["estimate"].clone();
        ["first_answer", "last_answer"].map(|name| estimate[name]["title"].clone())
    };
    next_answer(&world, "claude-haiku-5-5", "Polévka");
    world.fake.close();
    let meta = json!({ "key": "photo-0001", "note": "polévka", "date": "2026-03-10",
                       "time": "12:00" });
    let photo = jpeg("", 1000);
    let photo = Some((photo.as_slice(), photo.as_slice()));
    let sent = admin
        .upload("/api/entries/analyse", &meta, photo)
        .await
        .ok();
    world.fake.received(1).await;
    // The person does not wait for it.
    let path = format!("/api/entries/{}", sent["id"]);
    let mut entry = admin.get(&path).await.ok();
    entry["title"] = json!("Guláš");
    entry["items"] = json!([item("guláš", 300.0, 500.0, 30.0)]);
    let by_hand = admin.put(&path, entry).await.ok();
    assert_eq!(titles().await, [Value::Null, Value::Null]);
    world.fake.open();
    let kept = async {
        while titles().await[0].is_null() {
            sleep(Duration::from_millis(100)).await;
        }
    };
    timeout(Duration::from_secs(5), kept).await.expect("kept");
    assert_eq!(titles().await, [json!("Polévka"), Value::Null]);
    assert_eq!(
        admin.get(&path).await.ok(),
        by_hand,
        "as the person left it"
    );

    // So a later one is not the first.
    next_answer(&world, "claude-haiku-5-5", "Boršč");
    let again = json!({ "revision": by_hand["revision"] });
    admin.post(&format!("{path}/analyse"), again).await.ok();
    admin.finished("entries", &by_hand["id"]).await;
    assert_eq!(titles().await, [json!("Polévka"), json!("Boršč")]);
}

#[tokio::test]
async fn a_proposal_changes_the_entry_and_not_the_answer() {
    let (world, admin) = World::new().await;
    let per_100 = json!({ "kcal": 90, "protein": 2, "carbs": 6, "fat": 9, "fiber": 1 });
    let food = json!({ "name": "Polévka", "per_100": per_100, "flags": [] });
    admin.post("/api/foods", food).await.ok();
    let entry = photographed(&admin, "photo-0001", "polévka").await;
    let program = program(&world, &admin).await;
    let path = format!("/api/entries/{}/proposal", entry["id"]);
    let accepted = json!({ "revision": entry["revision"], "position": 0, "apply": true });
    let changed = admin.post(&path, accepted).await.ok();
    assert_eq!(changed["items"][0]["fat"], 27.0);
    let read = program.march().await.remove(0);
    assert_eq!(read["items"], changed["items"]);
    assert_eq!(read["changed_by_hand"], true);
    assert_eq!(read["estimate"]["first_answer"]["items"], entry["items"]);
    assert_eq!(read["estimate"]["last_answer"], Value::Null);
}

#[tokio::test]
async fn the_first_answer_may_come_late() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    world.fake.set(Reply::Stop("refusal"));
    let failed = photographed(&admin, "photo-0001", "polévka").await;
    let by_hand = json!({ "key": "by-hand-01", "date": "2026-03-11", "time": "08:00",
                          "items": [item("rýže", 100.0, 130.0, 0.3)] });
    let by_hand = admin.post("/api/entries", by_hand).await.ok();
    let estimate = program.march().await.remove(0)["estimate"].clone();
    assert_eq!(estimate["first_answer"], Value::Null);
    assert_eq!(estimate["last_answer"], Value::Null);

    next_answer(&world, "claude-haiku-5-5", "Polévka");
    let again = json!({ "revision": failed["revision"] });
    let sentence = json!({ "revision": by_hand["revision"], "correction": "bylo jí víc" });
    for (entry, body) in [(failed, again), (by_hand, sentence)] {
        let path = format!("/api/entries/{}/analyse", entry["id"]);
        admin.post(&path, body).await.ok();
        admin.finished("entries", &entry["id"]).await;
    }
    // One of an entry that was written by hand is already a correction.
    for (read, correction) in program.march().await.iter().zip([false, true]) {
        let estimate = &read["estimate"];
        assert_eq!(estimate["first_answer"]["title"], "Polévka");
        assert_eq!(estimate["first_answer"]["correction"], correction);
        assert_eq!(estimate["last_answer"], Value::Null);
    }
}

#[tokio::test]
async fn changes_by_hand_are_told_only_when_they_are_certain() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let changed = async || program.march().await.remove(0)["changed_by_hand"].clone();
    let entry = photographed(&admin, "photo-0001", "polévka").await;
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(changed().await, false);

    // The only correction is one by a sentence.
    let sentence = json!({ "revision": entry["revision"], "correction": "byla větší" });
    admin.post(&format!("{path}/analyse"), sentence).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(changed().await, false);
    // Another time of the day is no other value.
    let mut moved = entry.clone();
    moved["time"] = json!("13:00");
    let mut entry = admin.put(&path, moved).await.ok();
    assert_eq!(changed().await, false);
    // What is written over a correction.
    entry["items"][0]["name"] = json!("jiná polévka");
    let entry = admin.put(&path, entry).await.ok();
    assert_eq!(changed().await, true);

    // A new estimate and fat that the user added to it.
    let again = json!({ "revision": entry["revision"] });
    admin.post(&format!("{path}/analyse"), again).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(changed().await, false);
    let fat = json!({ "revision": entry["revision"], "grams": 10.0 });
    let entry = admin.post(&format!("{path}/added-fat"), fat).await.ok();
    assert_eq!(changed().await, true);
    let none = json!({ "revision": entry["revision"], "grams": null });
    admin.post(&format!("{path}/added-fat"), none).await.ok();
    assert_eq!(changed().await, false);
}

/// Each change by hand is told, also after a sentence about it, and a sentence
/// alone is none.
#[tokio::test]
async fn every_change_by_hand_is_told() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let changed = async || program.march().await.remove(0)["changed_by_hand"].clone();
    let corrected = async |entry: &Value, sentence: &str| {
        let path = format!("/api/entries/{}/analyse", entry["id"]);
        let sentence = json!({ "revision": entry["revision"], "correction": sentence });
        admin.post(&path, sentence).await.ok();
        admin.finished("entries", &entry["id"]).await
    };
    let undone = async |entry: &Value| {
        let path = format!("/api/entries/{}/undo-correction", entry["id"]);
        let shown = json!({ "revision": entry["revision"] });
        admin.post(&path, shown).await.ok()
    };
    let title: fn(&mut Value) = |entry| entry["title"] = json!("Moje polévka");
    let grams: fn(&mut Value) = |entry| entry["items"][0]["grams"] = json!(123.0);
    let flags: fn(&mut Value) = |entry| entry["flags"] = json!(["fried"]);
    for (n, change) in [title, grams, flags].into_iter().enumerate() {
        let entry = photographed(&admin, &format!("photo-000{n}"), "polévka").await;
        let path = format!("/api/entries/{}", entry["id"]);
        // Two sentences, and only the last one is taken back.
        let entry = corrected(&entry, "byla větší").await;
        let entry = corrected(&entry, "a s chlebem").await;
        assert_eq!(changed().await, false, "{n}");
        let mut entry = undone(&entry).await;
        assert_eq!(changed().await, false, "{n}");
        change(&mut entry);
        let entry = admin.put(&path, entry).await.ok();
        assert_eq!(changed().await, true, "{n}");
        let entry = corrected(&entry, "bez chleba").await;
        assert_eq!(changed().await, true, "{n}: what was changed is in it");
        undone(&entry).await;
        assert_eq!(changed().await, true, "{n}");
        assert_eq!(admin.delete(&path).await.status, 204);
    }
}

#[tokio::test]
async fn a_failure_and_an_entry_without_a_model_are_told() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Stop("refusal"));
    let failed = photographed(&admin, "photo-0001", "polévka").await;
    let by_hand = json!({ "key": "by-hand-01", "date": "2026-03-11", "time": "08:00",
                          "items": [item("rýže", 100.0, 130.0, 0.3)] });
    admin.post("/api/entries", by_hand).await.ok();
    let program = program(&world, &admin).await;
    let read = program.march().await;
    let failure = &read[0]["estimate"]["failure"];
    assert_eq!(*failure, failed["analysis"]["failure"]);
    assert!(failure["code"].is_string() && failure["message"].is_string());
    assert_eq!(read[0]["items"], json!([]));
    assert_eq!(read[1]["title"], "rýže");
    assert_eq!(read[1]["estimate"], Value::Null);
    assert_eq!(read[1]["changed_by_hand"], Value::Null);
    // The values for a failed estimate are written by hand.
    let mut entry = failed;
    entry["title"] = json!("polévka");
    entry["items"] = json!([item("polévka", 300.0, 150.0, 5.0)]);
    let path = format!("/api/entries/{}", entry["id"]);
    admin.put(&path, entry).await.ok();
    assert_eq!(program.march().await[0]["changed_by_hand"], true);
}

#[tokio::test]
async fn nothing_about_health_is_read() {
    let (world, admin) = World::new().await;
    let entry = photographed(&admin, "photo-0001", "polévka").await;
    let kg = json!({ "kg": 81.75 });
    assert!(admin.put("/api/weights/2026-03-10", kg).await.status < 300);
    let cm = json!({ "cm": 93.25 });
    assert!(admin.put("/api/waists/2026-03-10", cm).await.status < 300);
    let trouble = json!({ "revision": entry["revision"], "strength": 3, "hours": 2,
                          "note": "tlak pod zebry" });
    let path = format!("/api/entries/{}/trouble", entry["id"]);
    assert!(admin.post(&path, trouble).await.status < 300);
    let program = program(&world, &admin).await;
    let text = program.get(MARCH).await.text;
    assert!(text.contains("polévka"));
    for hidden in [
        "81.75", "93.25", "zebry", "trouble", "weight", "waist", "profile", "sprava", "verdict",
    ] {
        assert!(!text.contains(hidden), "{hidden} in {text}");
    }
}

#[tokio::test]
async fn photos_are_large_until_only_small_ones_are_left() {
    let (world, admin) = World::new().await;
    photographed(&admin, "photo-0001", "polévka").await;
    let program = program(&world, &admin).await;
    let read = program.march().await.remove(0);
    assert_eq!(read["estimate"]["photos"][0]["large"], true);
    for size in ["small", "large"] {
        let path = photo_of(&read, size);
        let photo = program.get(&path).await;
        let shown = admin.get(&path.replace("/read/", "/")).await;
        assert_eq!(photo.status, 200);
        assert!(shown.status == 200 && photo.bytes == shown.bytes);
        assert_eq!(photo.headers[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(photo.headers[header::CACHE_CONTROL], "private, no-store");
    }
    let old = "UPDATE photo SET large = NULL";
    database(&world).execute(old, []).expect("an old photo");
    let read = program.march().await.remove(0);
    assert_eq!(read["estimate"]["photos"][0]["large"], false);
    let large = program.get(&photo_of(&read, "large")).await;
    assert_eq!(large.status, 404);
    let small = program.get(&photo_of(&read, "small")).await;
    assert_eq!(small.status, 200);
    let odd = photo_of(&read, "small").replace("/small/", "/huge/");
    assert_eq!(program.get(&odd).await.status, 404);
}

/// So many entries at different and at the same times.
fn fill(world: &World, count: usize) {
    let many = format!(
        "WITH RECURSIVE n (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM n WHERE n < {count})
         INSERT INTO entry (user_id, date, time, meal, title, flags)
         SELECT 1, date('2026-03-01', (n / 30) || ' days'), printf('%02d:00', n / 7 % 24),
            'lunch', 'Jídlo ' || n, '[]' FROM n"
    );
    database(world).execute_batch(&many).expect("entries");
}

#[tokio::test]
async fn pages_have_every_entry_once() {
    let (world, admin) = World::new().await;
    fill(&world, 101);
    let program = program(&world, &admin).await;
    let (mut ids, mut path, mut pages) = (Vec::new(), MARCH.to_owned(), 0);
    loop {
        let answer = program.get(&path).await;
        assert_eq!(answer.headers[header::CACHE_CONTROL], "private, no-store");
        let page = answer.ok();
        let entries = page["entries"].as_array().expect("entries");
        assert!(entries.len() <= 20);
        ids.extend(entries.iter().filter_map(|entry| entry["id"].as_i64()));
        pages += 1;
        // A deleted entry does not lose the place.
        if pages == 2 {
            let last = ids.last().expect("an entry");
            admin.delete(&format!("/api/entries/{last}")).await;
        }
        let Some(next) = page["next"].as_str() else {
            break;
        };
        path = format!("{MARCH}&after={next}");
    }
    assert_eq!((ids.len(), pages), (101, 6));
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 101);
    for wrong in [
        "from=2026-03-01&to=2027-03-02",
        "from=2026-03-02&to=2026-03-01",
        "from=2026-03-01&to=2026-03-02&after=neco",
        "from=2026-03-01",
    ] {
        let answer = program.get(&format!("/api/read/entries?{wrong}")).await;
        assert!([400, 422].contains(&answer.status), "{wrong}");
    }
}

// ── limits ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn wrong_keys_are_slowed_down_and_the_owner_is_not() {
    let (world, admin) = World::new().await;
    let program = program(&world, &admin).await;
    let shortcut = admin.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    let shortcut = with_key(&world, &shortcut.await.ok());
    for n in 0..60 {
        let stranger = Program {
            visitor: world.visitor(),
            secret: format!("{n:064x}"),
        };
        let answer = stranger.get(MARCH).await;
        if n < 5 {
            assert_ended(&answer);
        } else {
            assert_eq!(answer.status, 429, "{n}");
            assert!(answer.message().starts_with("Příliš mnoho pokusů."));
        }
    }
    program.get(MARCH).await.ok();
    // Nor do they stop those of shortcuts or the attempts to log in.
    assert_eq!(shortcut.get("/api/quick/today").await.ok()["ok"], true);
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);
}

#[tokio::test]
async fn a_program_may_ask_only_so_often() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let (first, second) = (program(&world, &admin).await, program(&world, &admin).await);
    let others = program(&world, &eva).await;
    let day = "/api/read/entries?from=2026-03-01&to=2026-03-01";
    // A minute may begin meanwhile, but not two of them.
    let mut refused = None;
    for n in 0..700 {
        let program = if n % 2 == 0 { &first } else { &second };
        let answer = program.get(day).await;
        if answer.status == 429 {
            refused = Some((n, answer.message()));
            break;
        }
        assert_eq!(answer.status, 200);
    }
    let (count, message) = refused.expect("a limit");
    assert!((300..=600).contains(&count), "{count}");
    assert!(message.starts_with("Příliš mnoho pokusů."));
    others.get(day).await.ok();
    admin.get("/api/days/2026-03-01").await.ok();
}

#[tokio::test]
async fn large_pages_that_nobody_reads_take_one_place() {
    let (world, admin) = World::new().await;
    fill(&world, 20);
    let long = "UPDATE entry SET title = printf('%.500000c', 'x')";
    database(&world).execute(long, []).expect("long titles");
    let program = program(&world, &admin).await;
    let limits = food::server::Limits {
        stall: Duration::from_millis(300),
        ..food::server::Limits::default()
    };
    let address = world.listen(limits).await;
    let ask = async || {
        let mut stream = TcpStream::connect(address).await.expect("connected");
        let head = format!(
            "GET {MARCH} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\
             Authorization: Bearer {}\r\n\r\n",
            program.secret
        );
        stream.write_all(head.as_bytes()).await.expect("asked");
        stream
    };
    let mut unread = ask().await;
    let mut first = [0; 1];
    unread.read_exact(&mut first).await.expect("an answer");
    let mut second = ask().await;
    // It waits until the one that nobody reads is given up.
    let soon = timeout(Duration::from_millis(100), second.read_exact(&mut first));
    assert!(soon.await.is_err());
    let mut whole = Vec::new();
    let read = timeout(Duration::from_secs(20), second.read_to_end(&mut whole));
    read.await.expect("in time").expect("an answer");
    assert!(whole.len() > 20 * 500_000);
}

/// It waits for the place of an answer that nobody reads, and meanwhile the key
/// is deleted or the account blocked.
#[tokio::test]
async fn a_key_that_ends_while_its_request_waits_gets_nothing() {
    for is_blocked in [false, true] {
        let (world, admin) = World::new().await;
        let eva = world.user(&admin, "eva").await;
        fill(&world, 20);
        let long = "UPDATE entry SET user_id = 2, title = printf('%.500000c', 'x')";
        database(&world).execute(long, []).expect("long titles");
        let program = program(&world, &eva).await;
        let limits = food::server::Limits {
            stall: Duration::from_millis(500),
            ..food::server::Limits::default()
        };
        let address = world.listen(limits).await;
        let ask = async || {
            let mut stream = TcpStream::connect(address).await.expect("connected");
            let head = format!(
                "GET {MARCH} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\
                 Authorization: Bearer {}\r\n\r\n",
                program.secret
            );
            stream.write_all(head.as_bytes()).await.expect("asked");
            stream
        };
        let mut unread = ask().await;
        unread.read_exact(&mut [0; 1]).await.expect("an answer");
        let mut waiting = ask().await;
        let soon = Duration::from_millis(100);
        let early = timeout(soon, waiting.read_exact(&mut [0; 1])).await;
        assert!(early.is_err(), "it waits");
        if is_blocked {
            let accounts = admin.get("/api/users").await.ok();
            let mut accounts = accounts.as_array().expect("accounts").iter();
            let account = accounts.find(|account| account["id"] == 2);
            let mut account = account.expect("eva").clone();
            account["blocked"] = json!(true);
            admin.put("/api/users/2", account).await.ok();
        } else {
            let id = eva.get("/api/reading-keys").await.ok()[0]["id"].clone();
            let path = format!("/api/reading-keys/{id}");
            assert_eq!(eva.delete(&path).await.status, 204);
        }
        let mut whole = Vec::new();
        let read = timeout(Duration::from_secs(20), waiting.read_to_end(&mut whole));
        read.await.expect("in time").expect("an answer");
        let answer = String::from_utf8_lossy(&whole);
        assert!(answer.starts_with("HTTP/1.1 401"), "{:.100}", answer);
        assert!(!answer.contains("xxxx"));
    }
}

#[tokio::test]
async fn hosts_are_checked_as_everywhere() {
    let (mut world, admin) = World::new().await;
    let mut program = program(&world, &admin).await;
    world.move_to("food.example.com").await;
    program.visitor = world.visitor();
    assert_eq!(program.get(MARCH).await.status, 421);
}

#[test]
fn the_log_tells_of_wrong_keys_and_never_the_key() {
    alone("read::keys_are_logged");
}

#[tokio::test]
#[ignore = "its log needs a process of its own, from the test above"]
async fn keys_are_logged() {
    let (world, admin) = World::new().await;
    let log = Log::default();
    let logged = log.listen();
    let new = wanted(json!({ "name": "Tajný název" }));
    let made = admin.post("/api/reading-keys", new).await.ok();
    let program = with_key(&world, &made);
    program.get(MARCH).await.ok();
    program.get("/api/read/jinam").await;
    let wrong = Program {
        visitor: world.visitor(),
        secret: "f".repeat(64),
    };
    assert_ended(&wrong.get(MARCH).await);
    drop(logged);
    let text = log.text();
    assert!(text.contains("a key for reading was made"), "{text}");
    assert_eq!(text.matches("login failed count=1").count(), 1, "{text}");
    for hidden in [program.secret.as_str(), &wrong.secret, "Tajný", PASSWORD] {
        assert!(!text.contains(hidden), "{hidden}");
    }
}
