//! Own meals and copies to several days.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{Reply, User, World, item};

async fn write(user: &User, key: &str) -> Value {
    let entry = json!({
        "key": key, "date": "2026-03-01", "time": "07:30", "title": "Kaše", "flags": ["cream"],
        "items": [item("vločky", 60.0, 220.0, 4.0), item("mléko", 200.0, 92.0, 3.0)],
    });
    user.post("/api/entries", entry).await.ok()
}

#[tokio::test]
async fn a_meal_is_kept_changed_and_eaten_again() {
    let (world, admin) = World::new().await;
    let entry = write(&admin, "entry-0001").await;
    // A blank title is that of the entry.
    let save = |key: &str| json!({ "key": key, "entry_id": entry["id"], "title": " ", });
    let meal = admin.post("/api/meals", save("meal-0001")).await.ok();
    let repeated = admin.post("/api/meals", save("meal-0001")).await.ok();
    assert_eq!(repeated, meal, "the answer got lost on the way");
    let taken = admin.post("/api/meals", save("entry-0001")).await;
    assert_eq!(taken.status, 409);
    assert_eq!(
        (
            &meal["title"],
            &meal["flags"],
            &meal["items"],
            &meal["totals"]
        ),
        (
            &entry["title"],
            &entry["flags"],
            &entry["items"],
            &entry["totals"]
        )
    );
    let again = admin.post("/api/meals", save("meal-0002")).await;
    assert_eq!(again.status, 409);
    assert!(again.message().contains("název"), "{}", again.text);
    let other = json!({ "key": "meal-0003", "entry_id": entry["id"], "title": " Ovesná  kaše " });
    let other = admin.post("/api/meals", other).await.ok();
    assert_eq!(other["title"], "Ovesná kaše");

    // It has its own values: the entry can go.
    admin.delete(&format!("/api/entries/{}", entry["id"])).await;
    let path = format!("/api/meals/{}", meal["id"]);
    let eat = format!("{path}/eat");
    let half =
        json!({ "key": "eaten-0001", "date": "2026-03-02", "time": "08:00", "portion": 0.5 });
    let eaten = admin.post(&eat, half.clone()).await.ok();
    assert_eq!(
        (&eaten["totals"]["kcal"], &eaten["portion"], &eaten["meal"]),
        (&json!(156.0), &json!(0.5), &json!("breakfast"))
    );
    assert_eq!(eaten["items"][0]["grams"], 30.0);
    assert_eq!(eaten["flags"], json!(["cream"]));
    assert_eq!(admin.post(&eat, half).await.ok()["id"], eaten["id"]);
    for portion in [json!(0), json!(21), json!(-1)] {
        let body = json!({ "key": "refused-01", "portion": portion });
        assert_eq!(admin.post(&eat, body).await.status, 422, "{portion}");
    }

    let change = |revision: &Value, title: &str| {
        json!({ "revision": revision, "title": title, "flags": [],
                "items": [item("vločky", 80.0, 290.0, 5.0)] })
    };
    let changed = admin
        .put(&path, change(&meal["revision"], "Kaše"))
        .await
        .ok();
    assert_eq!(
        (&changed["revision"], &changed["totals"]["kcal"]),
        (&json!(2), &json!(290.0))
    );
    let stale = admin.put(&path, change(&meal["revision"], "Kaše")).await;
    assert_eq!(stale.status, 409);
    let taken = admin.put(&path, change(&json!(2), "ovesná KAŠE")).await;
    assert_eq!(taken.status, 409);
    let empty = json!({ "revision": 2, "title": "Nic", "flags": [], "items": [] });
    assert_eq!(admin.put(&path, empty).await.status, 422);
    let day = admin.get("/api/days/2026-03-02").await.ok();
    assert_eq!(day["totals"]["kcal"], 156.0, "what was eaten stays");

    // Nobody else sees or touches it.
    let eva = world.user(&admin, "eva").await;
    assert_eq!(eva.get("/api/meals").await.ok(), json!([]));
    let body = json!({ "key": "foreign-01" });
    assert_eq!(eva.post(&eat, body).await.status, 404);
    assert_eq!(eva.put(&path, change(&json!(2), "Kaše")).await.status, 404);
    assert_eq!(eva.delete(&path).await.status, 404);
    let foreign = json!({ "key": "foreign-1", "entry_id": eaten["id"] });
    assert_eq!(eva.post("/api/meals", foreign).await.status, 404);

    assert_eq!(admin.delete(&path).await.status, 204);
    // Repeated after that, it does not come back.
    assert_eq!(
        admin.post("/api/meals", save("meal-0001")).await.status,
        409
    );
    assert_eq!(admin.delete(&path).await.status, 404);
    let left = admin.get("/api/meals").await.ok();
    assert_eq!(left.as_array().map(Vec::len), Some(1));
    assert_eq!(admin.get("/api/days/2026-03-02").await.ok(), day);
}

