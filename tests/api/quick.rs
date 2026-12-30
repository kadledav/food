//! Shortcuts of a phone: their keys, and the four requests a key is for.

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{Request, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use food::server::Limits;
use jiff::{Timestamp, ToSpan, Zoned};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout};

use crate::keys::Later;
use crate::world::{Answer, PASSWORD, Reply, User, World, dish, item, jpeg, soup};

const INVALID: &str = "Klíč už neplatí. V aplikaci v Nastavení vytvoř nový.";
const COUNTING: &str = "se ještě počítají.";
/// Shorter than the app has, for estimates that do not come.
const SHORT: Duration = Duration::from_millis(300);

/// A phone with a key and no cookie.
#[derive(Clone)]
struct Phone {
    visitor: User,
    secret: String,
}

async fn phone(world: &World, user: &User) -> Phone {
    let made = user.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    let made = made.await.ok();
    Phone {
        visitor: world.visitor(),
        secret: made["secret"].as_str().expect("a secret").to_owned(),
    }
}

impl Phone {
    fn request(&self, method: &str, path: &str, body: Body) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.secret))
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            .expect("a request")
    }

    async fn send(&self, method: &str, path: &str, body: Value) -> Answer {
        let request = self.request(method, path, Body::from(body.to_string()));
        self.visitor.send(request).await
    }

    async fn eat(&self, body: Value) -> Answer {
        self.send("POST", "/api/quick/meal", body).await
    }

    async fn ask(&self, body: Value) -> Answer {
        self.send("POST", "/api/quick/question", body).await
    }

    async fn weigh(&self, kg: impl Into<Value>, date: &str) -> (bool, String) {
        let body = json!({ "kg": kg.into(), "date": date });
        let answer = self.send("PUT", "/api/quick/weight", body).await;
        let message = answer.message();
        let answer = answer.ok();
        assert_eq!(answer["ok"], answer["saved"]);
        assert_eq!(answer["ok"] == true, answer["code"].is_null());
        (answer["saved"] == true, message)
    }

    async fn today(&self) -> Answer {
        self.send("GET", "/api/quick/today", Value::Null).await
    }
}

/// As Shortcuts write it: lines of 76 characters.
fn base64(bytes: &[u8]) -> String {
    let text = STANDARD.encode(bytes);
    let lines = text.as_bytes().chunks(76).map(String::from_utf8_lossy);
    lines.collect::<Vec<_>>().join("\r\n")
}

fn photo(name: &str) -> Value {
    json!({ "photo": base64(&photo_bytes(name)), "thumb": base64(&jpeg("", 50)) })
}

/// Different for different names, in the picture itself.
fn photo_bytes(name: &str) -> Vec<u8> {
    let mut bytes = jpeg("GPS 50.1 N", 3000);
    let end = bytes.len() - 2;
    bytes.splice(end..end, name.bytes());
    bytes
}

async fn eaten_today(user: &User) -> Vec<Value> {
    let today = user.get("/api/session").await.ok()["today"].clone();
    let path = format!("/api/days/{}", today.as_str().expect("a day"));
    let day = user.get(&path).await.ok();
    day["entries"].as_array().expect("entries").clone()
}

/// A refusal that a phone gets: it has the status of every other answer.
fn assert_refused(answer: &Answer, code: &str, message: &str) {
    let body = answer.json();
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(
        body,
        json!({ "ok": false, "code": code, "message": message, "remind": message })
    );
}

/// One that a page gets, or a wrong address.
fn assert_status(answer: &Answer, status: u16, message: &str) {
    assert_eq!(
        (answer.status, answer.message().as_str()),
        (status, message)
    );
}

// ── keys ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_key_is_shown_once_and_can_be_cancelled() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let answer = eva
        .post("/api/shortcut-keys", json!({ "name": "  Můj  telefon " }))
        .await;
    assert_eq!(answer.headers[header::CACHE_CONTROL], "private, no-store");
    let made = answer.ok();
    let secret = made["secret"].as_str().expect("a secret").to_owned();
    assert_eq!(
        (made["name"].as_str(), secret.len()),
        (Some("Můj telefon"), 64)
    );
    assert_eq!(made["used"], Value::Null);
    let list = eva.get("/api/shortcut-keys").await;
    assert!(!list.text.contains(&secret) && !list.text.contains("digest"));
    assert_eq!(list.json()[0]["used"], Value::Null);
    // Only a digest is stored, in no form the key itself.
    let found = std::process::Command::new("grep")
        .args(["-c", &secret])
        .arg(world.database())
        .arg(world.database().with_extension("sqlite-wal"))
        .output()
        .expect("grep");
    assert_eq!(found.status.code(), Some(1), "{found:?}");

    let phone = Phone {
        visitor: world.visitor(),
        secret: secret.clone(),
    };
    phone.today().await.ok();
    let used = eva.get("/api/shortcut-keys").await.ok()[0]["used"].clone();
    let now = Timestamp::now().as_second();
    assert!(
        used.as_i64()
            .is_some_and(|used| (now - 5..=now).contains(&used))
    );

    let path = format!("/api/shortcut-keys/{}", made["id"]);
    assert_eq!(admin.delete(&path).await.status, 404);
    phone.today().await.ok();
    assert_eq!(eva.delete(&path).await.status, 204);
    assert_eq!(eva.delete(&path).await.status, 404);
    assert_refused(&phone.today().await, "wrong_key", INVALID);
    for name in ["", " \u{200b} ", &"x".repeat(41)] {
        let answer = eva.post("/api/shortcut-keys", json!({ "name": name }));
        assert_status(&answer.await, 422, "Název musí mít 1 až 40 znaků.");
    }
}

