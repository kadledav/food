//! Codes of an authenticator app as the second step of logging in.

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use rusqlite::Connection;
use serde_json::{Value, json};
use sha1::Sha1;

use crate::world::{Answer, PASSWORD, User, World};

const PATH: &str = "/api/second-step";
const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// What an authenticator app shows now, `later` seconds from now.
fn code_of(secret: &str, later: i64) -> String {
    let bits: String = secret
        .chars()
        .map(|character| format!("{:05b}", ALPHABET.find(character).expect("base32")))
        .collect();
    let bytes: Vec<u8> = (0..bits.len() / 8)
        .map(|n| u8::from_str_radix(&bits[n * 8..n * 8 + 8], 2).expect("a byte"))
        .collect();
    let mut mac = Hmac::<Sha1>::new_from_slice(&bytes).expect("a key");
    mac.update(&((Timestamp::now().as_second() + later) / 30).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let place = usize::from(hash[19] & 15);
    let four: [u8; 4] = hash[place..place + 4].try_into().expect("four bytes");
    let number = u32::from_be_bytes(four) & 0x7fff_ffff;
    format!("{:06}", number % 1_000_000)
}

/// A code that is wrong now and will be in the next minutes.
fn wrong_code(secret: &str) -> String {
    let near: Vec<_> = (-5..=20).map(|n| code_of(secret, n * 30)).collect();
    let mut codes = (0..100).map(|n| format!("{n:06}"));
    codes.find(|code| !near.contains(code)).expect("a code")
}

/// Every used code is long ago.
fn time_passes(world: &World) {
    let database = Connection::open(world.database()).expect("the database");
    database
        .execute("UPDATE second_step SET used = 0", [])
        .expect("an update");
}

fn list(codes: &Value) -> Vec<String> {
    serde_json::from_value(codes["recovery"].clone()).expect("a list of codes")
}

/// Returns the secret and the recovery codes. No code is used up.
async fn turn_on(world: &World, user: &User) -> (String, Vec<String>) {
    let started = user.post(PATH, json!({ "password": PASSWORD })).await.ok();
    let secret = started["secret"].as_str().expect("a secret").to_owned();
    let code = json!({ "code": code_of(&secret, 0) });
    let confirmed = user.post(&format!("{PATH}/confirm"), code).await.ok();
    time_passes(world);
    (secret, list(&confirmed))
}

async fn log_in(user: &User, name: &str, password: &str, code: &str) -> Answer {
    let form = json!({ "name": name, "password": password, "code": code });
    user.post("/api/login", form).await
}

fn both(code: &str) -> Value {
    json!({ "password": PASSWORD, "code": code })
}

#[tokio::test]
async fn it_is_on_only_after_a_right_code() {
    let (world, admin) = World::new().await;
    assert_eq!(admin.get(PATH).await.ok(), json!({ "state": "off" }));
    let wrong = admin.post(PATH, json!({ "password": "neni to ono" })).await;
    assert_eq!(wrong.status, 422);
    assert_eq!(admin.get(PATH).await.ok(), json!({ "state": "off" }));

    let started = admin.post(PATH, json!({ "password": PASSWORD })).await;
    assert_eq!(started.headers["cache-control"], "no-store");
    let first = started.ok()["secret"].as_str().expect("one").to_owned();
    assert_eq!(first.len(), 32);
    assert_eq!(admin.get(PATH).await.ok(), json!({ "state": "started" }));
    // Whoever only began is not locked out.
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);
    // Begun again: the secret from before is of no use.
    let started = admin.post(PATH, json!({ "password": PASSWORD })).await.ok();
    let secret = started["secret"].as_str().expect("a secret").to_owned();
    assert_ne!(first, secret);
    let confirm = format!("{PATH}/confirm");
    for code in [&code_of(&first, 0), &wrong_code(&secret), "", "12345"] {
        let refused = admin.post(&confirm, json!({ "code": code })).await;
        assert_eq!(refused.json()["code"], "wrong_code", "{code}");
        assert_eq!(refused.status, 422);
    }
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);

    let code = json!({ "code": code_of(&secret, 0) });
    let confirmed = admin.post(&confirm, code.clone()).await;
    assert_eq!(confirmed.headers["cache-control"], "no-store");
    let codes = list(&confirmed.ok());
    assert_eq!(codes.len(), 8);
    assert!(codes.iter().all(|code| code.len() == 19), "{codes:?}");
    let on = json!({ "state": "on", "recovery_left": 8, "recovery_set": 1 });
    assert_eq!(admin.get(PATH).await.ok(), on);
    // It can neither be confirmed nor begun again.
    assert_eq!(admin.post(&confirm, code).await.status, 409);
    let again = admin.post(PATH, json!({ "password": PASSWORD })).await;
    assert_eq!(again.status, 409);
    assert_eq!(admin.get(PATH).await.ok(), on);
    // Who was logged in still is.
    assert_eq!(admin.get("/api/profile").await.status, 200);
}

