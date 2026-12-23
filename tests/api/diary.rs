//! Entries by hand, days, foods, profiles, the export, and who sees them.

use serde_json::{Value, json};

use crate::world::{User, World, item, jpeg};

async fn write(user: &User, key: &str, date: &str, time: &str, items: Value) -> Value {
    let entry = json!({ "key": key, "date": date, "time": time, "items": items });
    user.post("/api/entries", entry).await.ok()
}

#[tokio::test]
async fn nobody_sees_the_data_of_others() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let photo = jpeg("", 100);
    let meta = json!({ "key": "private-01", "note": "tajná svačina", "date": "2026-03-01" });
    eva.upload("/api/entries/analyse", &meta, Some((&photo, &photo)))
        .await
        .ok();
    let entry = eva.finished("entries", &json!(1)).await;
    let food = json!({ "name": "Tajný sýr", "per_100": { "kcal": 300, "protein": 20, "carbs": 1, "fat": 24 } });
    let food = eva.post("/api/foods", food).await.ok();
    eva.ask("private-02", "tajný dotaz").await;
    eva.put("/api/weights/2026-03-01", json!({ "kg": 61.5 }))
        .await;
    let profile = json!({ "revision": 0, "profile": { "height_cm": 171 } });
    eva.put("/api/profile", profile).await.ok();

    let version = entry["analysis"]["photo"]["version"]
        .as_str()
        .expect("a photo");
    let revision = &entry["revision"];
    let change = json!({
        "revision": revision, "date": "2026-03-01", "time": "10:00", "meal": "lunch", "items": [],
    });
    let food_change = json!({ "revision": 1, "name": "x", "per_100": food["per_100"] });
    // Even the administrator gets the same answer as for what never existed.
    for answer in [
        admin.get("/api/entries/1").await,
        admin.put("/api/entries/1", change).await,
        admin.delete("/api/entries/1").await,
        admin
            .post("/api/entries/1/copy", json!({ "key": "private-03" }))
            .await,
        admin
            .post("/api/entries/1/analyse", json!({ "revision": revision }))
            .await,
        admin
            .post(
                "/api/entries/1/skip-question",
                json!({ "revision": revision }),
            )
            .await,
        admin
            .post(
                "/api/entries/1/label",
                json!({ "revision": revision, "save": true }),
            )
            .await,
        admin.get(&format!("/api/photos/1/small/{version}")).await,
        admin.get(&format!("/api/photos/1/large/{version}")).await,
        admin.put("/api/foods/1", food_change).await,
        admin.delete("/api/foods/1").await,
        admin.get("/api/queries/1").await,
        admin.delete("/api/queries/1").await,
        admin
            .post("/api/queries/1/analyse", json!({ "revision": 1 }))
            .await,
        admin
            .post("/api/queries/1/dishes/0/eat", json!({ "revision": 1 }))
            .await,
        admin
            .post(
                "/api/entries",
                json!({ "key": "private-04", "items": [{ "food_id": 1, "grams": 50 }] }),
            )
            .await,
    ] {
        assert_eq!(answer.status, 404, "{}", answer.text);
    }
    let period = "from=2000-01-01&to=2100-01-01";
    for path in [
        "/api/days/2026-03-01".to_owned(),
        "/api/recent".to_owned(),
        "/api/foods".to_owned(),
        "/api/queries".to_owned(),
        "/api/profile".to_owned(),
        format!("/api/weights?{period}"),
        "/api/statistics?from=2026-01-01&to=2026-04-01".to_owned(),
        format!("/api/export/csv?{period}"),
        format!("/api/export/json?{period}"),
    ] {
        let answer = admin.get(&path).await;
        assert_eq!(answer.status, 200);
        for private in ["ajn", "polévka", "61.5", "171"] {
            assert!(!answer.text.contains(private), "{path}: {}", answer.text);
        }
        assert_eq!(world.visitor().get(&path).await.status, 401, "{path}");
    }
    assert_eq!(eva.get("/api/entries/1").await.ok()["revision"], *revision);
}