#[tokio::test]
async fn a_full_day_takes_no_meal_of_a_phone_either() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    for n in 0..60 {
        let entry = json!({ "key": format!("one-of-many-{n}"),
                            "items": [item("rýže", 100.0, 130.0, 0.3)] });
        admin.post("/api/entries", entry).await.ok();
    }
    let full = "Na jeden den jde zapsat nejvýš 60 jídel.";
    assert_refused(&phone.eat(photo("polévka")).await, "refused", full);
    assert_refused(
        &phone.eat(json!({ "note": "polévka" })).await,
        "refused",
        full,
    );
    assert_eq!(eaten_today(&admin).await.len(), 60);
    assert!(world.fake.requests().is_empty());
}

#[tokio::test]
async fn five_keys_are_the_most_also_when_made_at_once() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let make = |user: &User| {
        let user = user.clone();
        async move {
            let new = json!({ "name": "Telefon" });
            user.post("/api/shortcut-keys", new).await.status
        }
    };
    let (a, b, c, d) = tokio::join!(make(&eva), make(&eva), make(&eva), make(&eva));
    let (e, f, g, h) = tokio::join!(make(&eva), make(&eva), make(&eva), make(&eva));
    let mut all = [a, b, c, d, e, f, g, h];
    all.sort_unstable();
    assert_eq!(all, [200, 200, 200, 200, 200, 422, 422, 422]);
    let keys = eva.get("/api/shortcut-keys").await.ok();
    assert_eq!(keys.as_array().map(Vec::len), Some(5));
    // Those of others do not count.
    assert_eq!(make(&admin).await, 200);
    eva.delete(&format!("/api/shortcut-keys/{}", keys[2]["id"]))
        .await;
    assert_eq!((make(&eva).await, make(&eva).await), (200, 422));
}

#[tokio::test]
async fn a_new_password_or_a_blocked_account_ends_the_keys() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let others = phone(&world, &admin).await;
    let id = admin.get("/api/users").await.ok()[0]["id"].clone();

    let first = phone(&world, &eva).await;
    let change = json!({ "old": PASSWORD, "new": "modra lampa 1" });
    assert_eq!(eva.put("/api/password", change).await.status, 204);
    assert_refused(&first.today().await, "wrong_key", INVALID);
    assert_eq!(eva.get("/api/shortcut-keys").await.ok(), json!([]));

    let second = phone(&world, &eva).await;
    let reset = json!({ "password": PASSWORD, "proof": { "password": PASSWORD } });
    let path = format!("/api/users/{id}/password");
    assert_eq!(admin.put(&path, reset).await.status, 204);
    assert_refused(&second.today().await, "wrong_key", INVALID);

    let answer = world.log_in("eva", PASSWORD).await;
    let eva = world.visitor().logged_in(&answer);
    let third = phone(&world, &eva).await;
    let mut account = admin.get("/api/users").await.ok()[0].clone();
    account["blocked"] = json!(true);
    let path = format!("/api/users/{id}");
    let account = admin.put(&path, account).await.ok();
    assert_refused(&third.today().await, "wrong_key", INVALID);
    // Neither does it come back with the account.
    let mut account = account.clone();
    account["blocked"] = json!(false);
    admin.put(&path, account).await.ok();
    assert_refused(&third.today().await, "wrong_key", INVALID);
    others.today().await.ok();
}

#[tokio::test]
async fn a_key_asked_for_before_a_new_password_is_not_made_after_it() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let id = admin.get("/api/users").await.ok()[0]["id"].clone();
    let (send, body) = oneshot::channel();
    let request = Request::builder()
        .method("POST")
        .uri("/api/shortcut-keys")
        .header(header::COOKIE, &eva.cookies)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::new(Later::new(body)))
        .expect("a request");
    let thief = eva.clone();
    let late = tokio::spawn(async move { thief.send(request).await.status });
    sleep(Duration::from_millis(50)).await;
    let path = format!("/api/users/{id}/password");
    let reset = json!({ "password": "modra lampa 1", "proof": { "password": PASSWORD } });
    assert_eq!(admin.put(&path, reset).await.status, 204);
    send.send(Bytes::from_static(b"{\"name\":\"Telefon\"}"))
        .expect("waiting");
    assert_eq!(late.await.expect("an answer"), 401);
}

/// Every address of the API, from the router itself: a new one is tried too.
pub fn addresses() -> BTreeSet<String> {
    let routes = include_str!("../../src/http.rs");
    let parts = routes.split(".route(").skip(1);
    let paths = parts.filter_map(|part| part.split('"').nth(1));
    let mut filled = BTreeSet::new();
    for path in paths.filter(|path| *path != "/healthz") {
        let path = path
            .replace("{date}", "2026-03-01")
            .replace("{format}", "json?from=2026-03-01&to=2026-03-02")
            .replace("{code}", "8594001234561")
            .replace("{key}", "a-key-of-a-request")
            .replace("{size}", "small")
            .replace("{version}", "0a1b2c3d4e5f6071");
        let path = path.replace("{id}", "1").replace("{position}", "0");
        assert!(!path.contains('{'), "{path}");
        filled.insert(path);
    }
    filled
}

