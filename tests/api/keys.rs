//! Taking requests back by their keys, and pages of somebody else.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use axum::body::{Body, Bytes, HttpBody};
use axum::http::{Request, header};
use hyper::body::Frame;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::world::{Answer, Reply, User, World, item, jpeg, soup};

const DAY: &str = "2026-03-01";

fn entry(key: &str) -> Value {
    json!({ "key": key, "date": DAY, "title": "Kaše", "items": [item("kaše", 100.0, 200.0, 3.0)] })
}

/// A body that comes when it is sent through the channel.
pub struct Later(Option<oneshot::Receiver<Bytes>>);

impl Later {
    pub fn new(body: oneshot::Receiver<Bytes>) -> Self {
        Self(Some(body))
    }
}

impl HttpBody for Later {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let Some(waiting) = self.0.as_mut() else {
            return Poll::Ready(None);
        };
        let bytes = ready!(Pin::new(waiting).poll(cx));
        self.0 = None;
        Poll::Ready(bytes.ok().map(|bytes| Ok(Frame::data(bytes))))
    }
}

async fn take_back(user: &User, key: &str) -> u16 {
    user.delete(&format!("/api/keys/{key}")).await.status
}

async fn eaten(user: &User) -> usize {
    let day = user.get(&format!("/api/days/{DAY}")).await.ok();
    day["entries"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn a_request_taken_back_does_nothing_when_it_comes() {
    let (world, admin) = World::new().await;
    assert_eq!(take_back(&admin, "late-0001").await, 204);
    assert_eq!(take_back(&admin, "late-0001").await, 204);
    let late = admin.post("/api/entries", entry("late-0001")).await;
    assert_eq!(
        (late.status, late.message().as_str()),
        (409, "Tohle už bylo smazané.")
    );
    let photo = jpeg("", 1000);
    for path in ["/api/entries/analyse", "/api/queries"] {
        let meta = json!({ "key": "late-0001", "note": "polévka" });
        let late = admin.upload(path, &meta, Some((&photo, &photo))).await;
        assert_eq!(late.status, 409, "{path}");
    }
    assert_eq!(eaten(&admin).await, 0);
    assert_eq!(world.fake.requests().len(), 0, "nothing is paid for");
    assert_eq!(take_back(&admin, "x").await, 422);

    // The key of somebody else is one that did not come yet.
    let eva = world.user(&admin, "eva").await;
    admin.post("/api/entries", entry("shared-01")).await.ok();
    assert_eq!(take_back(&eva, "shared-01").await, 204);
    assert_eq!(eaten(&admin).await, 1);
    assert_eq!(
        eva.post("/api/entries", entry("shared-01")).await.status,
        409
    );
    eva.post("/api/entries", entry("late-0001")).await.ok();
}

#[tokio::test]
async fn takes_back_whatever_the_request_made() {
    let (world, admin) = World::new().await;
    let source = admin.post("/api/entries", entry("source-01")).await.ok();
    let id = &source["id"];
    let copies = json!({ "key": "copies-01", "dates": [DAY, "2026-03-02"] });
    let path = format!("/api/entries/{id}/copies");
    admin.post(&path, copies.clone()).await.ok();
    assert_eq!(eaten(&admin).await, 2);
    assert_eq!(take_back(&admin, "copies-01").await, 204);
    assert_eq!(admin.post(&path, copies).await.status, 409);
    let copy = json!({ "key": "copy-0001", "date": DAY });
    admin
        .post(&format!("/api/entries/{id}/copy"), copy)
        .await
        .ok();
    assert_eq!(take_back(&admin, "copy-0001").await, 204);
    assert_eq!(eaten(&admin).await, 1, "the source stays");

    let meal = json!({ "key": "meal-0001", "entry_id": id });
    let kept = admin.post("/api/meals", meal.clone()).await.ok();
    let eating = json!({ "key": "eating-01", "date": DAY });
    let eat = format!("/api/meals/{}/eat", kept["id"]);
    admin.post(&eat, eating.clone()).await.ok();
    assert_eq!(take_back(&admin, "eating-01").await, 204);
    assert_eq!(admin.post(&eat, eating).await.status, 409);
    assert_eq!(take_back(&admin, "meal-0001").await, 204);
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));
    assert_eq!(admin.post("/api/meals", meal).await.status, 409);

    // While the analysis runs.
    world.fake.set(Reply::Json(soup()));
    world.fake.close();
    let asked = admin.ask("asked-0001", "polévka").await;
    let written = admin.eat("photo-0001", "polévka").await;
    world.fake.received(1).await;
    assert_eq!(take_back(&admin, "asked-0001").await, 204);
    assert_eq!(take_back(&admin, "photo-0001").await, 204);
    world.fake.open();
    let gone = [("queries", asked), ("entries", written)];
    for (kind, thing) in gone {
        let path = format!("/api/{kind}/{}", thing["id"]);
        assert_eq!(admin.get(&path).await.status, 404, "{kind}");
    }
}