#[tokio::test]
async fn a_day_adds_up_in_order_of_time() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let day = "2026-03-01";
    write(
        &admin,
        "evening-1",
        day,
        "19:00",
        json!([item("sýr", 100.0, 300.0, 9.0)]),
    )
    .await;
    write(
        &admin,
        "morning-1",
        day,
        "07:30",
        json!([item("řízek", 300.0, 700.0, 45.0)]),
    )
    .await;
    let shown = admin.get(&format!("/api/days/{day}")).await.ok();
    let entries = shown["entries"].as_array().expect("entries");
    assert_eq!(
        (&entries[0]["title"], &entries[0]["meal"]),
        (&json!("řízek"), &json!("breakfast"))
    );
    assert_eq!(entries[0]["verdict"]["level"], "avoid");
    // 9 g are fine alone, but not after 45 g.
    assert_eq!(entries[1]["verdict"]["level"], "careful");
    assert_eq!(shown["totals"]["kcal"], 1000.0);
    assert_eq!(
        shown["diet"],
        json!({ "limits": { "meal": 15.0, "day": 50.0 }, "eaten": 54.0, "left": 0.0 })
    );
    let statistics = admin
        .get("/api/statistics?from=2026-02-01&to=2026-03-31")
        .await
        .ok();
    assert_eq!(statistics["average"]["kcal"], 1000.0);
    assert_eq!(statistics["days"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        admin
            .get("/api/statistics?from=2026-03-02&to=2026-03-01")
            .await
            .status,
        422
    );
    assert_eq!(
        admin
            .get("/api/statistics?from=2020-03-02&to=2026-03-01")
            .await
            .status,
        422
    );
}