#[tokio::test]
async fn the_key_opens_nothing_else_and_the_cookie_not_this() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let addresses = addresses();
    assert!(addresses.len() > 45, "{addresses:?}");
    for path in &addresses {
        let is_public = [
            "/session",
            "/setup",
            "/login",
            "/login/google",
            "/login/google/finish",
            "/setup/google",
        ]
        .contains(&path.as_str());
        for method in ["GET", "POST", "PUT", "DELETE"] {
            let answer = phone.send(method, &format!("/api{path}"), json!({})).await;
            let expected: &[u16] = match (is_public, method) {
                // Google is not on here.
                (true, _) => &[200, 405, 409, 422],
                // An address without the method says only that.
                (false, _) => &[401, 405],
            };
            assert!(
                expected.contains(&answer.status),
                "{method} {path}: {}",
                answer.status
            );
        }
        if !is_public {
            let tried = ["GET", "POST", "PUT", "DELETE"].map(|method| {
                let path = format!("/api{path}");
                let phone = phone.clone();
                async move { phone.send(method, &path, json!({})).await.status }
            });
            let [get, post, put, delete] = tried;
            let statuses = tokio::join!(get, post, put, delete);
            let statuses = [statuses.0, statuses.1, statuses.2, statuses.3];
            assert!(statuses.contains(&401), "{path}");
        }
    }
    let session = phone.send("GET", "/api/session", Value::Null).await.ok();
    assert_eq!(session, json!({ "state": "login" }));

    let weight = json!({ "kg": 80 });
    for (method, path, body) in [
        ("POST", "meal", json!({ "note": "rohlík" })),
        ("POST", "question", json!({ "note": "rohlík" })),
        ("PUT", "weight", weight),
        ("GET", "today", Value::Null),
        ("GET", "jinam", Value::Null),
    ] {
        let path = format!("/api/quick/{path}");
        let answer = admin.call(method, &path, body).await;
        assert_refused(&answer, "wrong_key", INVALID);
    }
    assert_eq!(eaten_today(&admin).await, Vec::<Value>::new());
    assert_eq!(world.fake.requests().len(), 0);
    let lost = "Tuhle adresu aplikace nezná. Zkontroluj ji ve zkratce.";
    for (method, path) in [("GET", "/api/quick/jinam"), ("GET", "/api/quick/meal")] {
        let answer = phone.send(method, path, Value::Null).await;
        assert_status(&answer, 404, lost);
        assert_eq!(answer.json()["remind"], lost);
    }
}

#[tokio::test]
async fn wrong_keys_are_slowed_down_and_the_owner_is_not() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    for n in 0..60 {
        let stranger = Phone {
            visitor: world.visitor(),
            secret: format!("{n:064x}"),
        };
        let answer = stranger.today().await;
        if n < 5 {
            assert_refused(&answer, "wrong_key", INVALID);
        } else {
            let code = answer.json()["code"].clone();
            assert_eq!((answer.status, code), (200, json!("too_many_tries")), "{n}");
            assert!(answer.message().starts_with("Příliš mnoho pokusů."));
        }
    }
    phone.today().await.ok();
    // Nor do they use up the attempts to log in.
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);
}

#[tokio::test]
async fn hosts_and_origins_are_checked_as_everywhere() {
    let (mut world, admin) = World::new().await;
    let mut phone = phone(&world, &admin).await;
    world.move_to("food.example.com").await;
    phone.visitor = world.visitor();
    let phone = phone;
    let send = |host: &'static str, origin: Option<&'static str>| {
        let body = Body::from(json!({ "kg": 80 }).to_string());
        let mut request = phone.request("PUT", "/api/quick/weight", body);
        let headers = request.headers_mut();
        headers.insert(header::HOST, host.parse().expect("a host"));
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, origin.parse().expect("an origin"));
        }
        phone.visitor.send(request)
    };
    let own = "food.example.com";
    assert_eq!(send(own, Some("https://evil.example")).await.status, 403);
    assert_eq!(send("evil.example", None).await.status, 421);
    // Shortcuts send no origin.
    assert_eq!(send(own, None).await.status, 200);
}

// ── a meal ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_photo_goes_the_same_way_as_from_the_page() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let phone = phone(&world, &admin).await;
    let mut body = photo("a");
    body["note"] = json!("bez  másla");
    let answer = phone.eat(body).await.ok();
    let message = answer["message"].as_str().expect("a message");
    let end = ": Bramborová polévka, 7 až 11 g tuku. Na hraně. Dnes zbývá 39 g tuku.";
    assert!(message.ends_with(end), "{message}");
    assert_eq!(answer["done"], true);

    let meta = json!({ "key": "from-the-page", "note": "bez  másla" });
    let picture = photo_bytes("a");
    let small = jpeg("", 50);
    let from_page = admin.upload("/api/entries/analyse", &meta, Some((&small, &picture)));
    let from_page = from_page.await.ok();
    let mut from_page = admin.finished("entries", &from_page["id"]).await;
    let mut from_phone = admin
        .get(&format!("/api/entries/{}", answer["entry_id"]))
        .await
        .ok();
    let requests = world.fake.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].1, requests[1].1);
    // They differ in who they are and in what was eaten before.
    for entry in [&mut from_page, &mut from_phone] {
        entry["analysis"]["photo"]["id"] = Value::Null;
        for of_its_own in ["id", "time", "verdict"] {
            entry[of_its_own] = Value::Null;
        }
    }
    assert_eq!(from_page, from_phone);
}

#[tokio::test]
async fn the_same_photo_is_one_meal() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let mut other_metadata = photo("a");
    let picture = jpeg("another time", 3000);
    let picture = [&picture[..picture.len() - 2], b"a\xff\xd9"].concat();
    other_metadata["photo"] = json!(base64(&picture));
    other_metadata["thumb"] = json!(base64(&jpeg("", 60)));
    other_metadata["note"] = json!("jiná poznámka");
    world.fake.close();
    let all = async {
        tokio::join!(
            phone.eat(photo("a")),
            phone.eat(photo("a")),
            phone.eat(other_metadata.clone()),
        )
    };
    let open = async {
        world.fake.received(1).await;
        sleep(Duration::from_millis(100)).await;
        world.fake.open();
    };
    let ((one, two, three), ()) = tokio::join!(all, open);
    let (one, two, three) = (one.ok(), two.ok(), three.ok());
    assert_eq!((&one, &one), (&two, &three));
    assert_eq!(one["done"], true);
    assert_eq!(phone.eat(photo("a")).await.ok(), one);
    assert_eq!(world.fake.requests().len(), 1);
    assert_eq!(eaten_today(&admin).await.len(), 1);

    // Another photo is another meal, and a question is no meal.
    phone.eat(photo("b")).await.ok();
    assert_eq!(eaten_today(&admin).await.len(), 2);
    world
        .fake
        .set(Reply::Json(json!({ "dishes": [dish("Dort", 8.0, &[])] })));
    let asked = phone.ask(photo("a")).await.ok();
    assert_eq!(phone.ask(photo("a")).await.ok(), asked);
    assert_eq!(world.fake.requests().len(), 3);
    assert_eq!(eaten_today(&admin).await.len(), 2);

    // What was deleted does not come back by itself.
    let path = format!("/api/entries/{}", one["entry_id"]);
    assert_eq!(admin.delete(&path).await.status, 204);
    let gone = "Tohle jídlo už bylo zapsané a pak smazané. Znovu ho zapiš v aplikaci.";
    assert_refused(&phone.eat(photo("a")).await, "conflict", gone);
    // Of somebody else it is another photo.
    let eva = world.user(&admin, "eva").await;
    world.fake.set(Reply::Json(soup()));
    let evas = crate::quick::phone(&world, &eva).await;
    evas.eat(photo("a")).await.ok();
    assert_eq!(eaten_today(&eva).await.len(), 1);
}