#[tokio::test]
async fn a_login_asks_for_the_code_only_after_the_password() {
    let (world, admin) = World::new().await;
    let before = world.log_in("sprava", "neni to ono").await.text;
    let (secret, _) = turn_on(&world, &admin).await;
    let visitor = world.visitor();
    let code = code_of(&secret, 0);
    // With a code or without, wrong names and passwords look as they always did.
    for (name, password) in [("nikdo", PASSWORD), ("sprava", "neni to ono")] {
        assert_eq!(world.log_in(name, password).await.text, before);
        let answer = log_in(&visitor, name, password, &code).await;
        assert_eq!((answer.status, &answer.text), (422, &before));
    }
    // What a page of 0.6.0 sends: it shows the message.
    let asked = world.log_in("sprava", PASSWORD).await;
    assert_eq!(
        (asked.status, &asked.json()["code"]),
        (422, &json!("code_needed"))
    );
    assert!(asked.message().contains("Načti stránku znovu"));
    assert_eq!(asked.headers.get("set-cookie"), None);

    let entered = log_in(&visitor, "sprava", PASSWORD, &code).await;
    assert_eq!(entered.status, 204, "{}", entered.text);
    let phone = visitor.logged_in(&entered);
    assert_eq!(phone.get("/api/profile").await.status, 200);
}

#[tokio::test]
async fn a_code_opens_only_once() {
    let (mut world, admin) = World::new().await;
    let (secret, recovery) = turn_on(&world, &admin).await;
    for code in [&code_of(&secret, 0), &recovery[0]] {
        // Four at the same moment.
        let tries = (0..4).map(|_| {
            // Known devices, so that nothing is slowed down.
            let (user, code) = (admin.clone(), code.clone());
            tokio::spawn(async move { log_in(&user, "sprava", PASSWORD, &code).await })
        });
        let mut statuses = Vec::new();
        for one in tries.collect::<Vec<_>>() {
            statuses.push(one.await.expect("an answer").status);
        }
        statuses.sort_unstable();
        assert_eq!(statuses, [204, 422, 422, 422], "{code}");
    }
    // Neither after a restart, nor for anything else.
    world.restart().await;
    let admin = world.again(&admin);
    for code in [&code_of(&secret, -30), &recovery[0]] {
        let again = log_in(&admin, "sprava", PASSWORD, code).await;
        assert_eq!(again.json()["code"], "wrong_code", "{code}");
        let off = admin.post(&format!("{PATH}/off"), both(code)).await;
        assert_eq!(off.json()["code"], "wrong_code", "{code}");
    }
    assert_eq!(admin.get(PATH).await.ok()["recovery_left"], 7);
    // A page can tell when the clock of the server is wrong.
    let refused = log_in(&admin, "sprava", PASSWORD, "000").await.json();
    let now = refused["now"].as_i64().expect("the time of the server");
    assert!((Timestamp::now().as_second() - now).abs() < 20);
}

#[tokio::test]
async fn a_right_password_brings_no_new_guesses() {
    let (world, admin) = World::new().await;
    let (secret, recovery) = turn_on(&world, &admin).await;
    let visitor = world.visitor();
    let wrong = wrong_code(&secret);
    let mut statuses = Vec::new();
    for _ in 0..3 {
        // The password alone is an attempt too, and forgets nothing.
        statuses.push(world.log_in("sprava", PASSWORD).await.status);
        let guess = log_in(&visitor, "sprava", PASSWORD, &wrong).await;
        statuses.push(guess.status);
    }
    assert_eq!(statuses, [422, 422, 422, 422, 422, 429]);
    let code = code_of(&secret, 0);
    // From now on a right one has to wait as well, but not on a known device.
    let late = log_in(&visitor, "sprava", PASSWORD, &code).await;
    assert_eq!(late.status, 429);
    let late = log_in(&visitor, "sprava", PASSWORD, &recovery[0]).await;
    assert_eq!(late.status, 429);
    let known = log_in(&admin, "sprava", PASSWORD, &code).await;
    assert_eq!(known.status, 204);
}

#[tokio::test]
async fn guessing_in_the_settings_is_slowed_down_too() {
    let (world, admin) = World::new().await;
    let (secret, _) = turn_on(&world, &admin).await;
    let wrong = wrong_code(&secret);
    for path in ["off", "recovery", "off", "recovery", "off"] {
        let guess = admin.post(&format!("{PATH}/{path}"), both(&wrong)).await;
        assert_eq!(guess.json()["code"], "wrong_code");
    }
    // What needs the password alone does not end the pause.
    let same = json!({ "old": PASSWORD, "new": PASSWORD });
    assert_eq!(admin.put("/api/password", same).await.status, 204);
    let off = format!("{PATH}/off");
    let right = both(&code_of(&secret, 0));
    assert_eq!(admin.post(&off, right).await.status, 429);
    assert_eq!(admin.get(PATH).await.ok()["state"], "on");
}

