//! More photos of one meal: one entry, one analysis.

use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};

use crate::world::{Answer, User, World, jpeg};

const PATH: &str = "/api/entries/analyse";

/// The body of an upload of these photos, each with its thumbnail, and its address.
fn upload(path: &str, meta: &Value, photos: &[Vec<u8>]) -> (String, Vec<u8>) {
    let meta = meta.to_string();
    let thumb = jpeg("GPS 50.1", 60);
    let mut body = meta.clone().into_bytes();
    let mut lengths = Vec::new();
    for photo in photos {
        lengths.extend([thumb.len().to_string(), photo.len().to_string()]);
        body.extend([thumb.as_slice(), photo].concat());
    }
    let uri = format!("{path}?meta={}&photos={}", meta.len(), lengths.join(","));
    (uri, body)
}

async fn send(user: &User, (uri, body): (String, Vec<u8>)) -> Answer {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::COOKIE, &user.cookies)
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .expect("a request");
    user.send(request).await
}

fn photos<const COUNT: usize>() -> [Vec<u8>; COUNT] {
    std::array::from_fn(|n| jpeg("GPS 50.1", 1000 * (n + 1)))
}

/// How long the images of a request to the model are, in its order.
fn images(request: &Value) -> Vec<usize> {
    let content = request["messages"][0]["content"].as_array();
    let sources = content.expect("a content").iter();
    let images = sources.filter_map(|block| block["source"]["data"].as_str());
    images.map(|data| data.len() / 4 * 3 / 1000).collect()
}

fn addresses(entry: &Value) -> Vec<String> {
    let analysis = &entry["analysis"];
    let more = analysis["more_photos"].as_array().expect("a list");
    let all = std::iter::once(&analysis["photo"]).chain(more);
    let address = |photo: &Value| {
        let version = photo["version"].as_str().expect("a version");
        format!("/api/photos/{}/large/{version}", photo["id"])
    };
    all.map(address).collect()
}