#[tokio::test]
async fn the_same_text_is_one_meal_for_two_minutes() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let text = |note: &str| phone.eat(json!({ "note": note, "photo": "", "thumb": null }));
    let (one, two) = tokio::join!(text("dva rohlíky"), text(" Dva  rohlíky"));
    let one = one.ok();
    assert_eq!(one["entry_id"], two.ok()["entry_id"]);
    assert_ne!(one["entry_id"], text("tři rohlíky").await.ok()["entry_id"]);
    // Two minutes later.
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let later = "UPDATE request_key SET created = created - 121, key = key || 'x'";
    database.execute(later, []).expect("older");
    assert_ne!(one["entry_id"], text("dva rohlíky").await.ok()["entry_id"]);
    assert_eq!(eaten_today(&admin).await.len(), 3);
}

#[tokio::test]
async fn the_day_and_the_meal_follow_from_the_photo() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let two_days_ago = Zoned::now().with_time_zone(jiff::tz::TimeZone::UTC);
    let two_days_ago = two_days_ago.checked_sub(2.days()).expect("a day").date();
    let mut body = photo("a");
    // 12:10 in the time zone of the server.
    body["taken"] = json!(format!("{two_days_ago}T14:10:00+02:00"));
    let answer = phone.eat(body).await.ok();
    let entry = format!("/api/entries/{}", answer["entry_id"]);
    let entry = admin.get(&entry).await.ok();
    assert_eq!(
        (&entry["date"], &entry["time"], &entry["meal"]),
        (
            &json!(two_days_ago.to_string()),
            &json!("12:10"),
            &json!("lunch")
        )
    );
    let start = format!("Oběd {}. {}.: ", two_days_ago.day(), two_days_ago.month());
    let message = answer["message"].as_str().expect("a message");
    assert!(message.starts_with(&start) && !message.contains("zbývá"));

    let mut old = photo("b");
    let week = Timestamp::now().as_second() - 7 * 24 * 3600 - 60;
    let week = Timestamp::from_second(week).expect("a time");
    old["taken"] = json!(week.to_string());
    let too_old = "Fotka je starší než týden, zapiš ji v aplikaci.";
    assert_refused(&phone.eat(old).await, "refused", too_old);
    assert_eq!(world.fake.requests().len(), 1);
}

#[tokio::test]
async fn what_cannot_be_read_writes_nothing() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let mut cut = photo("a");
    let whole = cut["photo"].as_str().expect("a text").to_owned();
    cut["photo"] = json!(base64(&photo_bytes("a")[..1500]));
    let mut damaged = photo("a");
    damaged["photo"] = json!(whole.replace('A', "*"));
    let mut wide = photo("a");
    wide["thumb"] = json!(base64(&jpeg("", 41 * 1024)));
    let mut alone = photo("a");
    alone["thumb"] = json!("");
    let mut when = photo("a");
    when["taken"] = json!("včera v poledne");
    let shape = "Požadavek nemá správný tvar.";
    for (body, message) in [
        (cut, "Fotka není v pořádku, čeká se celý JPEG."),
        (damaged, "Fotka ze zkratky nedorazila celá. Zkus to znovu."),
        (wide, "Fotka je příliš velká."),
        (
            alone,
            "Zkratka poslala fotku bez náhledu. Oprav ji podle návodu v aplikaci.",
        ),
        (
            when,
            "Datu ze zkratky nerozumím. Nastav v ní formát ISO 8601 i s časem.",
        ),
        (json!({}), "Přidej fotku nebo napiš, co to je."),
        (json!({ "note": 5 }), shape),
        (json!([]), shape),
        (Value::Null, shape),
    ] {
        assert_refused(&phone.eat(body.clone()).await, "refused", message);
        if body.get("taken").is_none() {
            assert_refused(&phone.ask(body).await, "refused", message);
        }
    }
    let large = json!({ "photo": "A".repeat(900 * 1024) });
    let too_large = "Fotka je příliš velká nebo nedorazila celá.";
    assert_refused(&phone.eat(large).await, "refused", too_large);
    assert_eq!(world.fake.requests().len(), 0);
    assert_eq!(eaten_today(&admin).await, Vec::<Value>::new());
    assert_eq!(admin.get("/api/queries").await.ok(), json!([]));
}

#[tokio::test]
async fn the_largest_photo_fits_with_line_breaks() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let fill = |bytes: usize| jpeg("", bytes - jpeg("", 0).len());
    let (large, small) = (fill(600 * 1024), fill(40 * 1024));
    let body = json!({ "photo": base64(&large), "thumb": base64(&small), "note": "oběd" });
    assert!(body.to_string().len() <= 900 * 1024);
    phone.eat(body).await.ok();
}

#[tokio::test]
async fn without_a_model_nothing_is_written() {
    let (world, admin) = World::with(|config| config.analysis = None).await;
    let phone = phone(&world, &admin).await;
    let message = "Rozbor není zapnutý, na serveru chybí klíč k API.";
    assert_refused(
        &phone.eat(json!({ "note": "rohlík" })).await,
        "refused",
        message,
    );
    assert_refused(&phone.ask(photo("a")).await, "refused", message);
    assert_eq!(eaten_today(&admin).await, Vec::<Value>::new());
    assert_eq!(
        phone.weigh(80, "").await,
        (true, "Váha 80 kg je zapsaná.".to_owned())
    );
}

