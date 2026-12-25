//! One running app for a test, with a fake Claude API behind it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use food::Service;
use food::config::{Analysis, Config, Products};
use http_body_util::{BodyExt, Full};
use jiff::tz::TimeZone;
use rusqlite::Connection;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use tower::ServiceExt;

use crate::products::FakeProducts;

pub const PASSWORD: &str = "zkusebni heslo";
pub const API_KEY: &str = "test-key-for-the-fake-api";

// ── the fake API ───────────────────────────────────────────────────────────

/// What the fake API answers.
#[derive(Clone)]
pub enum Reply {
    /// This JSON as the text of a finished message.
    Json(Value),
    /// A message that stopped for another reason, with a partial text.
    Stop(&'static str),
    Status(u16),
    /// Sends the request to the same address again.
    Redirect,
    /// Status 400 with this explanation.
    BadRequest(&'static str),
    /// Something that is no message at all.
    Garbage,
    /// Never answers.
    Silence,
    /// First a declined part, then the JSON from another model.
    Fallback(Value),
}

pub struct Fake {
    reply: Mutex<Reply>,
    /// Which model answers, and with how many tokens there and back.
    work: Mutex<(&'static str, u32, u32)>,
    requests: Mutex<Vec<(HeaderMap, Value)>>,
    /// Requests take a permit before they are answered.
    gate: Semaphore,
}

/// How long tests wait for something, and how often they look.
const PATIENCE: Duration = Duration::from_secs(20);
const PAUSE: Duration = Duration::from_millis(5);
/// More answers than any test needs.
const OPEN: usize = 10_000;

impl Fake {
    pub fn set(&self, reply: Reply) {
        *self.reply.lock().expect("reply") = reply;
    }

    pub fn work(&self, model: &'static str, input: u32, output: u32) {
        *self.work.lock().expect("work") = (model, input, output);
    }

    pub fn requests(&self) -> Vec<(HeaderMap, Value)> {
        self.requests.lock().expect("requests").clone()
    }

    /// From now on requests wait until `open`.
    pub fn close(&self) {
        self.gate.forget_permits(OPEN);
    }

    pub fn open(&self) {
        self.gate.add_permits(OPEN);
    }

    /// Waits until that many requests came in all.
    pub async fn received(&self, count: usize) {
        let wait = async {
            while self.requests().len() < count {
                sleep(PAUSE).await;
            }
        };
        timeout(PATIENCE, wait).await.expect("the requests");
    }
}

async fn answer(State(fake): State<Arc<Fake>>, headers: HeaderMap, body: String) -> Response {
    let request: Value = serde_json::from_str(&body).expect("a JSON request");
    let schema = request["output_config"]["format"]["schema"].to_string();
    let wants_flags = schema.contains("\"flags\"");
    fake.requests
        .lock()
        .expect("requests")
        .push((headers, request));
    fake.gate.acquire().await.expect("open").forget();
    let reply = fake.reply.lock().expect("reply").clone();
    let (model, input, output) = *fake.work.lock().expect("work");
    let message = |stop: &str, content: Value| {
        axum::Json(json!({
            "id": "msg_test", "type": "message", "role": "assistant", "model": model,
            "content": content, "stop_reason": stop, "stop_sequence": null,
            "usage": { "input_tokens": input, "output_tokens": output },
        }))
        .into_response()
    };
    let text = |text: String| json!({ "type": "text", "text": text });
    let error = |status: u16, message: &str| {
        let status = StatusCode::from_u16(status).expect("a status");
        let error = json!({ "type": "api_error", "message": message });
        let body = json!({ "type": "error", "error": error });
        (status, axum::Json(body)).into_response()
    };
    match reply {
        Reply::Json(json) => message(
            "end_turn",
            json!([{ "type": "thinking", "thinking": "", "signature": "x" }, text(obeying(json, wants_flags).to_string())]),
        ),
        Reply::Stop(reason) => message(reason, json!([text("{\"title\":".to_owned())])),
        Reply::Fallback(json) => message(
            "end_turn",
            json!([
                text("{\"title\":".to_owned()),
                { "type": "fallback", "from": { "model": "a" }, "to": { "model": "b" },
                  "trigger": { "type": "refusal", "category": null } },
                text(json.to_string()),
            ]),
        ),
        Reply::Status(status) => error(status, "no"),
        Reply::Redirect => axum::response::Redirect::temporary("/v1/messages").into_response(),
        Reply::BadRequest(message) => error(400, message),
        Reply::Garbage => "<html>proxy</html>".into_response(),
        Reply::Silence => std::future::pending().await,
    }
}

/// The answer as the schema wants it: flags only when it has them.
fn obeying(mut answer: Value, wants_flags: bool) -> Value {
    if !wants_flags {
        if let Some(meal) = answer.as_object_mut() {
            meal.remove("flags");
        }
        let dishes = answer.get_mut("dishes").and_then(Value::as_array_mut);
        for dish in dishes.into_iter().flatten() {
            dish.as_object_mut().and_then(|dish| dish.remove("flags"));
        }
    }
    answer
}

async fn start_fake() -> (Arc<Fake>, String) {
    let fake = Arc::new(Fake {
        reply: Mutex::new(Reply::Json(soup())),
        work: Mutex::new(("fake", 1, 1)),
        requests: Mutex::default(),
        gate: Semaphore::new(OPEN),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    let router = Router::new()
        .route("/v1/messages", post(answer))
        .layer(axum::extract::DefaultBodyLimit::max(4 * 1024 * 1024))
        .with_state(fake.clone());
    tokio::spawn(async move { axum_serve(listener, router).await });
    (fake, format!("http://{address}"))
}

/// The server of the app serves the fake APIs as well.
pub async fn axum_serve(listener: TcpListener, router: Router) {
    let limits = food::server::Limits {
        request: Duration::from_secs(60),
        ..food::server::Limits::default()
    };
    food::server::serve(listener, router, limits, std::future::pending()).await;
}

// ── the app ────────────────────────────────────────────────────────────────

pub struct World {
    pub fake: Arc<Fake>,
    pub products: Arc<FakeProducts>,
    config: Config,
    router: Router,
    pub setup_code: Option<String>,
    background: JoinHandle<()>,
    stop: Option<oneshot::Sender<()>>,
    directory: PathBuf,
}

impl World {
    /// An app without any account.
    pub async fn empty(change: impl FnOnce(&mut Config)) -> Self {
        Self::over(|_| {}, change).await
    }

    /// An app over what `prepare` puts in the place of its database.
    pub async fn over(
        prepare: impl FnOnce(&std::path::Path),
        change: impl FnOnce(&mut Config),
    ) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("food-test-{}-{count}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let (fake, url) = start_fake().await;
        let products = FakeProducts::start().await;
        let mut config = Config {
            listen: ([127, 0, 0, 1], 0).into(),
            database: directory.join("food.sqlite"),
            time_zone: TimeZone::UTC,
            public_hosts: Vec::new(),
            analysis: Some(Analysis {
                api_key: API_KEY.to_owned(),
                model: "claude-haiku-5-5".to_owned(),
                precise_model: "claude-sonnet-5-6".to_owned(),
                base_url: Some(url),
                timeout: Duration::from_secs(30),
            }),
            daily_analyses: 30,
            products: Some(Products {
                base_url: products.url.clone(),
                search_url: products.url.clone(),
                timeout: Duration::from_secs(30),
            }),
            shortcut_wait: Duration::from_secs(20),
            google: None,
        };
        change(&mut config);
        prepare(&config.database);
        let (router, setup_code, background, stop) = start(&config);
        Self {
            fake,
            products,
            config,
            router,
            setup_code,
            background,
            stop: Some(stop),
            directory,
        }
    }

    /// An app with the administrator `sprava`.
    pub async fn new() -> (Self, User) {
        Self::with(|_| {}).await
    }

    pub async fn with(change: impl FnOnce(&mut Config)) -> (Self, User) {
        let world = Self::empty(change).await;
        let code = world.setup_code.clone().expect("a setup code");
        let answer = world
            .visitor()
            .post(
                "/api/setup",
                json!({ "code": code, "name": "sprava", "password": PASSWORD }),
            )
            .await;
        assert_eq!(answer.status, 204, "{}", answer.text);
        let admin = world.visitor().logged_in(&answer);
        (world, admin)
    }

    /// The same with other settings.
    pub async fn restart_with(&mut self, change: impl FnOnce(&mut Config)) {
        change(&mut self.config);
        self.restart().await;
    }

    /// The process dies and a new one starts over the same database.
    pub async fn restart(&mut self) {
        self.background.abort();
        let _ = (&mut self.background).await;
        let stop;
        (self.router, self.setup_code, self.background, stop) = start(&self.config);
        self.stop = Some(stop);
    }

    /// Restarts the app under this public host.
    pub async fn move_to(&mut self, host: &str) {
        self.config.public_hosts = vec![host.to_owned()];
        self.restart().await;
    }

    /// Stops the background work in order, as the server does.
    pub async fn stop(&mut self) {
        self.stop = None;
        let end = timeout(PATIENCE, &mut self.background).await;
        end.expect("an end").expect("no panic");
    }

    pub fn database(&self) -> &std::path::Path {
        &self.config.database
    }

    /// Serves the app on a real port.
    pub async fn listen(&self, limits: food::server::Limits) -> std::net::SocketAddr {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        listener.set_nonblocking(true).expect("a listener");
        let router = self.router.clone();
        // On a thread of its own, as in the world: with the test on one thread
        // nobody would read while it makes an answer for somebody else, and on
        // a slow computer that looks like a reader who has stopped.
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            runtime.block_on(async {
                let listener = TcpListener::from_std(listener).expect("a listener");
                let never = std::future::pending();
                food::server::serve(listener, router, limits, never).await
            })
        });
        address
    }

    /// Another program that has the database locked for writing.
    pub fn locked(&self) -> Connection {
        let other = Connection::open(self.database()).expect("the database");
        other.execute_batch("BEGIN IMMEDIATE").expect("a lock");
        other
    }

    /// A browser that is not logged in.
    pub fn visitor(&self) -> User {
        User {
            router: self.router.clone(),
            cookies: String::new(),
        }
    }

    /// The same browser after a restart of the app.
    pub fn again(&self, user: &User) -> User {
        User {
            router: self.router.clone(),
            cookies: user.cookies.clone(),
        }
    }

    pub async fn log_in(&self, name: &str, password: &str) -> Answer {
        self.visitor().log_in(name, password).await
    }

    /// Makes an account and logs in to it.
    pub async fn user(&self, admin: &User, name: &str) -> User {
        let new = json!({ "name": name, "password": PASSWORD, "role": "user" });
        admin.post("/api/users", new).await.ok();
        let answer = self.log_in(name, PASSWORD).await;
        assert_eq!(answer.status, 204, "{}", answer.text);
        self.visitor().logged_in(&answer)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.background.abort();
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

type Running = (Router, Option<String>, JoinHandle<()>, oneshot::Sender<()>);

fn start(config: &Config) -> Running {
    let service = Service::new(config.clone()).expect("a working app");
    let (stop, stopped) = oneshot::channel();
    let background = tokio::spawn(service.background.run(async {
        // An error means that `stop` was dropped.
        let _ = stopped.await;
    }));
    (service.router, service.setup_code, background, stop)
}

// ── a browser ──────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct User {
    router: Router,
    pub cookies: String,
}

pub struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub bytes: Vec<u8>,
    pub text: String,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }

    /// The JSON of an answer that must be a success.
    pub fn ok(self) -> Value {
        assert_eq!(self.status, 200, "{}", self.text);
        self.json()
    }

    pub fn message(&self) -> String {
        self.json()["message"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    pub fn cookies(&self) -> String {
        let cookies = self.headers.get_all(header::SET_COOKIE).iter();
        let pairs = cookies.filter_map(|cookie| cookie.to_str().ok()?.split(';').next());
        pairs.collect::<Vec<_>>().join("; ")
    }
}

impl User {
    pub fn logged_in(mut self, answer: &Answer) -> Self {
        self.cookies = answer.cookies();
        self
    }

    pub async fn send(&self, request: Request<Body>) -> Answer {
        let answer = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("an answer");
        let (parts, body) = answer.into_parts();
        let bytes = body
            .collect()
            .await
            .expect("a whole body")
            .to_bytes()
            .to_vec();
        Answer {
            status: parts.status.as_u16(),
            headers: parts.headers,
            text: String::from_utf8_lossy(&bytes).into_owned(),
            bytes,
        }
    }

    pub async fn call(&self, method: &str, path: &str, body: Value) -> Answer {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookies)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("a request");
        self.send(request).await
    }

    /// A request as browsers send it when there is no body.
    pub fn bare(&self, method: &str, path: &str) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookies)
            .body(Body::empty())
            .expect("a request")
    }

    /// Sends a request during whose way the database `changes`: the server has
    /// let it in already and is just reading what is wanted.
    pub async fn overtaken(
        &self,
        (method, path): (&str, &str),
        body: &Value,
        database: Connection,
        changes: &'static str,
    ) -> Answer {
        let body = Full::new(Bytes::from(body.to_string())).map_frame(move |frame| {
            database.execute_batch(changes).expect("a change");
            frame
        });
        let mut request = self.bare(method, path);
        let json = HeaderValue::from_static("application/json");
        request.headers_mut().insert(header::CONTENT_TYPE, json);
        *request.body_mut() = Body::new(body);
        self.send(request).await
    }

    pub async fn get(&self, path: &str) -> Answer {
        self.call("GET", path, Value::Null).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Answer {
        self.call("POST", path, body).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Answer {
        self.call("PUT", path, body).await
    }

    pub async fn delete(&self, path: &str) -> Answer {
        self.send(self.bare("DELETE", path)).await
    }

    pub async fn log_in(&self, name: &str, password: &str) -> Answer {
        let form = json!({ "name": name, "password": password });
        self.post("/api/login", form).await
    }

    /// Sends a note, perhaps with a photo, to be estimated.
    pub async fn upload(&self, path: &str, meta: &Value, photo: Option<(&[u8], &[u8])>) -> Answer {
        let meta = meta.to_string();
        let (small, large) = photo.unwrap_or_default();
        let uri = format!("{path}?meta={}&thumb={}", meta.len(), small.len());
        let body = [meta.as_bytes(), small, large].concat();
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::COOKIE, &self.cookies)
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .expect("a request");
        self.send(request).await
    }

    /// Sends a note about something eaten.
    pub async fn eat(&self, key: &str, note: &str) -> Value {
        let meta = json!({ "key": key, "note": note });
        self.upload("/api/entries/analyse", &meta, None).await.ok()
    }

    pub async fn ask(&self, key: &str, note: &str) -> Value {
        let meta = json!({ "key": key, "note": note });
        self.upload("/api/queries", &meta, None).await.ok()
    }

    /// Waits until the estimate of an entry or a query is over.
    pub async fn finished(&self, kind: &str, id: &Value) -> Value {
        let path = format!("/api/{kind}/{id}");
        let wait = async {
            loop {
                let shown = self.get(&path).await.ok();
                let state = &shown["analysis"]["state"];
                if state == "done" || state == "failed" {
                    return shown;
                }
                sleep(PAUSE).await;
            }
        };
        timeout(PATIENCE, wait).await.expect("the estimate")
    }

    /// Turns the diet on with its usual limits.
    pub async fn start_diet(&self) {
        let profile = json!({ "diet": { "enabled": true } });
        let change = json!({ "revision": 0, "profile": profile });
        self.put("/api/profile", change).await.ok();
    }
}

// ── things to send ─────────────────────────────────────────────────────────

/// An estimate of a meal with 11 g of fat at most.
pub fn soup() -> Value {
    json!({
        "title": "Bramborová polévka",
        "items": [
            { "name": "polévka", "grams": 300, "kcal": 160, "protein": 5, "carbs": 18,
              "fat": 7, "fat_high": 11, "fiber": 3 },
        ],
        "flags": [], "confidence": "medium", "question": null, "label": null,
    })
}

pub fn dish(title: &str, fat_high: f64, flags: &[&str]) -> Value {
    let fat = fat_high / 2.0;
    json!({
        "title": title,
        "items": [
            { "name": title, "grams": 300, "kcal": 200.0 + fat * 9.0, "protein": 20, "carbs": 30,
              "fat": fat, "fat_high": fat_high, "fiber": 2 },
        ],
        "flags": flags, "tip": "bez omáčky", "typical": true,
    })
}

/// An item written by hand.
pub fn item(name: &str, grams: f64, kcal: f64, fat: f64) -> Value {
    json!({
        "name": name, "grams": grams, "kcal": kcal, "protein": 1, "carbs": 1, "fat": fat,
        "fiber": 0,
    })
}

/// A JPEG by its structure, with this Exif text and as many bytes of data.
pub fn jpeg(exif: &str, data: usize) -> Vec<u8> {
    let segment = |marker: u8, content: &[u8]| {
        let length = u16::try_from(content.len() + 2).expect("a short segment");
        [&[0xff, marker], &length.to_be_bytes()[..], content].concat()
    };
    [
        vec![0xff, 0xd8],
        segment(0xe1, format!("Exif\0\0{exif}").as_bytes()),
        segment(0xc0, &[8, 0, 100, 0, 100, 1, 1, 0x11, 0]),
        segment(0xda, &[1, 1, 0, 0, 63, 0]),
        vec![7; data],
        vec![0xff, 0xd9],
    ]
    .concat()
}
