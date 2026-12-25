//! Logging in by Google, with a stand-in for it: who may in, what a stolen or
//! forged answer is worth, and the mode in which there are no passwords.

use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use food::config::{Config, Google};
use jiff::Timestamp;
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

use crate::proof::come_too_late;
use crate::second_step::{Log, alone, code_of, time_passes, turn_on, wrong_code};
use crate::world::{Answer, PASSWORD, User, World, axum_serve};

const CLIENT_ID: &str = "1-test.apps.googleusercontent.com";
const CLIENT_SECRET: &str = "test-secret-of-the-client";
const HOST: &str = "127.0.0.1:8080";
const STRANGER: &str = "Tenhle účet Googlu sem nemá přístup.";

// ── the stand-in ───────────────────────────────────────────────────────────

#[derive(Clone, Default)]
enum Mood {
    #[default]
    Good,
    Status(u16, &'static str),
    /// Never answers.
    Silence,
    /// Sends the question elsewhere, where a good answer waits.
    Redirect,
    /// A good answer with so many spaces around.
    Padded(usize),
}

#[derive(Default)]
struct FakeGoogle {
    url: String,
    /// What the codes stand for; each works once.
    codes: Mutex<HashMap<String, (Departure, Value)>>,
    mood: Mutex<Mood>,
    asked: Mutex<usize>,
}

/// The query with which a browser comes to Google.
type Departure = HashMap<String, String>;

async fn change(State(fake): State<Arc<FakeGoogle>>, body: String) -> Response {
    *fake.asked.lock().expect("a count") += 1;
    let mood = fake.mood.lock().expect("a mood").clone();
    let spaces = match mood {
        Mood::Padded(spaces) => spaces,
        _ => 0,
    };
    match mood {
        Mood::Good | Mood::Padded(_) => {}
        Mood::Redirect => return Redirect::temporary("/elsewhere").into_response(),
        Mood::Status(status, body) => {
            return (StatusCode::from_u16(status).expect("a status"), body).into_response();
        }
        Mood::Silence => std::future::pending().await,
    }
    token_for(&fake, &body, spaces)
}

async fn elsewhere(State(fake): State<Arc<FakeGoogle>>, body: String) -> Response {
    token_for(&fake, &body, 0)
}

fn token_for(fake: &FakeGoogle, body: &str, spaces: usize) -> Response {
    let form = query(&format!("http://form/?{body}"));
    let refuse =
        |status, error: &str| (status, axum::Json(json!({ "error": error }))).into_response();
    if (form["client_id"].as_str(), form["client_secret"].as_str()) != (CLIENT_ID, CLIENT_SECRET) {
        return refuse(StatusCode::UNAUTHORIZED, "invalid_client");
    }
    let known = fake.codes.lock().expect("codes").remove(&form["code"]);
    let good = known.filter(|(departure, _)| {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&form["code_verifier"]));
        departure["code_challenge"] == challenge
            && departure["redirect_uri"] == form["redirect_uri"]
            && form["grant_type"] == "authorization_code"
    });
    let Some((_, claims)) = good else {
        return refuse(StatusCode::BAD_REQUEST, "invalid_grant");
    };
    let token = format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(claims.to_string()));
    let answer = json!({ "access_token": "unused", "id_token": token });
    format!("{}{answer}", " ".repeat(spaces)).into_response()
}

impl FakeGoogle {
    async fn start() -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address");
        let fake = Arc::new(Self {
            url: format!("http://{address}"),
            ..Self::default()
        });
        let router = Router::new()
            .route("/token", post(change))
            .route("/elsewhere", post(elsewhere))
            .with_state(fake.clone());
        tokio::spawn(async move { axum_serve(listener, router).await });
        fake
    }

    fn settings(&self, only: bool) -> impl FnOnce(&mut Config) + use<> {
        let google = Google {
            client_id: CLIENT_ID.to_owned(),
            client_secret: CLIENT_SECRET.to_owned(),
            base_url: Some(self.url.clone()),
            timeout: Duration::from_millis(500),
            only,
        };
        move |config| config.google = Some(google)
    }

    fn set(&self, mood: Mood) {
        *self.mood.lock().expect("a mood") = mood;
    }

    fn asked(&self) -> usize {
        *self.asked.lock().expect("a count")
    }

    /// Somebody chose an account; `more` changes what the token says.
    fn chosen(&self, departure: &Departure, sub: &str, email: &str, more: Value) -> String {
        let now = Timestamp::now().as_second();
        let mut claims = json!({
            "iss": "https://accounts.google.com", "aud": CLIENT_ID, "azp": CLIENT_ID,
            "iat": now, "exp": now + 3600, "nonce": departure["nonce"],
            "sub": sub, "email": email, "email_verified": true,
        });
        for (name, value) in more.as_object().expect("changes") {
            claims[name] = value.clone();
        }
        let mut codes = self.codes.lock().expect("codes");
        let code = format!("code-{}-{}", self.asked(), codes.len());
        codes.insert(code.clone(), (departure.clone(), claims));
        code
    }
}

fn query(address: &str) -> HashMap<String, String> {
    let address = Url::parse(address).expect("an address");
    address.query_pairs().into_owned().collect()
}

// ── a browser ──────────────────────────────────────────────────────────────

/// Takes the cookies of an answer besides those it has.
fn keeps(user: &User, answer: &Answer) -> User {
    let new = answer.cookies();
    let mut all: Vec<(String, String)> = Vec::new();
    for cookie in user.cookies.split("; ").chain(new.split("; ")) {
        let Some((name, value)) = cookie.split_once('=') else {
            continue;
        };
        all.retain(|(known, _)| known != name);
        if !value.is_empty() {
            all.push((name.to_owned(), value.to_owned()));
        }
    }
    let all: Vec<_> = all
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let mut user = user.clone();
    user.cookies = all.join("; ");
    user
}

async fn ask(user: &User, host: &str, path: &str, body: Value) -> Answer {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::HOST, host)
        .header(header::COOKIE, &user.cookies)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("a request");
    user.send(request).await
}