#[tokio::test]
async fn an_entry_without_values_is_no_meal() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Status(500));
    let entry = admin.eat("failed-001", "něco").await;
    let entry = admin.finished("entries", &entry["id"]).await;
    let meal = json!({ "key": "no-values-1", "entry_id": entry["id"] });
    assert_eq!(admin.post("/api/meals", meal).await.status, 422);
    let copies = json!({ "key": "copies-001", "dates": ["2026-03-01"] });
    let path = format!("/api/entries/{}/copies", entry["id"]);
    assert_eq!(admin.post(&path, copies).await.status, 422);
}

#[tokio::test]
async fn there_is_a_limit_on_meals() {
    let (_world, admin) = World::new().await;
    let entry = write(&admin, "entry-0001").await;
    for n in 0..200 {
        let meal = json!({ "key": format!("many-{n:04}"), "entry_id": entry["id"], "title": format!("Kaše {n}") });
        admin.post("/api/meals", meal).await.ok();
    }
    let more = json!({ "key": "one-more-1", "entry_id": entry["id"], "title": "Další" });
    assert_eq!(admin.post("/api/meals", more).await.status, 422);
}

#[tokio::test]
async fn an_entry_is_copied_to_several_days_once() {
    let (world, admin) = World::new().await;
    let entry = write(&admin, "entry-0001").await;
    let path = format!("/api/entries/{}/copies", entry["id"]);
    let body = json!({
        "key": "copies-001", "dates": ["2026-03-04", "2026-03-02", "2026-03-04", "2026-03-03"],
    });
    let copies = admin.post(&path, body.clone()).await.ok();
    let of = |name: &str| -> Vec<Value> {
        let copies = copies.as_array().expect("copies");
        copies.iter().map(|copy| copy[name].clone()).collect()
    };
    assert_eq!(of("date"), ["2026-03-02", "2026-03-03", "2026-03-04"]);
    assert_eq!(of("time"), ["07:30"; 3]);
    assert_eq!(of("meal"), ["breakfast"; 3]);
    assert_eq!(admin.post(&path, body.clone()).await.ok(), copies);

    // The key stands for all of them, also when some are gone.
    let copy = |n: usize| format!("/api/entries/{}", copies[n]["id"]);
    admin.delete(&copy(1)).await;
    let rest = admin.post(&path, body.clone()).await.ok();
    assert_eq!(rest, json!([copies[0], copies[2]]));
    let single = json!({ "key": "copies-001", "items": [item("x", 1.0, 1.0, 0.0)] });
    assert_eq!(admin.post("/api/entries", single).await.status, 409);
    let used = json!({ "key": "entry-0001", "dates": ["2026-03-05"] });
    assert_eq!(admin.post(&path, used).await.status, 409);
    admin.delete(&copy(0)).await;
    admin.delete(&copy(2)).await;
    assert_eq!(admin.post(&path, body).await.status, 409);

    // All or none, and not too many.
    let today: Date = admin.get("/api/session").await.ok()["today"]
        .as_str()
        .and_then(|day| day.parse().ok())
        .expect("a day");
    let days = |count: i32| -> Vec<Date> { (0..count).map(|n| today - n.days()).collect() };
    let send = async |dates: Value| {
        let body = json!({ "key": "copies-002", "dates": dates, "time": "12:00", "meal": "lunch" });
        admin.post(&path, body).await
    };
    assert_eq!(send(json!([])).await.status, 422);
    assert_eq!(send(json!(days(15))).await.status, 422);
    assert_eq!(send(json!([today, today + 3_i32.days()])).await.status, 422);
    assert_eq!(
        admin.get(&format!("/api/days/{today}")).await.ok()["entries"],
        json!([])
    );
    let many = send(json!(days(14))).await.ok();
    assert_eq!(many.as_array().map(Vec::len), Some(14));
    assert_eq!(
        (&many[0]["time"], &many[0]["meal"]),
        (&json!("12:00"), &json!("lunch"))
    );

    let eva = world.user(&admin, "eva").await;
    let foreign = json!({ "key": "copies-003", "dates": ["2026-03-05"] });
    assert_eq!(eva.post(&path, foreign).await.status, 404);
}