#[tokio::test]
async fn turning_off_and_new_recovery_codes_need_both() {
    let (world, admin) = World::new().await;
    let (secret, old) = turn_on(&world, &admin).await;
    let code = code_of(&secret, 0);
    for path in ["recovery", "off"] {
        let path = format!("{PATH}/{path}");
        let wrong = json!({ "password": "neni to ono", "code": code });
        let refused = admin.post(&path, wrong).await;
        assert_eq!((refused.status, refused.json().get("code")), (422, None));
        let missing = json!({ "password": PASSWORD });
        assert_eq!(admin.post(&path, missing).await.status, 422);
    }
    // The wrong password has not used the code up.
    let renewed = admin.post(&format!("{PATH}/recovery"), both(&code)).await;
    assert_eq!(renewed.headers["cache-control"], "no-store");
    let new = list(&renewed.ok());
    assert!(new.iter().all(|code| !old.contains(code)));
    // So a page knows that there are new ones, also when it did not get them.
    assert_eq!(admin.get(PATH).await.ok()["recovery_set"], 2);
    let refused = log_in(&admin, "sprava", PASSWORD, &old[1]).await;
    assert_eq!(refused.status, 422);
    let entered = log_in(&admin, "sprava", PASSWORD, &new[1].to_lowercase()).await;
    assert_eq!(entered.status, 204);

    // Without the app a recovery code does it.
    let off = format!("{PATH}/off");
    assert_eq!(admin.post(&off, both(&new[2])).await.status, 204);
    assert_eq!(admin.get(PATH).await.ok(), json!({ "state": "off" }));
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);
    assert_eq!(admin.post(&off, both(&new[3])).await.status, 409);
    // On again: nothing of the last time holds.
    let (other, _) = turn_on(&world, &admin).await;
    assert_ne!(other, secret);
    let refused = log_in(&admin, "sprava", PASSWORD, &new[3]).await;
    assert_eq!(refused.status, 422);
}

#[tokio::test]
async fn only_a_reset_by_somebody_else_goes_around_it() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let is_asked = async |name: &str, password: &str| {
        world.log_in(name, password).await.json()["code"] == "code_needed"
    };
    turn_on(&world, &eva).await;
    turn_on(&world, &admin).await;
    // The own change of a password, also in the list of accounts.
    let change = json!({ "old": PASSWORD, "new": "nove heslo 1" });
    assert_eq!(eva.put("/api/password", change).await.status, 204);
    assert!(is_asked("eva", "nove heslo 1").await);
    let own = json!({ "password": "nove heslo 2" });
    assert_eq!(admin.put("/api/users/1/password", own).await.status, 204);
    assert!(is_asked("sprava", "nove heslo 2").await);
    // Blocking and back.
    for (revision, blocked) in [(1, true), (2, false)] {
        let change = json!({ "revision": revision, "role": "user", "blocked": blocked });
        admin.put("/api/users/2", change).await.ok();
    }
    assert!(is_asked("eva", "nove heslo 1").await);

    let reset = json!({ "password": "od spravce 1" });
    assert_eq!(admin.put("/api/users/2/password", reset).await.status, 204);
    let eva = world.log_in("eva", "od spravce 1").await;
    assert_eq!(eva.status, 204);
    let eva = world.visitor().logged_in(&eva);
    assert_eq!(eva.get(PATH).await.ok(), json!({ "state": "off" }));
    // And the command on the server.
    let password = food::reset_password(world.database(), "sprava").expect("a password");
    assert_eq!(world.log_in("sprava", &password).await.status, 204);
}

#[tokio::test]
async fn it_is_everybodys_own_and_in_no_export() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let (secret, recovery) = turn_on(&world, &eva).await;
    assert_eq!(admin.get(PATH).await.ok(), json!({ "state": "off" }));
    assert_eq!(world.visitor().get(PATH).await.status, 401);
    let theirs = log_in(&admin, "sprava", PASSWORD, "000000").await;
    assert_eq!(theirs.status, 204, "a code that nobody asked for");
    for path in [
        "/api/export/json?from=2026-01-01&to=2026-12-31",
        "/api/export/csv?from=2026-01-01&to=2026-12-31",
        "/api/session",
        "/api/profile",
        PATH,
    ] {
        let answer = eva.get(path).await;
        assert_eq!(answer.status, 200, "{path}");
        assert!(!answer.text.contains(&secret), "{path}");
        assert!(!answer.text.contains(&recovery[0]), "{path}");
    }
    // Recovery codes are not in the database either.
    let database = Connection::open(world.database()).expect("the database");
    let stored: Vec<String> = database
        .prepare("SELECT digest FROM recovery_code")
        .expect("a query")
        .query_map([], |row| row.get(0))
        .expect("digests")
        .collect::<Result<_, _>>()
        .expect("digests");
    assert_eq!(stored.len(), 8);
    assert!(stored.iter().all(|digest| digest.len() == 64));
}