/// Up to the page of Google.
async fn departs(user: &User, path: &str, body: Value) -> (User, Departure) {
    let answer = ask(user, HOST, path, body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let address = answer.json()["address"].as_str().expect("one").to_owned();
    (keeps(user, &answer), query(&address))
}

async fn returns(user: &User, state: &str, code: &str) -> Answer {
    let body = json!({ "state": state, "code": code });
    ask(user, HOST, "/api/login/google/finish", body).await
}

struct Place {
    world: World,
    google: Arc<FakeGoogle>,
    admin: User,
}

impl Place {
    /// Passwords and Google, with the administrator `sprava`.
    async fn new() -> Self {
        let google = FakeGoogle::start().await;
        let (world, admin) = World::with(google.settings(false)).await;
        Self {
            world,
            google,
            admin,
        }
    }

    /// Only Google. The administrator has the Google account "1".
    async fn only() -> Self {
        let mut place = Self::new().await;
        place.link(&place.admin, "1", "sprava@example.com").await;
        place.without_passwords().await;
        place
    }

    /// The app starts with `FOOD_LOGIN=google` and the administrator logs in.
    async fn without_passwords(&mut self) {
        let settings = self.google.settings(true);
        self.world.restart_with(settings).await;
        let entered = self.log_in_as("1", "sprava@example.com", json!({})).await;
        assert_eq!(entered.status, 204, "{}", entered.text);
        self.admin = keeps(&self.world.visitor(), &entered);
    }

    fn command(&self, arguments: &[&str], login: &str) -> (bool, String) {
        let run = Command::new(env!("CARGO_BIN_EXE_food"))
            .args(arguments)
            .env("FOOD_DB", self.world.database())
            .env("FOOD_LOGIN", login)
            .output()
            .expect("the command");
        let text = [run.stdout, run.stderr].concat();
        (
            run.status.success(),
            String::from_utf8(text).expect("a text"),
        )
    }

    async fn link(&self, user: &User, sub: &str, email: &str) {
        let proof = json!({ "password": PASSWORD });
        let (user, departure) = departs(user, "/api/google/link", proof).await;
        let code = self.google.chosen(&departure, sub, email, json!({}));
        let answer = returns(&user, &departure["state"], &code).await;
        assert_eq!(answer.ok(), json!({ "done": "link" }));
    }

    async fn log_in_as(&self, sub: &str, email: &str, more: Value) -> Answer {
        let (user, departure) =
            departs(&self.world.visitor(), "/api/login/google", json!({})).await;
        let code = self.google.chosen(&departure, sub, email, more);
        returns(&user, &departure["state"], &code).await
    }

    /// In the mode without passwords: the administrator goes to Google and back.
    async fn proves(&self, sub: &str, more: Value) -> Answer {
        let (user, departure) = departs(&self.admin, "/api/google/prove", json!({})).await;
        let code = self
            .google
            .chosen(&departure, sub, "sprava@example.com", more);
        returns(&user, &departure["state"], &code).await
    }

    async fn invite(&self, id: i64, email: Value) -> Answer {
        let form = json!({ "email": email, "proof": { "password": PASSWORD } });
        self.admin
            .put(&format!("/api/users/{id}/google"), form)
            .await
    }

    async fn is_in(&self, answer: &Answer) -> bool {
        let phone = keeps(&self.world.visitor(), answer);
        phone.get("/api/profile").await.status == 200
    }

    async fn google_of(&self, id: i64) -> Value {
        let all = self.admin.get("/api/users").await.ok();
        let all = all.as_array().expect("a list");
        let one = all.iter().find(|one| one["id"] == id).expect("an account");
        one["google"].clone()
    }
}

// ── who may in ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn an_address_opens_an_account_once_and_then_only_the_same_google() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    let refused = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert!(refused.message().starts_with(STRANGER), "{}", refused.text);
    assert_eq!(place.google_of(2).await, Value::Null);

    // The case of letters does not matter, a verified address does.
    let written = place.invite(2, json!(" Eva@Example.com")).await;
    assert_eq!(written.status, 204, "{}", written.text);
    let invited = place.google_of(2).await;
    assert_eq!(
        (&invited["email"], &invited["used"]),
        (&json!("eva@example.com"), &json!(false))
    );
    let unverified = json!({ "email_verified": false });
    let unsure = place.log_in_as("7", "eva@example.com", unverified).await;
    assert_eq!(unsure.text, refused.text);
    let first = place.log_in_as("7", "EVA@example.com", json!({})).await;
    assert_eq!(first.status, 204, "{}", first.text);
    assert!(place.is_in(&first).await);
    let phone = keeps(&place.world.visitor(), &first);
    let who = phone.get("/api/session").await.ok();
    assert_eq!(who["user"]["name"], "eva");

    // Another address of the same Google, also one that is not verified.
    let more = json!({ "email_verified": false });
    let moved = place.log_in_as("7", "jinak@example.com", more).await;
    assert_eq!(moved.status, 204, "{}", moved.text);
    // Somebody else got the old address: that opens nothing.
    let other = place.log_in_as("8", "eva@example.com", json!({})).await;
    assert_eq!(other.text, refused.text);
    // Nor do addresses that only look alike.
    let similar = place
        .log_in_as("8", "eva@example.c\u{43e}m", json!({}))
        .await;
    assert_eq!(similar.text, refused.text);

    // Taken away: nobody gets in and who is in is out.
    assert_eq!(place.invite(2, Value::Null).await.status, 204);
    assert!(!place.is_in(&first).await);
    let gone = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert_eq!(gone.text, refused.text);
}

#[tokio::test]
async fn nobody_learns_who_is_here_and_no_account_makes_itself() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    place.invite(2, json!("eva@example.com")).await;
    let before = place.admin.get("/api/users").await.text;
    let mut answers = Vec::new();
    for (sub, email, more) in [
        ("7", "nikdo@example.com", json!({})),
        ("7", "eva@example.com", json!({ "email_verified": false })),
        ("7", "eva@example.com", json!({ "email": null })),
    ] {
        let answer = place.log_in_as(sub, email, more).await;
        assert_eq!(answer.status, 422);
        assert!(!place.is_in(&answer).await);
        answers.push(answer.text);
    }
    assert!(answers.iter().all(|one| *one == answers[0]), "{answers:?}");
    assert_eq!(place.admin.get("/api/users").await.text, before);

    // A blocked one is told so, as it is after a right password.
    let block = json!({ "revision": 1, "role": "user", "blocked": true });
    place.admin.put("/api/users/2", block).await.ok();
    let blocked = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert!(blocked.message().contains("zablokovaný"));
    // And the invitation is not used up by it.
    assert_eq!(place.google_of(2).await["used"], false);
}

#[tokio::test]
async fn an_invitation_ends_after_two_weeks() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    let database = rusqlite::Connection::open(place.world.database()).expect("the database");
    for (days, status) in [(15, 422), (13, 204)] {
        place.invite(2, json!("eva@example.com")).await;
        let aged = "UPDATE google SET created = created - ?1 * 86400";
        database.execute(aged, [days]).expect("an update");
        let answer = place.log_in_as("7", "eva@example.com", json!({})).await;
        assert_eq!(answer.status, status, "{days} {}", answer.text);
    }
    // Once used it does not end.
    database
        .execute("UPDATE google SET created = 0", [])
        .expect("an update");
    let answer = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