#[tokio::test]
async fn entries_keep_the_values_they_were_written_with() {
    let (_world, admin) = World::new().await;
    let per_100 = json!({ "kcal": 300, "protein": 20, "carbs": 1, "fat": 24 });
    let food = admin
        .post("/api/foods", json!({ "name": "Sýr", "per_100": per_100 }))
        .await
        .ok();
    let again = admin
        .post("/api/foods", json!({ "name": "sýr", "per_100": per_100 }))
        .await;
    assert_eq!(again.status, 409);
    let portion = json!([{ "food_id": food["id"], "grams": 50 }]);
    let entry = write(&admin, "own-food-1", "2026-03-01", "08:00", portion).await;
    assert_eq!(
        (&entry["title"], &entry["totals"]["fat"]),
        (&json!("Sýr"), &json!(12.0))
    );
    let change = json!({ "revision": 1, "name": "Sýr light", "per_100": { "kcal": 200, "protein": 25, "carbs": 1, "fat": 10 } });
    admin.put("/api/foods/1", change.clone()).await.ok();
    assert_eq!(admin.put("/api/foods/1", change).await.status, 409);
    assert_eq!(admin.delete("/api/foods/1").await.status, 204);
    assert_eq!(admin.get("/api/entries/1").await.ok(), entry);

    // An earlier meal again, even when it is tapped twice.
    let copy = json!({ "key": "copy-00001", "date": "2026-03-02", "time": "08:00" });
    let copied = admin.post("/api/entries/1/copy", copy.clone()).await.ok();
    assert_eq!(copied["items"], entry["items"]);
    assert_eq!(
        admin.post("/api/entries/1/copy", copy).await.ok()["id"],
        copied["id"]
    );
    let recent = admin.get("/api/recent").await.ok();
    assert_eq!(recent["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(recent["meals"][0]["entry_id"], copied["id"]);
}

#[tokio::test]
async fn wrong_entries_are_refused() {
    let (_world, admin) = World::new().await;
    let good = item("chléb", 60.0, 150.0, 1.0);
    for (n, items) in [
        json!([]),
        json!([item("", 60.0, 150.0, 1.0)]),
        json!([item("chléb", -60.0, 150.0, 1.0)]),
        json!([item("chléb", 60.0, -1.0, 1.0)]),
        json!([item("chléb", 60.0, 150.0, 90.0)]),
        json!([{ "name": "chléb" }]),
        json!(vec![good.clone(); 31]),
    ]
    .into_iter()
    .enumerate()
    {
        let entry = json!({ "key": format!("wrong-{n:04}"), "items": items });
        let answer = admin.post("/api/entries", entry).await;
        assert_eq!(answer.status, 422, "{n}: {}", answer.text);
        assert!(!answer.message().is_empty());
    }
    let entry = write(&admin, "stale-0001", "2026-03-01", "08:00", json!([good])).await;
    let change = json!({
        "revision": entry["revision"], "date": "2026-03-01", "time": "09:00", "meal": "breakfast",
        "title": "Snídaně", "items": entry["items"],
    });
    let (one, two) = tokio::join!(
        admin.put("/api/entries/1", change.clone()),
        admin.put("/api/entries/1", change),
    );
    assert_eq!((one.status, two.status), (200, 409));
}

#[tokio::test]
async fn the_export_is_safe_and_whole() {
    let (_world, admin) = World::new().await;
    let formula = "=HYPERLINK(\"http://evil.example.com\";\"x\")";
    write(
        &admin,
        "formula-1",
        "2026-03-01",
        "08:00",
        json!([item(formula, 60.0, 150.0, 1.5)]),
    )
    .await;
    for n in 0..120 {
        let date = format!("2026-04-{:02}", n % 28 + 1);
        write(
            &admin,
            &format!("many-{n:05}"),
            &date,
            "12:00",
            json!([item("rýže", 100.0, 130.0, 0.3)]),
        )
        .await;
    }
    let csv = admin
        .get("/api/export/csv?from=2026-01-01&to=2026-12-31")
        .await;
    assert!(csv.bytes.starts_with(b"\xef\xbb\xbfDen;"));
    let disposition = csv.headers["content-disposition"].to_str().expect("a name");
    assert!(disposition.contains("jidelnicek-2026-01-01-2026-12-31.csv"));
    let lines: Vec<_> = csv.text.split("\r\n").collect();
    assert_eq!(lines.len(), 1 + 121 + 1, "a header, rows and the end");
    let safe = "\"'=HYPERLINK(\"\"http://evil.example.com\"\";\"\"x\"\")\"";
    assert_eq!(
        lines[1],
        format!("2026-03-01;08:00;Snídaně;{safe};{safe};60;150;1;1;1,5;1,5;0")
    );
    assert!(
        lines[2..122]
            .iter()
            .all(|line| line.contains(";rýže;100;130;"))
    );

    let json = admin
        .get("/api/export/json?from=2026-01-01&to=2026-12-31")
        .await
        .ok();
    assert_eq!(json["entries"].as_array().map(Vec::len), Some(121));
    let empty = admin
        .get("/api/export/json?from=2025-01-01&to=2025-01-02")
        .await
        .ok();
    assert_eq!(empty["entries"], json!([]));
    assert_eq!(
        admin
            .get("/api/export/xml?from=2025-01-01&to=2025-01-02")
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn the_profile_gives_a_target() {
    let (_world, admin) = World::new().await;
    let empty = admin.get("/api/profile").await.ok();
    assert_eq!(
        (&empty["revision"], &empty["target"]),
        (&json!(0), &Value::Null)
    );
    let mut change = json!({ "revision": 0, "profile": {
        "height_cm": 170, "birth_year": 1990, "sex": "female", "activity": "light", "goal": "keep",
    } });
    let shown = admin.put("/api/profile", change.clone()).await.ok();
    assert_eq!(shown["target"], Value::Null, "the weight is missing");
    assert_eq!(admin.put("/api/profile", change.clone()).await.status, 409);
    assert_eq!(
        admin
            .put("/api/weights/2026-03-01", json!({ "kg": 65 }))
            .await
            .status,
        204
    );
    assert_eq!(
        admin
            .put("/api/weights/2026-03-01", json!({ "kg": 5 }))
            .await
            .status,
        422
    );
    let day = admin.get("/api/days/2026-03-02").await.ok();
    assert!(
        day["target"]["kcal"]
            .as_f64()
            .is_some_and(|kcal| (1700.0..2100.0).contains(&kcal))
    );
    change["revision"] = json!(1);
    change["profile"]["manual"] = json!({ "kcal": 1800 });
    let shown = admin.put("/api/profile", change.clone()).await.ok();
    assert_eq!(shown["target"]["kcal"], 1800.0);
    change["revision"] = json!(2);
    change["profile"]["hand_cm"] = json!(99);
    assert_eq!(admin.put("/api/profile", change).await.status, 422);
    let weights = admin
        .get("/api/weights?from=2026-01-01&to=2026-12-31")
        .await
        .ok();
    assert_eq!(weights, json!([{ "date": "2026-03-01", "kg": 65.0 }]));
    admin.delete("/api/weights/2026-03-01").await;
    assert_eq!(
        admin
            .get("/api/weights?from=2026-01-01&to=2026-12-31")
            .await
            .ok(),
        json!([])
    );
}