#[tokio::test]
async fn a_mark_can_be_taken_back() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let meal = admin.post("/api/entries", entry("meal-0001")).await.ok();
    let other = admin.post("/api/entries", entry("meal-0002")).await.ok();
    let path = |meal: &Value| format!("/api/entries/{}/trouble", meal["id"]);
    let trouble = async |meal: &Value| {
        let path = format!("/api/entries/{}", meal["id"]);
        admin.get(&path).await.ok()["trouble"].clone()
    };
    let mark = |key: &str, strength: u8| json!({ "key": key, "strength": strength });

    // Before it comes.
    assert_eq!(take_back(&admin, "mark-late").await, 204);
    let late = admin.post(&path(&meal), mark("mark-late", 1)).await;
    assert_eq!(late.status, 409, "{}", late.text);
    assert_eq!(trouble(&meal).await, Value::Null);

    // Repeated it is one, and only for the same meal and kind.
    let made = admin.post(&path(&meal), mark("mark-0001", 1)).await.ok();
    assert_eq!(made["strength"], 1);
    let again = admin.post(&path(&meal), mark("mark-0001", 1)).await.ok();
    assert_eq!(again, made);
    for wrong in [
        admin.post(&path(&other), mark("mark-0001", 1)).await,
        admin.post("/api/troubles", mark("mark-0001", 1)).await,
        admin.post(&path(&other), mark("meal-0001", 1)).await,
    ] {
        assert_eq!(wrong.status, 409, "{}", wrong.text);
    }
    assert_eq!(admin.post(&path(&other), mark("x", 1)).await.status, 422);
    assert_eq!(trouble(&other).await, Value::Null);

    // One that found the meal marked changes nothing, nor does its undo.
    let found = admin.post(&path(&meal), mark("mark-0002", 3)).await.ok();
    assert_eq!(found, made);
    assert_eq!(take_back(&admin, "mark-0002").await, 204);
    assert_eq!(take_back(&eva, "mark-0001").await, 204);
    assert_eq!(trouble(&meal).await, made);

    // The one that made it takes it away, also when it was changed.
    let change = json!({ "revision": 1, "strength": 2, "note": "tlak" });
    let changed = format!("/api/troubles/{}", made["id"]);
    admin.put(&changed, change).await.ok();
    assert_eq!(take_back(&admin, "mark-0001").await, 204);
    assert_eq!(trouble(&meal).await, Value::Null);
    let late = admin.post(&path(&meal), mark("mark-0001", 1)).await;
    assert_eq!(late.status, 409);
    assert_eq!(eaten(&admin).await, 2, "the meals stay");

    // With the meal goes what the key made.
    admin.post(&path(&other), mark("mark-0003", 1)).await.ok();
    admin.delete(&format!("/api/entries/{}", other["id"])).await;
    let late = admin.post(&path(&other), mark("mark-0003", 1)).await;
    assert_eq!(late.status, 409);
    let theirs = eva.post(&path(&meal), mark("mark-0004", 1)).await;
    assert_eq!(theirs.status, 404);
}