#[tokio::test]
async fn returns_without_an_attempt_hold_nobody_up() {
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let (stranger, departure) =
        departs(&place.world.visitor(), "/api/login/google", json!({})).await;
    for n in 0..100 {
        let who = if n % 2 == 0 {
            &stranger
        } else {
            &place.world.visitor()
        };
        let state = if n % 2 == 0 {
            "x"
        } else {
            departure["state"].as_str()
        };
        assert_eq!(returns(who, state, "y").await.status, 409);
    }
    let answer = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

#[tokio::test]
async fn without_google_nothing_of_an_account_goes_on() {
    let place = Place::only().await;
    place.proves("1", json!({})).await.ok();
    let new = json!({ "name": "eva", "role": "user", "email": "eva@example.com", "proof": {} });
    place.admin.post("/api/users", new).await.ok();
    let eva = place.log_in_as("7", "eva@example.com", json!({})).await;
    // As if it had got there some other way: the address was never used.
    let database = rusqlite::Connection::open(place.world.database()).expect("the database");
    database
        .execute("UPDATE google SET sub = NULL WHERE user_id = 2", [])
        .expect("an update");
    assert!(place.is_in(&eva).await);
    let away = json!({ "email": null, "proof": {} });
    assert_eq!(
        place.admin.put("/api/users/2/google", away).await.status,
        204
    );
    assert!(!place.is_in(&eva).await);
}

// ── answers that were stolen or forged ─────────────────────────────────────

#[tokio::test]
async fn a_forged_token_opens_nothing() {
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let now = Timestamp::now().as_second();
    for more in [
        json!({ "aud": "2-other.apps.googleusercontent.com" }),
        json!({ "azp": "2-other.apps.googleusercontent.com" }),
        json!({ "iss": "https://accounts.example.com" }),
        json!({ "exp": now - 1 }),
        json!({ "nonce": "of another attempt" }),
        json!({ "nonce": null }),
        json!({ "sub": null }),
    ] {
        let answer = place
            .log_in_as("1", "sprava@example.com", more.clone())
            .await;
        assert_eq!(answer.status, 422, "{more}");
        assert!(answer.message().contains("nepotvrdil"), "{}", answer.text);
        assert!(!place.is_in(&answer).await, "{more}");
    }
    let good = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(good.status, 204, "{}", good.text);
}

#[tokio::test]
async fn an_answer_works_once_and_only_in_the_browser_that_asked() {
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let visitor = place.world.visitor();
    let start = "/api/login/google";
    let (thief, departure) = departs(&visitor, start, json!({})).await;
    assert_eq!(departure["scope"], "openid email");
    assert_eq!(departure["code_challenge_method"], "S256");
    assert_eq!(departure["redirect_uri"], format!("http://{HOST}/google"));
    let state = departure["state"].clone();
    let code = || {
        place
            .google
            .chosen(&departure, "1", "sprava@example.com", json!({}))
    };
    let asked = place.google.asked();
    // A link with the answer of somebody else, in a browser with no attempt,
    // or with its own.
    let (victim, own) = departs(&visitor, start, json!({})).await;
    assert_ne!(own["state"], state);
    for (browser, state) in [
        (&visitor, &state),
        (&victim, &state),
        (&thief, &own["state"]),
    ] {
        let answer = returns(browser, state, &code()).await;
        assert_eq!(
            (answer.status, &answer.json()["code"]),
            (409, &json!("lost_attempt"))
        );
        assert_eq!(answer.cookies(), "");
    }
    // Google was not even asked.
    assert_eq!(place.google.asked(), asked);

    // Another window of the same browser goes on with the same attempt.
    let (thief, second) = departs(&thief, start, json!({})).await;
    assert_eq!(second["state"], state);
    let answer = returns(&thief, &state, &code()).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
    // It is over, for the first code, for a new one, and for the next start.
    for code in [code(), code()] {
        let again = returns(&thief, &state, &code).await;
        assert_eq!(again.json()["code"], "lost_attempt");
    }
    let (_, next) = departs(&thief, start, json!({})).await;
    assert_ne!(next["state"], state);
    assert!(!keeps(&thief, &answer).cookies.contains("food_google"));
}

#[tokio::test]
async fn a_code_that_google_does_not_take_is_refused() {
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let (user, departure) = departs(&place.world.visitor(), "/api/login/google", json!({})).await;
    let made_up = returns(&user, &departure["state"], "made up").await;
    assert_eq!(made_up.status, 422);
    // A code that was given to another attempt fails at its PKCE.
    let (_, other) = departs(&place.world.visitor(), "/api/login/google", json!({})).await;
    let stolen = place
        .google
        .chosen(&other, "1", "sprava@example.com", json!({}));
    let (user, departure) = departs(&place.world.visitor(), "/api/login/google", json!({})).await;
    let answer = returns(&user, &departure["state"], &stolen).await;
    assert_eq!(answer.status, 422, "{}", answer.text);
    assert!(!place.is_in(&answer).await);
}

#[tokio::test]
async fn a_silent_google_is_said_and_nobody_else_notices() {
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    for (mood, words) in [
        (Mood::Status(500, "x"), "neodpovídá"),
        (Mood::Status(302, "x"), "neodpovídá"),
        (Mood::Silence, "neodpovídá"),
        (Mood::Redirect, "neodpovídá"),
        (
            Mood::Status(401, r#"{"error":"invalid_client"}"#),
            "nastavené",
        ),
    ] {
        place.google.set(mood);
        let answer = place.log_in_as("1", "sprava@example.com", json!({})).await;
        assert_eq!(answer.status, 503, "{}", answer.text);
        assert!(answer.message().contains(words), "{}", answer.text);
        assert_eq!(place.admin.get("/api/profile").await.status, 200);
    }
    for nonsense in ["", "<html>", "{}", r#"{"id_token":"x"}"#] {
        place.google.set(Mood::Status(200, nonsense));
        let answer = place.log_in_as("1", "sprava@example.com", json!({})).await;
        assert_eq!(answer.status, 422, "{nonsense}");
    }
    // Whatever is larger than a token has no place in memory.
    for (spaces, status) in [(1000, 204), (1_000_000, 422)] {
        place.google.set(Mood::Padded(spaces));
        let answer = place.log_in_as("1", "sprava@example.com", json!({})).await;
        assert_eq!(answer.status, status, "{}", answer.text);
    }
    place.google.set(Mood::Good);
    let answer = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(answer.status, 204);
}

// ── adding it to the own account ───────────────────────────────────────────

#[tokio::test]
async fn adding_and_taking_away_needs_the_person() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    let link = "/api/google/link";
    let wrong = ask(&eva, HOST, link, json!({ "password": "neni to ono" })).await;
    assert_eq!(wrong.status, 422);
    assert_eq!(wrong.cookies(), "");
    // With the second step on also a code.
    let (secret, _) = turn_on(&place.world, &eva).await;
    let half = ask(&eva, HOST, link, json!({ "password": PASSWORD })).await;
    assert_eq!(half.json()["code"], "code_needed");
    let both = || json!({ "password": PASSWORD, "code": code_of(&secret, 0) });
    let (phone, departure) = departs(&eva, link, both()).await;

    // The answer of somebody else, or in the hands of somebody else.
    let mine = |sub| {
        place
            .google
            .chosen(&departure, sub, "eva@example.com", json!({}))
    };
    let foreign = returns(&eva, &departure["state"], &mine("7")).await;
    assert_eq!(foreign.json()["code"], "lost_attempt");
    let mut other = phone.clone();
    let attempt = phone
        .cookies
        .split("; ")
        .find(|c| c.starts_with("food_google"));
    other.cookies = format!("{}; {}", place.admin.cookies, attempt.expect("one"));
    let hijacked = returns(&other, &departure["state"], &mine("7")).await;
    assert_eq!(hijacked.json()["code"], "lost_attempt", "{}", hijacked.text);
    // Nor in another login of the same person.
    time_passes(&place.world);
    let (phone, departure) = departs(&eva, link, both()).await;
    let code = place
        .google
        .chosen(&departure, "7", "eva@example.com", json!({}));
    time_passes(&place.world);
    let again = json!({ "name": "eva", "password": PASSWORD, "code": code_of(&secret, 0) });
    let again = place.world.visitor().post("/api/login", again).await;
    assert_eq!(again.status, 204, "{}", again.text);
    let moved = returns(&keeps(&phone, &again), &departure["state"], &code).await;
    assert_eq!(moved.json()["code"], "lost_attempt", "{}", moved.text);
    assert_eq!(eva.get("/api/google").await.ok()["link"], Value::Null);

    time_passes(&place.world);
    let (phone, departure) = departs(&eva, link, both()).await;
    let code = place
        .google
        .chosen(&departure, "7", "eva@example.com", json!({}));
    let linked = returns(&phone, &departure["state"], &code).await;
    assert_eq!(linked.ok(), json!({ "done": "link" }));
    let shown = eva.get("/api/google").await.ok()["link"].clone();
    assert_eq!(
        (&shown["email"], &shown["used"]),
        (&json!("eva@example.com"), &json!(true))
    );
    let ago = Timestamp::now().as_second() - shown["since"].as_i64().expect("when");
    assert!((0..60).contains(&ago), "{ago}");
    // Google opens it, without the code of the app.
    let by_google = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert_eq!(by_google.status, 204, "{}", by_google.text);
    // One Google opens one account.
    let proof = json!({ "password": PASSWORD });
    let (admin, departure) = departs(&place.admin, link, proof).await;
    let code = place
        .google
        .chosen(&departure, "7", "eva@example.com", json!({}));
    let taken = returns(&admin, &departure["state"], &code).await;
    assert_eq!(taken.status, 409, "{}", taken.text);
    assert_eq!(place.google_of(1).await, Value::Null);

    // Away again, and with it whoever got in by it.
    let unlink = "/api/google/unlink";
    let half = eva.post(unlink, json!({ "password": PASSWORD })).await;
    assert_eq!(half.json()["code"], "code_needed");
    time_passes(&place.world);
    let done = eva.post(unlink, both()).await;
    assert_eq!(done.status, 204, "{}", done.text);
    assert!(
        done.cookies().contains("food_device="),
        "{}",
        done.cookies()
    );
    assert_eq!(eva.get("/api/profile").await.status, 200);
    assert!(!place.is_in(&by_google).await);
    let refused = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert!(refused.message().starts_with(STRANGER));
}

#[tokio::test]
async fn an_administrator_writes_addresses_only_with_a_proof() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    let path = "/api/users/2/google";
    let bare = place.admin.put(path, json!({ "email": "a@example.com" }));
    assert_eq!(bare.await.json()["code"], "proof_needed");
    let wrong = json!({ "email": "a@example.com", "proof": { "password": "neni to ono" } });
    assert_eq!(place.admin.put(path, wrong).await.status, 422);
    assert_eq!(place.google_of(2).await, Value::Null);
    let proof = json!({ "email": "a@example.com", "proof": { "password": PASSWORD } });
    assert_eq!(eva.put(path, proof).await.status, 403);
    for wrong in [
        "",
        "eva",
        "eva@example",
        "eva @example.com",
        "\u{435}va@example.com",
    ] {
        assert_eq!(place.invite(2, json!(wrong)).await.status, 422, "{wrong}");
    }
    // The own one goes through the settings, a foreign address is refused.
    let own = place.invite(1, json!("sprava@example.com")).await;
    assert!(own.message().contains("Nastavení"), "{}", own.text);
    place.link(&place.admin, "1", "sprava@example.com").await;
    let taken = place.invite(2, json!("sprava@example.com")).await;
    assert_eq!(taken.status, 409);
    assert_eq!(place.invite(9, json!("x@example.com")).await.status, 404);
}