#[tokio::test]
async fn failures_are_said_and_another_try_starts_again() {
    let (world, admin) = World::with(|config| config.daily_analyses = 4).await;
    let phone = phone(&world, &admin).await;
    world.fake.set(Reply::Json(json!({
        "title": "", "items": [], "flags": [], "confidence": "low", "question": null, "label": null,
    })));
    let answer = phone.eat(photo("a")).await.ok();
    let blind = "Jídlo na fotce nevidím, mrkni na to v aplikaci.";
    assert_eq!(
        (&answer["message"], &answer["done"]),
        (&json!(blind), &json!(true))
    );
    world.fake.set(Reply::Json(soup()));
    let again = phone.eat(photo("a")).await.ok();
    assert_eq!(again["entry_id"], answer["entry_id"]);
    let message = again["message"].as_str().expect("a message");
    assert!(message.contains("Bramborová polévka"), "{message}");

    world.fake.set(Reply::Json(json!({ "dishes": [] })));
    let answer = phone.ask(photo("a")).await.ok();
    let blind = "Jídlo na fotce nevidím, zkus ji vyfotit znovu.";
    assert_eq!(answer["message"], blind);
    assert_eq!(
        (&answer["ok"], &answer["code"]),
        (&json!(false), &json!("no_food"))
    );
    world
        .fake
        .set(Reply::Json(json!({ "dishes": [dish("Dort", 8.0, &[])] })));
    let again = phone.ask(photo("a")).await.ok();
    assert_eq!(again["query_id"], answer["query_id"]);
    assert_eq!(again["message"], "Dort, 4 až 8 g tuku a 236 kcal.");

    // The limit is the one of the page.
    let spent = &admin.get("/api/session").await.ok()["analyses"]["spent"];
    assert_eq!(spent, 4);
    let answer = phone.eat(photo("b")).await.ok();
    let message = answer["message"].as_str().expect("a message");
    let end = "hodnoty chybí, dnešní počet rozborů je vyčerpaný.";
    assert!(
        message.ends_with(end) && answer["done"] == true,
        "{message}"
    );
    // The meal is written, which is what was asked.
    assert_eq!(
        (&answer["ok"], &answer["code"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(phone.eat(photo("b")).await.ok(), answer);
    assert_eq!(eaten_today(&admin).await.len(), 2);
    let answer = phone.ask(photo("b")).await.ok();
    assert_eq!(
        answer["message"],
        "Dnešní počet rozborů je vyčerpaný, zkus to zítra."
    );
    assert_eq!(
        (&answer["ok"], &answer["code"]),
        (&json!(false), &json!("daily_limit"))
    );
    assert_eq!(world.fake.requests().len(), 4);
}

// ── waiting ────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_long_estimate_is_answered_without_it() {
    let (world, admin) = World::with(|config| config.shortcut_wait = SHORT).await;
    let phone = phone(&world, &admin).await;
    world.fake.close();
    let start = Instant::now();
    let answer = phone.eat(photo("a")).await.ok();
    assert!(start.elapsed() >= SHORT);
    let message = answer["message"].as_str().expect("a message");
    assert!(
        message.ends_with(COUNTING) && answer["done"] == false,
        "{message}"
    );
    let answer = phone.ask(photo("a")).await.ok();
    assert_eq!(
        (&answer["message"], &answer["done"]),
        (
            &json!("Ještě se to počítá. Odpověď najdeš za chvíli v aplikaci."),
            &json!(false)
        )
    );
    world.fake.open();
}

#[tokio::test]
async fn those_who_wait_hold_nothing_and_are_only_a_few() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let (phone, evas) = (phone(&world, &admin).await, phone(&world, &eva).await);
    world.fake.close();
    let waiting: Vec<_> = (0..5)
        .map(|n| {
            let phone = phone.clone();
            tokio::spawn(async move { phone.eat(photo(&format!("photo {n}"))).await.ok() })
        })
        .collect();
    let all_written = async {
        while eaten_today(&admin).await.len() < 5 {
            sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(Duration::from_secs(10), all_written)
        .await
        .expect("written before their values are known");
    // The sixth does not wait, and neither does anything of the page: neither
    // the database nor the two places for uploads are taken.
    let sixth = timeout(Duration::from_secs(5), phone.eat(photo("sixth")));
    assert_eq!(sixth.await.expect("at once").ok()["done"], false);
    let picture = photo_bytes("page");
    let meta = json!({ "key": "from-the-page" });
    let page = eva.upload("/api/entries/analyse", &meta, Some((&picture, &picture)));
    let page = timeout(Duration::from_secs(5), page).await;
    assert_eq!(page.expect("at once").status, 200);
    evas.today().await.ok();
    assert!(waiting.iter().all(|task| !task.is_finished()));
    world.fake.open();
    for task in waiting {
        assert_eq!(task.await.expect("an answer")["done"], true);
    }
}

/// A request as a phone sends it over a real connection.
async fn connected(
    address: std::net::SocketAddr,
    phone: &Phone,
    path: &str,
    body: &str,
) -> TcpStream {
    let mut stream = TcpStream::connect(address).await.expect("connected");
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        phone.secret,
        body.len()
    );
    stream.write_all(head.as_bytes()).await.expect("sent");
    stream.write_all(body.as_bytes()).await.expect("sent");
    stream
}

async fn answer_of(mut stream: TcpStream) -> String {
    let mut answer = String::new();
    let end = timeout(Duration::from_secs(10), stream.read_to_string(&mut answer));
    end.await.expect("an end").expect("a text");
    answer
}

#[tokio::test]
async fn waiting_ends_with_the_connection() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let address = world.listen(Limits::default()).await;
    world.fake.close();
    let mut streams = Vec::new();
    for n in 0..5 {
        let body = photo(&n.to_string()).to_string();
        streams.push(connected(address, &phone, "/api/quick/meal", &body).await);
    }
    let all_wait = async {
        while eaten_today(&admin).await.len() < 5 {
            sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(Duration::from_secs(10), all_wait)
        .await
        .expect("written");
    let mut quick = photo("sixth");
    quick["note"] = json!("další");
    assert_eq!(phone.eat(quick).await.ok()["done"], false);
    drop(streams);
    sleep(Duration::from_millis(200)).await;
    // There is a place again, so this one waits.
    let one = phone.clone();
    let waits = tokio::spawn(async move { one.eat(photo("seventh")).await.ok() });
    sleep(Duration::from_millis(300)).await;
    assert!(!waits.is_finished());
    // And what the others sent is not lost.
    world.fake.open();
    assert_eq!(waits.await.expect("an answer")["done"], true);
    assert_eq!(eaten_today(&admin).await.len(), 7);
}

#[tokio::test]
async fn waiting_may_take_longer_than_an_upload_may_pause() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let stall = Duration::from_millis(200);
    let limits = Limits {
        pause: stall,
        stall,
        ..Limits::default()
    };
    let address = world.listen(limits).await;
    world.fake.close();
    let body = photo("a").to_string();
    let stream = connected(address, &phone, "/api/quick/meal", &body).await;
    sleep(stall * 5).await;
    world.fake.open();
    let answer = answer_of(stream).await;
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("\"done\":true"));
}

#[tokio::test]
async fn a_refused_photo_still_gets_its_sentence() {
    let (world, admin) = World::new().await;
    let mut phone = phone(&world, &admin).await;
    let address = world.listen(Limits::default()).await;
    // A photo that nobody made smaller.
    let body = json!({ "photo": "A".repeat(5 * 1024 * 1024) }).to_string();
    let stream = connected(address, &phone, "/api/quick/meal", &body).await;
    let answer = answer_of(stream).await;
    assert!(
        answer.starts_with("HTTP/1.1 200") && answer.contains("příliš velká"),
        "{answer}"
    );
    phone.secret = "wrong".to_owned();
    let stream = connected(address, &phone, "/api/quick/meal", &body).await;
    let answer = answer_of(stream).await;
    assert!(
        answer.starts_with("HTTP/1.1 200") && answer.contains(INVALID),
        "{answer}"
    );
}

#[tokio::test]
async fn a_refused_photo_of_a_slow_phone_gets_its_sentence_too() {
    let (world, admin) = World::new().await;
    let mut phone = phone(&world, &admin).await;
    let limits = Limits {
        request: SHORT,
        ..Limits::default()
    };
    let address = world.listen(limits).await;
    phone.secret = "wrong".to_owned();
    let mut stream = TcpStream::connect(address).await.expect("connected");
    let body = photo("a").to_string();
    let (first, second) = body.split_at(body.len() / 2);
    let head = format!(
        "POST /api/quick/meal HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\
         Authorization: Bearer wrong\r\nContent-Length: {}\r\n\r\n{first}",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.expect("sent");
    sleep(SHORT * 3).await;
    stream.write_all(second.as_bytes()).await.expect("sent");
    let answer = answer_of(stream).await;
    assert!(answer.contains(INVALID), "{answer}");
}

#[tokio::test]
async fn a_key_cancelled_on_the_way_does_nothing_more() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let keys = || async { admin.get("/api/shortcut-keys").await.ok() };
    let path = format!("/api/shortcut-keys/{}", keys().await[0]["id"]);
    let (send, body) = oneshot::channel();
    let request = phone.request("POST", "/api/quick/meal", Body::new(Later::new(body)));
    let visitor = phone.visitor.clone();
    let late = tokio::spawn(async move { visitor.send(request).await });
    sleep(Duration::from_millis(50)).await;
    assert_eq!(admin.delete(&path).await.status, 204);
    send.send(photo("a").to_string().into()).expect("waiting");
    assert_refused(&late.await.expect("an answer"), "wrong_key", INVALID);
    assert_eq!(eaten_today(&admin).await, Vec::<Value>::new());

    // While it waits for the values the meal is written already.
    let phone = crate::quick::phone(&world, &admin).await;
    let path = format!("/api/shortcut-keys/{}", keys().await[0]["id"]);
    world.fake.close();
    let waits = tokio::spawn(async move { phone.eat(photo("b")).await });
    world.fake.received(1).await;
    assert_eq!(admin.delete(&path).await.status, 204);
    world.fake.open();
    assert_refused(&waits.await.expect("an answer"), "wrong_key", INVALID);
    assert_eq!(eaten_today(&admin).await.len(), 1);
}

#[tokio::test]
async fn a_weight_of_a_key_cancelled_on_the_way_is_not_stored() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let keys = admin.get("/api/shortcut-keys").await.ok();
    let (send, body) = oneshot::channel();
    let request = phone.request("PUT", "/api/quick/weight", Body::new(Later::new(body)));
    let late = tokio::spawn(async move { phone.visitor.send(request).await });
    sleep(Duration::from_millis(50)).await;
    let path = format!("/api/shortcut-keys/{}", keys[0]["id"]);
    assert_eq!(admin.delete(&path).await.status, 204);
    send.send(r#"{"kg": 80}"#.into()).expect("waiting");
    assert_refused(&late.await.expect("an answer"), "wrong_key", INVALID);
    let weights = admin.get("/api/weights?from=2000-01-01&to=2100-01-01");
    assert_eq!(weights.await.ok(), json!([]));
}

/// Nothing wakes the one who waits when a key or an entry is deleted.
#[tokio::test]
async fn what_ended_while_a_phone_waited_is_said_at_the_end() {
    let (world, admin) = World::with(|config| config.shortcut_wait = SHORT * 3).await;
    world.fake.close();
    for (n, is_key) in [(1, true), (2, false)] {
        let phone = phone(&world, &admin).await;
        let waits = tokio::spawn(async move { phone.eat(photo(&n.to_string())).await });
        world.fake.received(n).await;
        if is_key {
            let keys = admin.get("/api/shortcut-keys").await.ok();
            let path = format!("/api/shortcut-keys/{}", keys[0]["id"]);
            assert_eq!(admin.delete(&path).await.status, 204);
        } else {
            for entry in eaten_today(&admin).await {
                let path = format!("/api/entries/{}", entry["id"]);
                assert_eq!(admin.delete(&path).await.status, 204);
            }
        }
        let answer = waits.await.expect("an answer").json();
        let code = if is_key { "wrong_key" } else { "not_found" };
        assert_eq!(
            (&answer["ok"], &answer["code"]),
            (&json!(false), &json!(code))
        );
    }
    world.fake.open();
}

// ── a question, a weight, today ────────────────────────────────────────────

#[tokio::test]
async fn a_question_says_the_best_dish() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let phone = phone(&world, &admin).await;
    let dishes = [
        dish("Smažený sýr", 80.0, &["fried"]),
        dish("Kuře s rýží", 8.0, &[]),
        dish("Guláš", 24.0, &[]),
    ];
    world.fake.set(Reply::Json(json!({ "dishes": dishes })));
    let answer = phone.ask(photo("a")).await.ok();
    assert_eq!(
        answer["message"],
        "V pohodě: Kuře s rýží, 4 až 8 g tuku. Pak dnes zbude 42 g tuku. \
         V aplikaci jsou ještě 2 další jídla."
    );
    let shown = format!("/api/queries/{}", answer["query_id"]);
    assert_eq!(
        admin.get(&shown).await.ok()["dishes"][0]["title"],
        "Kuře s rýží"
    );
    world
        .fake
        .set(Reply::Json(json!({ "dishes": [&dishes[0]] })));
    let answer = phone.ask(json!({ "note": "smažák" })).await.ok();
    assert_eq!(
        answer["message"],
        "Radši ne: Smažený sýr, 40 až 80 g tuku. Nevejde se ani čtvrtina."
    );
    assert_eq!(eaten_today(&admin).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_weight_replaces_nothing_and_an_unusual_one_is_not_stored() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let today = Zoned::now().with_time_zone(jiff::tz::TimeZone::UTC).date();
    let day = |ago: i64| today.checked_sub(ago.days()).expect("a day");
    let is = |answer: (bool, String), saved, message: &str| {
        assert_eq!(answer, (saved, message.to_owned()));
    };
    is(
        phone.weigh("81,46 kg", "").await,
        true,
        "Váha 81,5 kg je zapsaná.",
    );
    let there = "Pro dnešek už je váha zapsaná.";
    is(phone.weigh(82, &today.to_string()).await, false, there);
    is(phone.weigh(81.5, "").await, false, there);
    // Unusual, but the day is taken: that is the reason.
    is(phone.weigh(120, "").await, false, there);
    let unusual = "Tahle váha je o dost jiná než obvykle. Jestli sedí, zapiš ji v aplikaci.";
    is(
        phone.weigh("180", &day(1).to_string()).await,
        false,
        unusual,
    );
    let (one, two) = (day(2).to_string(), format!("{}T08:00:00Z", day(2)));
    let (one, two) = tokio::join!(phone.weigh(81, &one), phone.weigh(82, &two));
    assert_eq!([one.0, two.0].iter().filter(|saved| **saved).count(), 1);

    let list = format!("/api/weights?from={}&to={today}", day(9));
    let weights = admin.get(&list).await.ok();
    assert_eq!(weights.as_array().map(Vec::len), Some(2));
    assert_eq!(weights[1]["kg"], 81.5);
    for (kg, message) in [
        (
            json!("180 lb"),
            "Váze ze zkratky nerozumím. Pošli ji v kilogramech.",
        ),
        (json!(5), "Váha musí být 20 až 400 kg."),
        (json!(null), "Požadavek nemá správný tvar."),
    ] {
        let body = json!({ "kg": kg, "date": day(5).to_string() });
        let answer = phone.send("PUT", "/api/quick/weight", body).await;
        assert_refused(&answer, "refused", message);
    }
    assert_eq!(admin.get(&list).await.ok(), weights);
}

/// Whatever weight a key tries, it learns nothing about those in the diary.
#[tokio::test]
async fn a_key_reads_no_weight() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let today = Zoned::now().with_time_zone(jiff::tz::TimeZone::UTC).date();
    let day = |ago: i64| today.checked_sub(ago.days()).expect("a day");
    for (ago, kg) in [(0, 83.4), (3, 83.7), (7, 84.1), (8, 84.6), (80, 91.2)] {
        let path = format!("/api/weights/{}", day(ago));
        let body = json!({ "kg": kg, "known": null });
        assert_eq!(admin.put(&path, body).await.status, 204);
    }
    let path = format!("/api/weights?from={}&to={today}", day(90));
    let weights = admin.get(&path).await.ok();
    let said = async |kg: f64, ago: i64| {
        let body = json!({ "kg": kg, "date": day(ago).to_string() });
        phone
            .send("PUT", "/api/quick/weight", body)
            .await
            .ok()
            .to_string()
    };
    for ago in [0, 3, 7, 8, 80] {
        // The same for a usual one, for the stored one and for an absurd one:
        // a difference would lead to the stored one in a few steps.
        let first = said(399.0, ago).await;
        for kg in [20.0, 80.0, 83.4, 83.7, 84.1, 84.6, 91.2, 95.0] {
            assert_eq!(said(kg, ago).await, first, "{kg} {ago} days ago");
        }
        let date = day(ago);
        let first = first.replace(&format!("{}. {}.", date.day(), date.month()), "");
        assert!(!first.contains(|c: char| c.is_ascii_digit()), "{first}");
    }
    // What no weight can be is refused the same way with and without one.
    for ago in [3, 4] {
        assert_eq!(said(19.0, ago).await, said(19.0, 0).await);
    }
    // Neither does an older day say whether it has one.
    assert_eq!(said(83.0, 8).await, said(83.0, 9).await);
    assert_eq!(said(83.0, 80).await, said(399.0, 81).await);
    assert_eq!(admin.get(&path).await.ok(), weights);
}