#[tokio::test]
async fn an_upload_on_the_way_can_be_taken_back() {
    let (_world, admin) = World::new().await;
    let meta = json!({ "key": "on-the-way", "note": "polévka", "date": DAY }).to_string();
    for path in ["/api/entries/analyse", "/api/queries"] {
        let (rest, body) = oneshot::channel();
        let request = Request::post(format!("{path}?meta={}&thumb=0", meta.len()))
            .header(header::COOKIE, &admin.cookies)
            .body(Body::new(Later(Some(body))))
            .expect("a request");
        let undo = async {
            // The upload has begun by now.
            tokio::task::yield_now().await;
            let status = take_back(&admin, "on-the-way").await;
            rest.send(Bytes::from(meta.clone()))
                .expect("it still waits");
            status
        };
        let (late, undone) = tokio::join!(admin.send(request), undo);
        assert_eq!((late.status, undone), (409, 204), "{path}");
    }
    assert_eq!(eaten(&admin).await, 0);
}

/// Whichever comes first, nothing stays.
#[tokio::test]
async fn undo_wins_over_a_request_at_the_same_moment() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(soup()));
    let photo = jpeg("", 1000);
    let mut answers = std::collections::BTreeSet::new();
    for round in 0..60 {
        let key = format!("race-{round:04}");
        let meta = json!({ "key": key, "note": "polévka", "date": DAY });
        let upload = async {
            for _ in 0..round % 4 {
                tokio::task::yield_now().await;
            }
            if round % 2 == 0 {
                admin.post("/api/entries", entry(&key)).await.status
            } else {
                let photo = Some((&photo[..], &photo[..]));
                admin
                    .upload("/api/entries/analyse", &meta, photo)
                    .await
                    .status
            }
        };
        let undo = async {
            for _ in 0..round / 4 % 4 {
                tokio::task::yield_now().await;
            }
            take_back(&admin, &key).await
        };
        let (made, undone) = tokio::join!(upload, undo);
        assert!([200, 409].contains(&made), "{round}: {made}");
        assert_eq!(undone, 204, "{round}");
        answers.insert(made);
        assert_eq!(eaten(&admin).await, 0, "{round}");
    }
    assert_eq!(answers.len(), 2, "both orders were tried");
}

#[tokio::test]
async fn only_so_many_keys_can_be_used_up_ahead() {
    let (_world, admin) = World::new().await;
    admin.post("/api/entries", entry("made-0001")).await.ok();
    for n in 0..200 {
        assert_eq!(take_back(&admin, &format!("ahead-{n:04}")).await, 204);
    }
    assert_eq!(take_back(&admin, "ahead-0200").await, 429);
    assert_eq!(take_back(&admin, "ahead-0000").await, 204);
    assert_eq!(
        take_back(&admin, "made-0001").await,
        204,
        "a real undo works"
    );
}

#[tokio::test]
async fn a_page_of_somebody_else_does_nothing() {
    let (_world, admin) = World::new().await;
    let id = admin.get("/api/session").await.ok()["user"]["id"].to_string();
    let send = async |user: &User, method: &str, path: &str, page: &str, body: Body| -> Answer {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &user.cookies)
            .header(header::CONTENT_TYPE, "application/json")
            .header("Food-User", page)
            .body(body)
            .expect("a request");
        user.send(request).await
    };
    let body = |key: &str| Body::from(entry(key).to_string());
    let path = "/api/entries";
    let mine = send(&admin, "POST", path, &id, body("mine-0001")).await;
    assert_eq!(mine.status, 200);
    for page in ["999", "", "x", "01"] {
        // The answer does not wait for the body.
        let (_never, body_later) = oneshot::channel();
        let never = Body::new(Later(Some(body_later)));
        let refused = send(&admin, "POST", path, page, never).await;
        assert_eq!(
            (refused.status, &refused.json()["code"]),
            (401, &json!("other_user"))
        );
        let refused = send(&admin, "POST", path, page, body("other-001")).await;
        assert_eq!(refused.status, 401);
    }
    assert_eq!(eaten(&admin).await, 1);
    let session = send(&admin, "GET", "/api/session", "999", Body::empty()).await;
    assert_eq!(session.ok()["state"], "in");
    // An expired login has no code.
    admin.post("/api/logout", Value::Null).await;
    let expired = send(&admin, "GET", "/api/meals", "999", Body::empty()).await;
    assert_eq!(
        (expired.status, &expired.json()["code"]),
        (401, &Value::Null)
    );
}