// ── somebody knew the password once ────────────────────────────────────────

#[tokio::test]
async fn a_new_password_from_outside_takes_google_away() {
    let place = Place::new().await;
    for way in ["page", "command"] {
        let eva = place.world.log_in("eva", PASSWORD).await;
        let eva = if eva.status == 204 {
            keeps(&place.world.visitor(), &eva)
        } else {
            place.world.user(&place.admin, "eva").await
        };
        // Whoever knew the password has added their own Google.
        place.link(&eva, "666", "cizi@example.com").await;
        if way == "page" {
            let form = json!({ "password": PASSWORD, "proof": { "password": PASSWORD } });
            let reset = place.admin.put("/api/users/2/password", form).await;
            assert_eq!(reset.status, 204, "{}", reset.text);
        } else {
            let (is_good, text) = place.command(&["reset-password", "eva"], "password");
            assert!(is_good && text.contains("Google"), "{text}");
        }
        assert_eq!(place.google_of(2).await, Value::Null, "{way}");
        let entered = place.log_in_as("666", "cizi@example.com", json!({})).await;
        assert!(entered.message().starts_with(STRANGER), "{way}");
    }
}

#[tokio::test]
async fn an_own_new_password_takes_google_away_when_asked() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    place.link(&eva, "666", "cizi@example.com").await;
    let change = |old: &str, new: &str, unlink: Value| {
        let mut form = json!({ "old": old, "new": new });
        if !unlink.is_null() {
            form["unlink_google"] = unlink;
        }
        eva.put("/api/password", form)
    };
    let kept = change(PASSWORD, "modra lampa 1", Value::Null).await;
    assert_eq!(kept.status, 204, "{}", kept.text);
    assert_eq!(place.google_of(2).await["used"], true);
    let wrong = change(PASSWORD, "modra lampa 2", json!(true)).await;
    assert_eq!(wrong.status, 422);
    assert_eq!(place.google_of(2).await["used"], true);
    let away = change("modra lampa 1", "modra lampa 2", json!(true)).await;
    assert_eq!(away.status, 204, "{}", away.text);
    assert_eq!(place.google_of(2).await, Value::Null);
    let entered = place.log_in_as("666", "cizi@example.com", json!({})).await;
    assert!(entered.message().starts_with(STRANGER));
}

#[tokio::test]
async fn without_passwords_no_login_by_a_password_goes_on() {
    let mut place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let eva = place.world.user(&place.admin, "eva").await;
    place.link(&eva, "7", "eva@example.com").await;
    let by_google = place.log_in_as("7", "eva@example.com", json!({})).await;
    let by_google = keeps(&place.world.visitor(), &by_google);
    // With passwords allowed a new start ends nothing.
    let settings = place.google.settings(false);
    place.world.restart_with(settings).await;
    let goes_on = async |place: &Place, user: &User| {
        place.world.again(user).get("/api/profile").await.status == 200
    };
    assert!(goes_on(&place, &eva).await && goes_on(&place, &place.admin).await);
    for _ in 0..2 {
        let settings = place.google.settings(true);
        place.world.restart_with(settings).await;
        assert!(!goes_on(&place, &eva).await);
        assert!(!goes_on(&place, &place.admin).await);
        assert!(goes_on(&place, &by_google).await);
    }
}

/// Whoever knew the password had their own Google at the account and logged in
/// by it. Such a login is no better than one by the password.
#[tokio::test]
async fn a_login_by_a_google_that_is_gone_does_not_go_on_without_passwords() {
    for way in ["unlink", "password", "command"] {
        let mut place = Place::new().await;
        place.link(&place.admin, "1", "sprava@example.com").await;
        let eva = place.world.user(&place.admin, "eva").await;
        place.link(&eva, "666", "cizi@example.com").await;
        let theirs = place.log_in_as("666", "cizi@example.com", json!({})).await;
        let theirs = keeps(&place.world.visitor(), &theirs);
        let gone = match way {
            "unlink" => {
                let proof = json!({ "password": PASSWORD });
                theirs.post("/api/google/unlink", proof).await
            }
            "password" => {
                let new = "modra lampa 1";
                let form = json!({ "old": PASSWORD, "new": new, "unlink_google": true });
                theirs.put("/api/password", form).await
            }
            // As an administrator who writes another address over it.
            _ => place.invite(2, json!("eva@example.com")).await,
        };
        assert_eq!(gone.status, 204, "{}", gone.text);
        let is_in = theirs.get("/api/profile").await.status == 200;
        assert_eq!(is_in, way != "command", "{way}");
        // Then the owner comes, with a Google of their own.
        place.invite(2, json!("eva@example.com")).await;
        let hers = place.log_in_as("7", "eva@example.com", json!({})).await;
        let hers = keeps(&place.world.visitor(), &hers);
        place.without_passwords().await;
        let theirs = place.world.again(&theirs);
        assert_eq!(theirs.get("/api/profile").await.status, 401, "{way}");
        let hers = place.world.again(&hers);
        assert_eq!(hers.get("/api/profile").await.status, 200, "{way}");
    }
}

#[tokio::test]
async fn a_new_password_takes_google_away_only_with_the_second_step() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    place.link(&eva, "7", "eva@example.com").await;
    let (secret, _) = turn_on(&place.world, &eva).await;
    let change = |code: Option<&str>, unlink: bool| {
        let mut form = json!({ "old": PASSWORD, "new": "modra lampa 1", "unlink_google": unlink });
        if let Some(code) = code {
            form["code"] = json!(code);
        }
        eva.put("/api/password", form)
    };
    let half = change(None, true).await;
    assert_eq!(half.json()["code"], "code_needed", "{}", half.text);
    let wrong = change(Some(&wrong_code(&secret)), true).await;
    assert_eq!(wrong.json()["code"], "wrong_code", "{}", wrong.text);
    // Neither has done anything, and the password alone brings no new guesses.
    assert_eq!(place.google_of(2).await["used"], true);
    let mut statuses = Vec::new();
    for _ in 0..12 {
        statuses.push(change(Some(&wrong_code(&secret)), true).await.status);
    }
    assert_eq!(statuses.last(), Some(&429), "{statuses:?}");
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    place.link(&eva, "7", "eva@example.com").await;
    let (secret, _) = turn_on(&place.world, &eva).await;
    let form = json!({ "old": PASSWORD, "new": "modra lampa 1", "unlink_google": true,
        "code": code_of(&secret, 0) });
    let done = eva.put("/api/password", form).await;
    assert_eq!(done.status, 204, "{}", done.text);
    assert_eq!(place.google_of(2).await, Value::Null);
    // Without Google the code is not asked for, as before.
    let form = json!({ "old": "modra lampa 1", "new": "modra lampa 2" });
    assert_eq!(eva.put("/api/password", form).await.status, 204);
}

#[test]
fn refused_returns_are_in_the_log() {
    alone("google::refused_returns_are_counted");
}