/// Falling weights would end at the usual one.
#[tokio::test]
async fn a_key_may_send_three_unusual_weights_a_day() {
    let (world, admin) = World::new().await;
    let (one, other) = (phone(&world, &admin).await, phone(&world, &admin).await);
    let today = Zoned::now().with_time_zone(jiff::tz::TimeZone::UTC).date();
    let yesterday = today.yesterday().expect("a day").to_string();
    assert!(one.weigh(80, "").await.0);
    for kg in [140, 130, 120] {
        let (saved, message) = one.weigh(kg, &yesterday).await;
        assert!(!saved && message.starts_with("Tahle váha je o dost jiná"));
    }
    // From now on nothing is said about any weight, also not of a taken day.
    let enough = "Dnes už přišlo moc neobvyklých vah. Tuhle zapiš v aplikaci.";
    for (kg, date) in [(110, &*yesterday), (80, &*yesterday), (80, "")] {
        let body = json!({ "kg": kg, "date": date });
        let answer = one.send("PUT", "/api/quick/weight", body).await;
        assert_refused(&answer, "too_many", enough);
    }
    // The other key and the page go on.
    assert!(other.weigh(80.5, &yesterday).await.0);
    let path = format!("/api/weights/{today}");
    let body = json!({ "kg": 79, "known": 80 });
    assert_eq!(admin.put(&path, body).await.status, 204);
}