#[tokio::test]
async fn photos_of_one_meal_are_one_entry_and_one_analysis() {
    let (world, admin) = World::new().await;
    let four = photos::<4>();
    let meta = json!({ "key": "four-00001", "note": "oběd", "date": "2026-03-01" });
    let entry = send(&admin, upload(PATH, &meta, &four)).await.ok();
    let entry = admin.finished("entries", &entry["id"]).await;
    assert_eq!(entry["totals"]["fat_high"], 11.0);

    let requests = world.fake.requests();
    assert_eq!(requests.len(), 1);
    let (_, asked) = &requests[0];
    assert_eq!(images(asked), [1, 2, 3, 4]);
    let content = &asked["messages"][0]["content"];
    assert_eq!(content[4]["text"], r#"{"note":"oběd"}"#);
    let told = asked["system"].to_string();
    assert!(told.contains("never once for each photo"), "{told}");
    assert_eq!(admin.get("/api/session").await.ok()["analyses"]["spent"], 1);

    // Each is there, without where it was taken, and only for its owner.
    let eva = world.user(&admin, "eva").await;
    let addresses = addresses(&entry);
    assert_eq!(addresses.len(), 4);
    for (address, photo) in addresses.iter().zip(&four) {
        let shown = admin.get(address).await;
        assert_eq!(shown.status, 200);
        assert_eq!(shown.bytes.len() / 1000, photo.len() / 1000);
        assert!(!shown.text.contains("GPS"));
        assert_eq!(eva.get(address).await.status, 404);
    }

    // The whole meal is looked at again; a sentence needs no photo.
    let again = |body: Value| {
        let path = format!("/api/entries/{}/analyse", entry["id"]);
        let admin = &admin;
        async move { admin.post(&path, body).await.ok() }
    };
    again(json!({ "revision": entry["revision"], "precise": true })).await;
    let entry = admin.finished("entries", &entry["id"]).await;
    again(json!({ "revision": entry["revision"], "correction": "snědl jsem půl" })).await;
    let entry = admin.finished("entries", &entry["id"]).await;
    let sent: Vec<_> = world
        .fake
        .requests()
        .iter()
        .map(|(_, asked)| images(asked))
        .collect();
    assert_eq!(sent, [vec![1, 2, 3, 4], vec![1, 2, 3, 4], vec![]]);

    // A copy has values and no photo. Of a deleted entry nothing stays.
    let copy = json!({ "key": "copy-00001", "date": "2026-03-02" });
    let path = format!("/api/entries/{}/copy", entry["id"]);
    assert_eq!(admin.post(&path, copy).await.ok()["analysis"], Value::Null);
    admin.delete(&format!("/api/entries/{}", entry["id"])).await;
    for address in &addresses {
        assert_eq!(admin.get(address).await.status, 404);
    }
    assert_eq!(count(&world, "further_photo"), 0);
}

fn count(world: &World, table: &str) -> u32 {
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let count = format!("SELECT count(*) FROM {table}");
    let count = database.query_row(&count, [], |row| row.get(0));
    count.expect("a count")
}

#[tokio::test]
async fn all_of_them_come_or_none() {
    let (world, admin) = World::new().await;
    let meta = json!({ "key": "whole-0001" });
    let two = photos::<2>();
    let (uri, body) = upload(PATH, &meta, &two);
    let short = body[..body.len() - 1].to_vec();
    let long = [body.as_slice(), b"x"].concat();
    let odd = uri.rsplit_once(',').expect("lengths").0.to_owned();
    for (uri, body) in [
        (uri.clone(), short),
        (uri.clone(), long),
        (odd, body.clone()),
        (format!("{uri},9999999999999999999999"), body.clone()),
        (format!("{uri},{},{}", usize::MAX, usize::MAX), body),
        upload(PATH, &meta, &[two[0].clone(), b"no photo".to_vec()]),
        upload(PATH, &meta, &photos::<5>()),
        // Only a meal may have more of them.
        upload("/api/queries", &meta, &two),
        upload("/api/drafts", &meta, &two),
    ] {
        let refused = send(&admin, (uri.clone(), body)).await;
        assert_eq!(refused.status, 422, "{uri} {}", refused.text);
        assert!(!refused.message().is_empty());
    }
    let left = ["analysis", "photo", "further_photo", "entry"].map(|table| count(&world, table));
    assert_eq!(left, [0; 4]);

    // Sent twice, because the answer was lost, it is one meal.
    for _ in 0..2 {
        let sent = send(&admin, upload(PATH, &meta, &two)).await;
        assert_eq!(sent.ok()["id"], 1);
    }
    admin.finished("entries", &json!(1)).await;
    assert_eq!(world.fake.requests().len(), 1);
    assert_eq!(count(&world, "further_photo"), 1);
    let one = json!({ "key": "whole-0002" });
    let one = send(&admin, upload(PATH, &one, &photos::<1>())).await.ok();
    assert_eq!(one["analysis"]["more_photos"], json!([]));
}

#[tokio::test]
async fn the_same_photo_twice_is_one() {
    let (world, admin) = World::new().await;
    let [first, second] = photos::<2>();
    let all = [first.clone(), second.clone(), first, second];
    let meta = json!({ "key": "twice-0001" });
    let entry = send(&admin, upload(PATH, &meta, &all)).await.ok();
    assert_eq!(addresses(&entry).len(), 2);
    admin.finished("entries", &entry["id"]).await;
    assert_eq!(images(&world.fake.requests()[0].1), [1, 2]);
}

#[tokio::test]
async fn every_photo_counts_to_what_may_be_stored() {
    let (_world, admin) = World::with(|config| config.daily_analyses = 1).await;
    for n in 0..51 {
        let meta = json!({ "key": format!("stored-{n:03}") });
        let sent = send(&admin, upload(PATH, &meta, &photos::<4>())).await;
        // 200 of them are 50 meals.
        let expected = if n < 50 { 200 } else { 429 };
        assert_eq!(sent.status, expected, "{n} {}", sent.text);
    }
}