#[tokio::test]
#[ignore = "its log needs a process of its own, from the test above"]
async fn refused_returns_are_counted() {
    let log = Log::default();
    let logged = log.listen();
    let count = |line: &str| log.text().matches(line).count();
    // Of each server one line in ten seconds.
    let place = Place::new().await;
    let stranger = place.log_in_as("9", "nikdo@example.com", json!({})).await;
    assert_eq!(stranger.status, 422);
    assert_eq!(count("login failed count=1"), 1, "{}", log.text());
    let place = Place::new().await;
    let (user, departure) = departs(&place.world.visitor(), "/api/login/google", json!({})).await;
    let made_up = returns(&user, &departure["state"], "made up").await;
    assert_eq!(made_up.status, 422, "{}", made_up.text);
    assert_eq!(count("login failed count=1"), 2, "{}", log.text());
    let place = Place::new().await;
    let lost = returns(&place.world.visitor(), "made up", "made up").await;
    assert_eq!(lost.status, 409);
    assert_eq!(count("login failed count=1"), 3, "{}", log.text());
    // Neither a login nor a Google that is out of order is a guess.
    let place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let entered = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(entered.status, 204);
    place.google.set(Mood::Redirect);
    let silent = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(silent.status, 503, "{}", silent.text);
    assert_eq!(count("login failed"), 3, "{}", log.text());
    drop(logged);
}

#[tokio::test]
async fn commands_say_what_still_holds() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    let invite = &["google", "eva", "eva@example.com"];
    let (_, text) = place.command(invite, "password");
    assert!(text.contains("Dosavadní heslo platí dál"), "{text}");
    let (_, text) = place.command(invite, "google");
    assert!(
        text.contains("reset-password") && !text.contains("Dosavadní"),
        "{text}"
    );
}

#[tokio::test]
async fn only_the_command_says_who_has_the_address() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    place.world.user(&place.admin, "petr").await;
    let petr = place.world.log_in("petr", PASSWORD).await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    assert_eq!(place.invite(2, json!("eva@example.com")).await.status, 204);

    // An invitation and one that is used; nothing changes by the refused command.
    for (email, holder) in [
        ("eva@example.com", "„eva“"),
        ("Sprava@example.com", "„sprava“"),
    ] {
        let (is_good, text) = place.command(&["google", "petr", email], "password");
        assert!(!is_good && text.contains(holder), "{text}");
        assert!(text.contains("/food google JMÉNO JINÝ-E-MAIL"), "{text}");
        assert!(!text.contains("odblokuje"), "{text}");
        let refused = place.invite(3, json!(email)).await;
        assert_eq!(refused.status, 409);
        assert_eq!(
            refused.message(),
            "Tenhle účet Googlu už patří k jinému účtu."
        );
    }
    assert!(place.is_in(&petr).await);
    assert_eq!(place.google_of(3).await, Value::Null);

    // As it was said.
    let blocked = "UPDATE user SET blocked = 1 WHERE name = 'eva'";
    let database = rusqlite::Connection::open(place.world.database()).expect("the database");
    database.execute(blocked, []).expect("an update");
    let taking = ["google", "petr", "eva@example.com"];
    let (_, text) = place.command(&taking, "password");
    assert!(text.contains("příkaz ho odblokuje"), "{text}");
    assert!(
        place
            .command(&["google", "eva", "jina@example.com"], "password")
            .0
    );
    for _ in 0..2 {
        // The second time it is its own.
        let (is_good, text) = place.command(&taking, "password");
        assert!(is_good, "{text}");
    }
}

/// Somebody else has blocked an administrator and taken the role away.
#[tokio::test]
async fn the_commands_give_an_account_back() {
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    let database = rusqlite::Connection::open(place.world.database()).expect("the database");
    let stands = || -> (String, bool, i64) {
        let one = "SELECT role, blocked, revision FROM user WHERE id = 2";
        let read = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
        database.query_row(one, [], read).expect("an account")
    };
    let google = ["google", "eva", "eva@example.com"];
    let password = ["reset-password", "eva"];
    for (arguments, login) in [(&google as &[&str], "google"), (&password, "password")] {
        let taken = "UPDATE user SET blocked = 1, role = 'user' WHERE id = 2";
        database.execute(taken, []).expect("an update");
        let (_, _, revision) = stands();
        let (is_good, text) = place.command(arguments, login);
        assert!(
            is_good && text.contains("byl zablokovaný, už není"),
            "{text}"
        );
        // Not by itself: most accounts are not of administrators.
        assert!(text.contains("--admin"), "{text}");
        assert_eq!(stands(), ("user".to_owned(), false, revision + 1));

        let raising = [arguments, &["--admin"]].concat();
        let (is_good, text) = place.command(&raising, login);
        assert!(is_good && text.contains("Je z něj správce"), "{text}");
        assert!(!text.contains("zablokovaný"), "{text}");
        assert_eq!(stands(), ("admin".to_owned(), false, revision + 2));
        let (_, text) = place.command(&raising, login);
        assert!(!text.contains("Je z něj správce"), "{text}");
        assert_eq!(stands(), ("admin".to_owned(), false, revision + 2));
    }
    for wrong in [
        &["google", "--admin"] as &[_],
        &["reset-password", "eva", "--x"],
    ] {
        assert!(!place.command(wrong, "password").0, "{wrong:?}");
    }
    let entered = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert_eq!(entered.status, 422, "the last command took Google away");
}

#[test]
fn what_is_done_to_accounts_is_in_the_log() {
    alone("google::changes_of_accounts_are_logged");
}