/// How a meal of an older day is judged depends on what else was eaten then.
#[tokio::test]
async fn a_meal_of_another_day_says_only_what_it_is() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let phone = phone(&world, &admin).await;
    let today = Zoned::now().with_time_zone(jiff::tz::TimeZone::UTC).date();
    let day = |ago: i64| today.checked_sub(ago.days()).expect("a day");
    let much = json!({
        "key": "much-that-day", "date": day(2).to_string(), "time": "12:00", "meal": "lunch",
        "items": [item("řízek", 300.0, 900.0, 60.0)],
    });
    admin.post("/api/entries", much).await.ok();
    let said = async |name: &str, ago: i64| {
        let mut body = photo(name);
        body["taken"] = json!(format!("{}T12:10:00Z", day(ago)));
        let answer = phone.eat(body).await.ok();
        let said = answer["message"].as_str().expect("a message").to_owned();
        said.split_once(": ").expect("a day").1.to_owned()
    };
    let (after_much, after_nothing) = (said("a", 2).await, said("b", 3).await);
    assert_eq!(after_much, after_nothing);
    assert_eq!(
        after_nothing,
        "Bramborová polévka, 7 až 11 g tuku a 160 kcal."
    );
}

#[tokio::test]
async fn today_has_what_the_day_has() {
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    let empty = json!({
        "ok": true,
        "message": "Dnes ještě není nic zapsané.",
        "fat_left": null, "kcal_left": null, "missing_meal": null,
    });
    assert_eq!(phone.today().await.ok(), empty);
    admin.start_diet().await;
    let entry = |key: &str, meal: &str, fat: f64| json!({ "key": key, "meal": meal, "items": [item("kaše", 100.0, 200.0, fat)] });
    // All that may be missed, whatever the time is.
    for (key, meal) in [("lunch-001", "lunch"), ("dinner-01", "dinner")] {
        admin
            .post("/api/entries", entry(key, meal, 23.75))
            .await
            .ok();
    }
    let today = phone.today().await.ok();
    assert_eq!(today["message"], "Dnes zbývají 2 g tuku.");
    assert_eq!(
        (&today["fat_left"], &today["missing_meal"]),
        (&json!(2.4), &Value::Null)
    );
}