#[tokio::test]
#[ignore = "its log needs a process of its own, from the test above"]
async fn changes_of_accounts_are_logged() {
    let log = Log::default();
    let logged = log.listen();
    let place = Place::only().await;
    let has = |line: &str| {
        let text = log.text();
        assert_eq!(text.matches(line).count(), 1, "{line}: {text}");
    };
    let (secret, _) = turns_on_by_google(&place).await;
    has(r#"the second step was turned on account="sprava""#);
    let proof = || {
        time_passes(&place.world);
        json!({ "code": code_of(&secret, 0) })
    };
    let renewed = place.admin.post("/api/second-step/recovery", proof());
    renewed.await.ok();
    has(r#"new recovery codes were made account="sprava""#);

    let new = json!({ "name": "eva", "role": "user", "email": "eva@example.com",
        "proof": proof() });
    place.admin.post("/api/users", new).await.ok();
    let change = async |revision: i64, role: &str, blocked: bool| {
        let form = json!({ "revision": revision, "role": role, "blocked": blocked,
            "proof": proof() });
        place.admin.put("/api/users/2", form).await.ok();
    };
    change(1, "admin", false).await;
    has(r#"the account may manage accounts now account="eva" by="sprava""#);
    change(2, "admin", true).await;
    has(r#"the account was blocked account="eva" by="sprava""#);
    change(3, "admin", false).await;
    has(r#"the account was unblocked account="eva" by="sprava""#);
    change(4, "user", false).await;
    has(r#"the account may not manage accounts any more account="eva" by="sprava""#);

    // Here nobody has written a password.
    let guess = json!({ "code": wrong_code(&secret) });
    let wrong = place.admin.post("/api/second-step/off", guess).await;
    assert_eq!(wrong.status, 422);
    has("a proof by Google with a wrong code");
    let off = place.admin.post("/api/second-step/off", proof()).await;
    assert_eq!(off.status, 204, "{}", off.text);
    has(r#"the second step was turned off account="sprava""#);
    drop(logged);
    let own: Vec<_> = log
        .text()
        .lines()
        .filter(|line| line.contains(" food::"))
        .map(str::to_owned)
        .collect();
    let own = own.join("\n");
    assert!(!own.contains("a right password"), "{own}");
    assert!(!own.contains("@example") && !own.contains(&secret), "{own}");
}

#[tokio::test]
async fn the_command_logs_the_account_out() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    turn_on(&place.world, &eva).await;
    // Nothing of Google was there before: whoever is in got there by a password.
    let (is_good, text) = place.command(&["google", "eva", "eva@example.com"], "password");
    assert!(is_good && text.contains("odhlášen"), "{text}");
    assert_eq!(eva.get("/api/profile").await.status, 401);
    // Without the second step: the phone with it may be lost.
    let entered = place.world.log_in("eva", PASSWORD).await;
    assert_eq!(entered.status, 204, "{}", entered.text);
    assert_eq!(place.admin.get("/api/profile").await.status, 200);
}

#[tokio::test]
async fn others_are_logged_out_and_this_device_stays() {
    for place in [Place::new().await, Place::only().await] {
        let is_only = place.admin.get("/api/session").await.ok()["google"] == "only";
        if !is_only {
            place.link(&place.admin, "1", "sprava@example.com").await;
        }
        let other = place.log_in_as("1", "sprava@example.com", json!({})).await;
        assert!(place.is_in(&other).await);
        let done = place.admin.post("/api/logout/others", json!({})).await;
        assert_eq!(done.status, 204, "{}", done.text);
        assert!(done.cookies().contains("food_device="));
        assert!(!place.is_in(&other).await);
        assert_eq!(place.admin.get("/api/profile").await.status, 200);
        let visitor = place.world.visitor();
        let nobody = visitor.post("/api/logout/others", json!({})).await;
        assert_eq!(nobody.status, 401);
    }
}

/// A key for shortcuts of this person, made without a proof as always.
async fn has_a_key(user: &User) -> bool {
    user.get("/api/shortcut-keys").await.ok() != json!([])
}

async fn makes_a_key(user: &User) {
    let made = user.post("/api/shortcut-keys", json!({ "name": "Telefon" }));
    made.await.ok();
    assert!(has_a_key(user).await);
}

#[tokio::test]
async fn keys_for_shortcuts_end_with_the_others_only_when_asked() {
    for place in [Place::new().await, Place::only().await] {
        let admin = &place.admin;
        makes_a_key(admin).await;
        for form in [json!({}), json!({ "keys": false })] {
            let done = admin.post("/api/logout/others", form).await;
            assert_eq!(done.status, 204, "{}", done.text);
            assert!(has_a_key(admin).await);
        }
        let done = admin
            .post("/api/logout/others", json!({ "keys": true }))
            .await;
        assert_eq!(done.status, 204, "{}", done.text);
        assert!(!has_a_key(admin).await);
        // This device goes on, and a new key needs no more than the first one.
        makes_a_key(admin).await;
    }
}

#[tokio::test]
async fn keys_for_shortcuts_end_with_google() {
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    place.link(&eva, "7", "eva@example.com").await;
    makes_a_key(&eva).await;
    let proof = json!({ "password": PASSWORD });
    let away = eva.post("/api/google/unlink", proof).await;
    assert_eq!(away.status, 204, "{}", away.text);
    assert!(!has_a_key(&eva).await);

    // Another person's: a new address instead of a used one, none, and the command.
    let again = async |place: &Place| {
        let entered = place.world.log_in("eva", PASSWORD).await;
        keeps(&place.world.visitor(), &entered)
    };
    place.link(&eva, "7", "eva@example.com").await;
    for email in [json!("eva.nova@example.com"), Value::Null] {
        makes_a_key(&again(&place).await).await;
        let written = place.invite(2, email).await;
        assert_eq!(written.status, 204, "{}", written.text);
        assert!(!has_a_key(&again(&place).await).await);
    }
    makes_a_key(&again(&place).await).await;
    let (is_good, text) = place.command(&["google", "eva", "eva@example.com"], "password");
    assert!(is_good && text.contains("Zkratky"), "{text}");
    assert!(!has_a_key(&again(&place).await).await);
}

// ── only Google ────────────────────────────────────────────────────────────

#[tokio::test]
async fn without_passwords_every_old_way_is_shut() {
    let place = Place::only().await;
    let visitor = place.world.visitor();
    let inside = place.admin.get("/api/session").await.ok();
    assert_eq!(inside["google"], "only");
    let outside = visitor.get("/api/session").await.ok();
    assert_eq!(outside, json!({ "state": "login", "google": "only" }));

    let before = place.admin.get("/api/users").await.text;
    let password = json!({ "password": PASSWORD });
    let login = json!({ "name": "sprava", "password": PASSWORD });
    let setup = json!({ "code": "x", "name": "x", "password": PASSWORD });
    let change = json!({ "old": PASSWORD, "new": "modra lampa 1" });
    let account = json!({ "name": "x", "password": PASSWORD, "role": "user" });
    let reset = json!({ "password": "modra lampa 1", "proof": password });
    assert_eq!(visitor.post("/api/login", login).await.status, 409);
    assert_eq!(visitor.post("/api/setup", setup).await.status, 409);
    let admin = &place.admin;
    assert_eq!(admin.put("/api/password", change).await.status, 409);
    assert_eq!(admin.post("/api/users", account).await.status, 422);
    assert_eq!(admin.put("/api/users/1/password", reset).await.status, 409);
    let link = ask(admin, HOST, "/api/google/link", password.clone()).await;
    assert_eq!(link.status, 409);
    let unlink = admin.post("/api/google/unlink", password.clone()).await;
    assert_eq!(unlink.status, 409);
    assert!(unlink.message().contains("Google"), "{}", unlink.text);
    // The second step is there, but no password proves anything.
    for path in ["", "/recovery", "/off"] {
        let path = format!("/api/second-step{path}");
        let answer = admin.post(&path, password.clone()).await;
        assert_eq!(answer.json()["code"], "proof_needed", "{path}");
    }
    assert_eq!(admin.get("/api/users").await.text, before);
    let entered = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(entered.status, 204, "{}", entered.text);
}

#[tokio::test]
async fn without_passwords_an_administrator_proves_it_by_google() {
    let place = Place::only().await;
    let add = |name: &str, role: &str| {
        let form = json!({
            "name": name, "role": role, "email": format!("{name}@example.com"), "proof": {},
        });
        place.admin.post("/api/users", form)
    };
    // The password is worth nothing.
    let refused = place.invite(1, json!("x@example.com")).await;
    assert!(refused.message().contains("příkazem"), "{}", refused.text);
    assert_eq!(add("eva", "user").await.json()["code"], "proof_needed");
    let block = json!({ "revision": 1, "role": "admin", "blocked": true });
    let second = "INSERT INTO user (name, name_key, password, role, created) \
                  VALUES ('druha', 'druha', 'x', 'admin', 0)";
    let database = rusqlite::Connection::open(place.world.database()).expect("the database");
    database.execute(second, []).expect("another administrator");
    let bare = place.admin.put("/api/users/2", block).await;
    assert_eq!(bare.json()["code"], "proof_needed", "{}", bare.text);
    database
        .execute("DELETE FROM user WHERE id = 2", [])
        .expect("none again");

    let foreign = place.proves("2", json!({})).await;
    assert_eq!(foreign.status, 422, "{}", foreign.text);
    // Google says when: an old login is no proof.
    let now = Timestamp::now().as_second();
    let old = place.proves("1", json!({ "auth_time": now - 3600 })).await;
    assert!(old.message().contains("Odhlas se"), "{}", old.text);
    assert_eq!(add("eva", "user").await.json()["code"], "proof_needed");
    let fresh = place.proves("1", json!({ "auth_time": now })).await;
    assert_eq!(fresh.ok(), json!({ "done": "proof" }));
    let left = place.admin.get("/api/google").await.ok()["proved"].clone();
    assert!((1..=300).contains(&left.as_i64().expect("seconds")));

    let eva = add("eva", "user").await.ok();
    assert_eq!(eva["name"], "eva");
    let bare = json!({ "name": "jan", "role": "user", "proof": {} });
    assert_eq!(place.admin.post("/api/users", bare).await.status, 422);
    let entered = place.log_in_as("7", "eva@example.com", json!({})).await;
    assert_eq!(entered.status, 204, "{}", entered.text);
    // It holds in that session only.
    let elsewhere = place.log_in_as("1", "sprava@example.com", json!({})).await;
    let elsewhere = keeps(&place.world.visitor(), &elsewhere);
    let form = json!({ "email": "z@example.com", "proof": {} });
    let other = elsewhere.put("/api/users/2/google", form).await;
    assert_eq!(other.json()["code"], "proof_needed");
    // Passwords that nobody has do not come back with the passwords.
    let mut place = place;
    let settings = place.google.settings(false);
    place.world.restart_with(settings).await;
    assert_eq!(place.world.log_in("eva", "").await.status, 422);
    assert_eq!(place.world.log_in("eva", PASSWORD).await.status, 422);
    assert_eq!(place.world.log_in("sprava", PASSWORD).await.status, 204);
}

/// The same as with passwords alone, for what only Google has.
#[tokio::test]
async fn who_is_no_administrator_any_more_writes_no_addresses() {
    let proof = json!({ "password": PASSWORD });
    let second = json!({ "name": "druha", "password": PASSWORD, "role": "admin", "proof": proof });
    let place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    place.admin.post("/api/users", second).await.ok();
    let entered = place.world.log_in("druha", PASSWORD).await;
    let other = place.world.visitor().logged_in(&entered);
    place.invite(2, json!("eva@example.com")).await;
    let write = |email: Value| {
        let form = json!({ "email": email, "proof": proof });
        ("PUT", "/api/users/2/google", form)
    };
    let requests = [write(json!("jina@example.com")), write(Value::Null)];
    come_too_late(&place.world, &place.admin, &other, &requests).await;

    // Without passwords.
    let place = Place::only().await;
    assert!(place.proves("1", json!({})).await.status < 300);
    let new = |name: &str, role: &str| json!({ "name": name, "role": role, "email": format!("{name}@example.com"), "proof": {} });
    for (name, role) in [("eva", "user"), ("druha", "admin")] {
        place.admin.post("/api/users", new(name, role)).await.ok();
    }
    let entered = place.log_in_as("3", "druha@example.com", json!({})).await;
    let other = keeps(&place.world.visitor(), &entered);
    let block = json!({ "revision": 1, "role": "user", "blocked": true, "proof": {} });
    let requests = [
        ("POST", "/api/users", new("petr", "user")),
        ("POST", "/api/users", new("petr", "admin")),
        ("PUT", "/api/users/2", block),
        write(json!("jina@example.com")),
        write(Value::Null),
    ];
    come_too_late(&place.world, &place.admin, &other, &requests).await;
}

#[tokio::test]
async fn a_second_step_from_before_is_asked_for_a_proof_not_for_a_login() {
    let mut place = Place::new().await;
    place.link(&place.admin, "1", "sprava@example.com").await;
    let (secret, _) = turn_on(&place.world, &place.admin).await;
    place.world.user(&place.admin, "eva").await;
    place.without_passwords().await;
    place.proves("1", json!({})).await.ok();
    let write = async |proof: Value| {
        let form = json!({ "email": "eva@example.com", "proof": proof });
        place.admin.put("/api/users/2/google", form).await
    };
    assert_eq!(write(json!({})).await.json()["code"], "code_needed");
    let code = json!({ "code": code_of(&secret, 0) });
    assert_eq!(write(code).await.status, 204);
}

/// On in the mode without passwords. Returns the secret and the recovery codes.
async fn turns_on_by_google(place: &Place) -> (String, Vec<String>) {
    place.proves("1", json!({})).await.ok();
    let started = place.admin.post("/api/second-step", json!({})).await.ok();
    let secret = started["secret"].as_str().expect("a secret").to_owned();
    let code = json!({ "code": code_of(&secret, 0) });
    let done = place.admin.post("/api/second-step/confirm", code).await;
    let codes = serde_json::from_value(done.ok()["recovery"].clone()).expect("codes");
    (secret, codes)
}

#[tokio::test]
async fn without_passwords_the_second_step_wants_google_and_a_code() {
    let place = Place::only().await;
    let step = "/api/second-step";
    let refused = place.admin.post(step, json!({})).await;
    assert_eq!(refused.json()["code"], "proof_needed");
    place.proves("1", json!({})).await.ok();
    let started = place.admin.post(step, json!({})).await.ok();
    let secret = started["secret"].as_str().expect("a secret");
    let wrong = json!({ "code": wrong_code(secret) });
    let wrong = place.admin.post("/api/second-step/confirm", wrong).await;
    assert_eq!(wrong.json()["code"], "wrong_code");
    let state = async |place: &Place| place.admin.get(step).await.ok()["state"].clone();
    assert_eq!(state(&place).await, "started");
    let (secret, first) = turns_on_by_google(&place).await;
    assert_eq!((state(&place).await, first.len()), (json!("on"), 8));

    // Google opens the account without it.
    let elsewhere = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(elsewhere.status, 204, "{}", elsewhere.text);
    let elsewhere = keeps(&place.world.visitor(), &elsewhere);

    let used = json!({ "code": code_of(&secret, 0) });
    let good = |place: &Place| {
        time_passes(&place.world);
        json!({ "code": code_of(&secret, 0) })
    };
    for path in ["/api/second-step/recovery", "/api/second-step/off"] {
        // Neither of the two alone, nor a code for the second time.
        let half = place.admin.post(path, json!({})).await;
        assert_eq!(half.json()["code"], "code_needed", "{path}");
        let again = place.admin.post(path, used.clone()).await;
        assert_eq!(again.json()["code"], "wrong_code", "{path}");
        let half = elsewhere.post(path, json!({ "code": first[0] })).await;
        assert_eq!(half.json()["code"], "proof_needed", "{path}");
    }
    let renewed = place.admin.post("/api/second-step/recovery", good(&place));
    let renewed = renewed.await.ok()["recovery"].clone();
    // The same for who may in.
    let write = async |proof: Value| {
        let form = json!({ "name": "eva", "role": "user", "email": "eva@example.com",
            "proof": proof });
        place.admin.post("/api/users", form).await
    };
    assert_eq!(write(json!({})).await.json()["code"], "code_needed");
    write(good(&place)).await.ok();

    let off = "/api/second-step/off";
    let old = place.admin.post(off, json!({ "code": first[0] })).await;
    assert_eq!(old.json()["code"], "wrong_code", "{}", old.text);
    let done = place.admin.post(off, json!({ "code": renewed[0] })).await;
    assert_eq!(done.status, 204, "{}", done.text);
    assert_eq!(state(&place).await, "off");
}

#[tokio::test]
async fn without_passwords_guesses_of_codes_are_slowed_down() {
    let place = Place::only().await;
    let (secret, _) = turns_on_by_google(&place).await;
    let mut statuses = Vec::new();
    for _ in 0..12 {
        // Going to Google again brings no new guesses.
        place.proves("1", json!({})).await.ok();
        let guess = json!({ "code": wrong_code(&secret) });
        let answer = place.admin.post("/api/second-step/off", guess).await;
        statuses.push(answer.status);
    }
    assert_eq!(statuses[0], 422);
    assert_eq!(statuses.last(), Some(&429), "{statuses:?}");
}

#[tokio::test]
async fn whoever_lost_the_second_step_gets_in_again_without_passwords() {
    for way in ["command", "administrator"] {
        let place = Place::only().await;
        let (secret, _) = turns_on_by_google(&place).await;
        time_passes(&place.world);
        let second = json!({ "name": "druha", "role": "admin", "email": "druha@example.com",
            "proof": { "code": code_of(&secret, 0) } });
        place.admin.post("/api/users", second).await.ok();
        let entered = place.log_in_as("2", "druha@example.com", json!({})).await;
        let second = keeps(&place.world.visitor(), &entered);
        if way == "command" {
            let arguments = &["google", "sprava", "sprava@example.com"];
            assert!(place.command(arguments, "google").0);
        } else {
            let (user, departure) = departs(&second, "/api/google/prove", json!({})).await;
            let mail = "druha@example.com";
            let code = place.google.chosen(&departure, "2", mail, json!({}));
            returns(&user, &departure["state"], &code).await.ok();
            let form = json!({ "email": "sprava@example.com", "proof": {} });
            let written = second.put("/api/users/1/google", form).await;
            assert_eq!(written.status, 204, "{}", written.text);
        }
        let again = place.log_in_as("1", "sprava@example.com", json!({})).await;
        let again = keeps(&place.world.visitor(), &again);
        let step = again.get("/api/second-step").await.ok();
        assert_eq!(step["state"], "off", "{way}");
    }
    // Where the password goes on, it must not lose its second step so.
    let place = Place::new().await;
    let eva = place.world.user(&place.admin, "eva").await;
    turn_on(&place.world, &eva).await;
    place.invite(2, json!("eva@example.com")).await;
    let entered = place.world.log_in("eva", PASSWORD).await;
    assert_eq!(entered.json()["code"], "code_needed", "{}", entered.text);
}

#[tokio::test]
async fn the_last_administrator_that_google_lets_in_stays() {
    let place = Place::only().await;
    place.proves("1", json!({})).await.ok();
    let second = json!({
        "name": "druha", "role": "admin", "email": "druha@example.com", "proof": {},
    });
    place.admin.post("/api/users", second).await.ok();
    let entered = place.log_in_as("2", "druha@example.com", json!({})).await;
    let second = keeps(&place.world.visitor(), &entered);
    // Each may take the other one away, but not both.
    let away = json!({ "email": null, "proof": {} });
    let removed = place.admin.put("/api/users/2/google", away.clone()).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert_eq!(second.get("/api/profile").await.status, 401);
    // One that is only invited does not count, the address may be mistyped.
    let invited = json!({ "email": "druha@example.com", "proof": {} });
    let invited = place.admin.put("/api/users/2/google", invited).await;
    assert_eq!(invited.status, 204, "{}", invited.text);
    // The first one is the last now.
    let demote = json!({ "revision": 1, "role": "user", "blocked": false });
    let refused = place.admin.put("/api/users/1", demote).await;
    assert!(
        refused.message().contains("poslední správce"),
        "{}",
        refused.text
    );
}

#[tokio::test]
async fn the_first_administrator_needs_the_code_from_the_log() {
    let google = FakeGoogle::start().await;
    let world = World::empty(google.settings(true)).await;
    let visitor = world.visitor();
    let state = visitor.get("/api/session").await.ok();
    assert_eq!(state, json!({ "state": "setup", "google": "only" }));
    let path = "/api/setup/google";
    let wrong = ask(&visitor, HOST, path, json!({ "code": "x", "name": "eva" })).await;
    assert_eq!((wrong.status, wrong.cookies().as_str()), (422, ""));
    // Nobody gets in without it.
    let (early, departure) = departs(&visitor, "/api/login/google", json!({})).await;
    let code = google.chosen(&departure, "9", "cizi@example.com", json!({}));
    let refused = returns(&early, &departure["state"], &code).await;
    assert!(refused.message().starts_with(STRANGER));

    // The right code does not make an account with a password.
    let old = json!({ "code": world.setup_code, "name": "eva", "password": PASSWORD });
    assert_eq!(visitor.post("/api/setup", old).await.status, 409);
    assert_eq!(visitor.get("/api/session").await.ok()["state"], "setup");

    let form = json!({ "code": world.setup_code, "name": " Eva " });
    let (phone, departure) = departs(&visitor, path, form.clone()).await;
    let code = google.chosen(&departure, "7", "eva@example.com", json!({}));
    let made = returns(&phone, &departure["state"], &code).await;
    assert_eq!(made.status, 204, "{}", made.text);
    let phone = keeps(&phone, &made);
    let who = phone.get("/api/session").await.ok();
    assert_eq!(
        (&who["user"]["name"], &who["user"]["role"]),
        (&json!("Eva"), &json!("admin"))
    );
    assert_eq!(visitor.get("/api/session").await.ok()["state"], "login");
    assert_eq!(ask(&visitor, HOST, path, form).await.status, 409);
}

#[tokio::test]
async fn commands_say_who_may_in_and_let_somebody_in_again() {
    let mut place = Place::new().await;
    place.world.user(&place.admin, "eva").await;
    let settings = place.google.settings(true);
    place.world.restart_with(settings).await;
    // Nobody could log in: the page says so.
    let state = place.world.visitor().get("/api/session").await.ok();
    assert_eq!(state["stuck"], true);

    let run = |arguments: &[&str], login: &str| place.command(arguments, login);
    let (is_good, list) = run(&["google"], "google");
    assert!(is_good && list.contains("sprava") && list.contains("eva"));
    assert!(list.contains("žádný správce"), "{list}");
    for wrong in [
        &["google", "nikdo", "x@example.com"] as &[_],
        &["google", "sprava", "neni to ono"],
        &["google", "sprava"],
        &["reset-password", "sprava"],
    ] {
        let (is_good, text) = run(wrong, "google");
        assert!(!is_good, "{text}");
    }
    let (is_good, text) = run(&["google", "sprava", "Sprava@Example.com"], "google");
    assert!(is_good && text.contains("sprava@example.com"), "{text}");
    // Only who has got in by it surely can.
    let state = place.world.visitor().get("/api/session").await.ok();
    assert_eq!(state["stuck"], true);
    let entered = place.log_in_as("1", "sprava@example.com", json!({})).await;
    assert_eq!(entered.status, 204, "{}", entered.text);
    let state = place.world.visitor().get("/api/session").await.ok();
    assert_eq!(state.get("stuck"), None);
    let (_, list) = run(&["google"], "google");
    assert!(!list.contains("žádný správce"), "{list}");
    // Written again, who logged in by the old one is out.
    let (is_good, _) = run(&["google", "sprava", "nova@example.com"], "google");
    assert!(is_good && !place.is_in(&entered).await);
}

// ── addresses, cookies, what is not told ───────────────────────────────────

#[tokio::test]
async fn it_comes_back_to_the_host_that_was_asked() {
    let google = FakeGoogle::start().await;
    let hosts = ["food.example.com", "food.example.com:8444"];
    let settings = google.settings(true);
    let world = World::empty(|config| {
        settings(config);
        config.public_hosts = hosts.map(str::to_owned).to_vec();
    })
    .await;
    let path = "/api/login/google";
    for host in hosts {
        let answer = ask(&world.visitor(), host, path, json!({})).await;
        let address = answer.json()["address"].as_str().expect("one").to_owned();
        let back = format!("https://{host}/google");
        assert_eq!(query(&address)["redirect_uri"], back);
        assert!(!address.contains(CLIENT_SECRET));
        let cookie = answer.headers["set-cookie"].to_str().expect("a text");
        assert!(cookie.starts_with("__Host-food_google="), "{cookie}");
        for part in [
            "Path=/",
            "HttpOnly",
            "SameSite=Lax",
            "Secure",
            "Max-Age=900",
        ] {
            assert!(cookie.contains(&format!("; {part}")), "{cookie}");
        }
    }
    let foreign = ask(&world.visitor(), "evil.example.com", path, json!({})).await;
    assert_eq!(foreign.status, 421);

    // The page where Google sends them is the app and does nothing.
    let page = |host: &str| {
        Request::get("/google?state=x&code=y")
            .header(header::HOST, host)
            .body(Body::empty())
            .expect("a request")
    };
    let answer = world.visitor().send(page(hosts[0])).await;
    assert_eq!(answer.status, 200);
    assert!(answer.text.contains("/js/main.js"));
    assert_eq!(answer.headers["cache-control"], "no-store");
    assert_eq!(answer.headers["referrer-policy"], "no-referrer");
    assert_eq!(answer.cookies(), "");
    let worker = Request::get("/sw.js").header(header::HOST, hosts[0]);
    let worker = worker.body(Body::empty()).expect("a request");
    let worker = world.visitor().send(worker).await;
    assert!(!worker.text.contains("\"/google\""));
}

#[tokio::test]
async fn without_the_settings_nothing_changes() {
    let (world, admin) = World::new().await;
    let visitor = world.visitor();
    assert_eq!(
        visitor.get("/api/session").await.ok(),
        json!({ "state": "login" })
    );
    assert_eq!(admin.get("/api/session").await.ok().get("google"), None);
    for path in ["/api/login/google", "/api/setup/google"] {
        let answer = ask(&visitor, HOST, path, json!({ "code": "x", "name": "x" })).await;
        assert_eq!(answer.status, 409, "{path}");
    }
    let answer = returns(&visitor, "x", "y").await;
    assert_eq!(answer.status, 409);
}

#[tokio::test]
async fn an_export_says_nothing_of_it() {
    let place = Place::new().await;
    place
        .link(&place.admin, "10769", "sprava@example.com")
        .await;
    let export = "/api/export/json?from=2026-03-01&to=2026-03-02";
    let export = place.admin.get(export).await;
    assert_eq!(export.status, 200, "{}", export.text);
    let list = place.admin.get("/api/users").await.text;
    let session = place.admin.get("/api/session").await.text;
    assert!(!export.text.contains("sprava@example.com"));
    for text in [export.text, list, session] {
        assert!(!text.contains("10769"), "{text}");
    }
}