// ── nothing gets out ───────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log").extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn the_key_is_in_no_log_error_or_export() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    // The test runs on this thread only.
    let _logging = tracing::subscriber::set_default(subscriber);
    let (world, admin) = World::new().await;
    let phone = phone(&world, &admin).await;
    phone.eat(json!({ "note": "tajná svačina" })).await.ok();
    phone.weigh(81, "").await;
    let mut answers = String::new();
    {
        // An error of the database is logged.
        let database = rusqlite::Connection::open(world.database()).expect("the database");
        database
            .execute_batch("ALTER TABLE item RENAME TO lost")
            .expect("broken");
        let broken = phone.today().await;
        assert_refused(
            &broken,
            "failed",
            "Na serveru se něco pokazilo. Podrobnosti jsou v logu.",
        );
        answers += &broken.text;
        database
            .execute_batch("ALTER TABLE lost RENAME TO item")
            .expect("repaired");
    }
    let stranger = Phone {
        secret: format!("{:064x}", 7),
        ..phone.clone()
    };
    // Another test may have come to this line of the log first, and without a
    // log: that is remembered until the cache is rebuilt. The next wrong key
    // would be silent for ten seconds.
    tracing::callsite::rebuild_interest_cache();
    answers += &stranger.today().await.text;
    answers += &phone.eat(json!({ "photo": "*" })).await.text;
    answers += &phone.eat(json!([phone.secret])).await.text;
    for format in ["json", "csv"] {
        let path = format!("/api/export/{format}?from=2026-01-01&to=2026-12-31");
        answers += &admin.get(&path).await.text;
    }
    answers += &admin.get("/api/session").await.text;
    answers += &admin.get("/api/users").await.text;
    let logged = String::from_utf8(log.0.lock().expect("the log").clone()).expect("a text");
    assert!(logged.contains("request failed"), "{logged}");
    // The status of the answer says nothing about it.
    assert!(logged.contains("login failed"), "{logged}");
    assert!(!logged.contains(&stranger.secret), "{logged}");
    for text in [&logged, &answers] {
        assert!(!text.contains(&phone.secret), "{text}");
        assert!(!text.contains("Telefon"), "{text}");
    }
    assert!(!logged.contains("svačina"), "{logged}");
}
