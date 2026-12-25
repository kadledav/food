//! Troubles after a meal and what repeats before them.

use serde_json::{Value, json};

use crate::world::{User, World, item};

/// Written with an own key, eaten in March 2026.
async fn eat(user: &User, day: u8, time: &str, title: &str, fat: f64, flags: Value) -> Value {
    let entry = json!({
        "key": format!("meal-{day:02}-{}", time.replace(':', "-")), "date": format!("2026-03-{day:02}"),
        "time": time, "title": title, "flags": flags, "items": [item(title, 100.0, 300.0, fat)],
    });
    user.post("/api/entries", entry).await.ok()
}

async fn mark(user: &User, entry: &Value, about: Value) -> Value {
    let path = format!("/api/entries/{}/trouble", entry["id"]);
    user.post(&path, about).await.ok()
}

#[tokio::test]
async fn a_meal_is_marked_and_unmarked() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let meal = eat(&admin, 1, "22:30", "Řízek", 25.0, json!(["fried"])).await;
    let path = format!("/api/entries/{}/trouble", meal["id"]);

    let marked = mark(&admin, &meal, json!({})).await;
    assert_eq!(
        marked,
        json!({ "id": 1, "revision": 1, "entry_id": meal["id"], "date": "2026-03-01",
                "time": "22:30", "written": null, "strength": null, "hours": null, "note": "" })
    );
    // Tapped twice.
    let again = mark(&admin, &meal, json!({ "strength": 3 })).await;
    assert_eq!(again, marked);
    // Neither the entry nor its revision changed.
    let shown = admin.get("/api/days/2026-03-01").await.ok()["entries"][0].clone();
    assert_eq!(
        (&shown["trouble"], &shown["revision"]),
        (&marked, &meal["revision"])
    );

    let about = json!({ "revision": 1, "strength": 2, "hours": 3.04, "note": " pravý  bok " });
    let changed = admin.put("/api/troubles/1", about.clone()).await.ok();
    assert_eq!(
        (&changed["date"], &changed["time"], &changed["hours"]),
        (&json!("2026-03-02"), &json!("01:30"), &json!(3.0)),
        "it came after midnight"
    );
    assert_eq!(changed["note"], "pravý bok");
    assert_eq!(admin.put("/api/troubles/1", about).await.status, 409);
    for (field, wrong) in [
        ("strength", json!(4)),
        ("strength", json!(0)),
        ("hours", json!(49)),
        ("hours", json!(-1)),
        ("note", json!("ř".repeat(201))),
    ] {
        let mut change = json!({ "revision": 2 });
        change[field] = wrong;
        let answer = admin.put("/api/troubles/1", change).await;
        assert_eq!(answer.status, 422, "{field}: {}", answer.text);
    }
    let on = |day: &str| format!("/api/troubles?from={day}&to={day}");
    let listed = admin.get(&on("2026-03-02")).await.ok();
    assert_eq!(listed, json!([changed]));
    assert_eq!(admin.get(&on("2026-03-01")).await.ok(), json!([]));

    // Nobody else sees or touches it.
    assert_eq!(eva.post(&path, json!({})).await.status, 404);
    let theft = json!({ "revision": 2 });
    assert_eq!(eva.put("/api/troubles/1", theft).await.status, 404);
    assert_eq!(eva.delete("/api/troubles/1").await.status, 404);
    assert_eq!(eva.get(&on("2026-03-02")).await.ok(), json!([]));

    assert_eq!(admin.delete("/api/troubles/1").await.status, 204);
    assert_eq!(admin.delete("/api/troubles/1").await.status, 404);
    // It goes with the meal.
    mark(&admin, &meal, json!({})).await;
    admin.delete(&format!("/api/entries/{}", meal["id"])).await;
    assert_eq!(admin.get(&on("2026-03-01")).await.ok(), json!([]));
}

#[tokio::test]
async fn a_strong_trouble_is_said_for_a_week_and_when_it_was_written() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let since = jiff::Timestamp::now().as_second();
    let meal = eat(&admin, 1, "12:00", "Řízek", 25.0, json!([])).await;
    let marked = mark(&admin, &meal, json!({ "key": "marking-1", "strength": 2 })).await;
    let written = |trouble: &Value| trouble["written"].as_i64().expect("a time");
    assert!(written(&marked) >= since);
    let new = json!({ "key": "trouble-01", "date": "2026-03-02", "time": "23:50", "strength": 3 });
    let alone = admin.post("/api/troubles", new).await.ok();
    assert!(written(&alone) >= since);
    let on = async |user: &User, day: &str| {
        let day = user.get(&format!("/api/days/{day}")).await.ok();
        day["strong"].clone()
    };
    // Neither the one of strength 2 nor anything later than the day.
    assert_eq!(on(&admin, "2026-03-01").await, json!([]));
    for day in ["2026-03-02", "2026-03-03", "2026-03-09"] {
        assert_eq!(on(&admin, day).await, json!([alone]), "{day}");
    }
    assert_eq!(on(&admin, "2026-03-10").await, json!([]));
    assert_eq!(on(&eva, "2026-03-03").await, json!([]));

    // Raised later: that is when it was written.
    let old = "UPDATE request_key SET created = created - 500000 WHERE trouble_id IS NOT NULL";
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    database.execute(old, []).expect("older keys");
    let stored = on(&admin, "2026-03-03").await;
    assert_eq!(written(&stored[0]), written(&alone) - 500_000);
    let path = format!("/api/troubles/{}", marked["id"]);
    let raise = json!({ "revision": 1, "strength": 3 });
    let raised = admin.put(&path, raise).await.ok();
    assert!(written(&raised) >= since);
    assert_eq!(
        on(&admin, "2026-03-03").await,
        json!([raised, stored[0].clone()])
    );
}

#[tokio::test]
async fn no_trouble_is_yet_to_come() {
    let (_world, admin) = World::new().await;
    let now = json!({ "key": "meal-now-1", "items": [item("sýr", 100.0, 300.0, 25.0)] });
    let meal = admin.post("/api/entries", now).await.ok();
    let path = format!("/api/entries/{}/trouble", meal["id"]);
    let early = admin.post(&path, json!({ "hours": 47 })).await;
    assert_eq!(early.status, 422, "{}", early.text);
    // Rounded up to half an hour.
    let marked = mark(&admin, &meal, json!({ "hours": 0.4 })).await;
    assert_eq!(marked["hours"], 0.0);
    let path = format!("/api/troubles/{}", marked["id"]);
    let early = json!({ "revision": 1, "hours": 3 });
    assert_eq!(admin.put(&path, early).await.status, 422);
    let noted = json!({ "revision": 1, "hours": 0, "strength": 2, "note": "křeč" });
    assert_eq!(admin.put(&path, noted).await.ok()["note"], "křeč");
}

#[tokio::test]
async fn a_trouble_without_a_meal_is_in_its_day() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let new = json!({ "key": "trouble-01", "date": "2026-03-01", "time": "16:00", "strength": 1,
                      "hours": 5, "note": "po obědě" });
    let made = admin.post("/api/troubles", new.clone()).await.ok();
    assert_eq!(
        (&made["entry_id"], &made["hours"], &made["time"]),
        (&Value::Null, &Value::Null, &json!("16:00"))
    );
    assert_eq!(admin.post("/api/troubles", new.clone()).await.ok(), made);
    // The same key of another user is another request.
    let hers = eva.post("/api/troubles", new).await.ok();
    assert_ne!(hers["id"], made["id"]);
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["troubles"], json!([made]));

    // Without a time it is now.
    let now = admin
        .post("/api/troubles", json!({ "key": "trouble-02" }))
        .await
        .ok();
    let today = admin.get("/api/session").await.ok()["today"].clone();
    assert_eq!(now["date"], today);

    let path = format!("/api/troubles/{}", made["id"]);
    let moved = json!({ "revision": 1, "date": "2026-03-02", "note": "" });
    let moved = admin.put(&path, moved).await.ok();
    assert_eq!(
        (&moved["date"], &moved["time"], &moved["strength"]),
        (&json!("2026-03-02"), &json!("16:00"), &Value::Null)
    );
    let future = json!({ "revision": 2, "date": "2999-01-01" });
    assert_eq!(admin.put(&path, future).await.status, 422);
    assert_eq!(admin.delete("/api/keys/trouble-01").await.status, 204);
    assert_eq!(admin.delete(&path).await.status, 404, "taken back");
}

#[tokio::test]
async fn a_day_has_room_for_twenty_troubles() {
    let (_world, admin) = World::new().await;
    let add = |n: u8, day: &str| {
        let new = json!({ "key": format!("trouble-{day}-{n:02}"), "date": day, "time": "10:00" });
        admin.post("/api/troubles", new)
    };
    for n in 0..20 {
        add(n, "2026-03-01").await.ok();
    }
    assert_eq!(add(20, "2026-03-01").await.status, 422);
    let other = add(0, "2026-03-02").await.ok();
    let there = json!({ "revision": 1, "date": "2026-03-01" });
    let path = format!("/api/troubles/{}", other["id"]);
    assert_eq!(admin.put(&path, there).await.status, 422);
}

#[tokio::test]
async fn what_repeats_before_troubles_is_counted() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    admin.start_diet().await;
    let read = async |user: &User| {
        let path = "/api/troubles/patterns?from=2026-03-01&to=2026-03-31";
        user.get(path).await.ok()
    };
    let nothing = read(&admin).await;
    assert_eq!(
        (&nothing["troubles"], &nothing["meals"], &nothing["fat"]),
        (&json!(0), &json!([]), &Value::Null)
    );

    // Something fried five times, three times before a trouble: marked, or some
    // hours before one without a meal. Porridge every day, never before one.
    for day in 1..=10 {
        eat(&admin, day, "07:00", "Kaše", 5.0, json!([])).await;
    }
    for (day, title) in [
        (1, "Řízek"),
        (5, "řízek"),
        (9, "2 řízek"),
        (13, "Řízek"),
        (17, "Řízek"),
    ] {
        let meal = eat(&admin, day, "18:00", title, 25.0, json!(["fried"])).await;
        if day == 1 {
            mark(&admin, &meal, json!({ "hours": 2 })).await;
        }
    }
    // Only dinners are compared with dinners.
    for day in (1..=24).filter(|day| ![1, 5, 9, 13, 17].contains(day)) {
        let title = format!("Rizoto {}", char::from(b'a' + day));
        eat(&admin, day, "18:00", &title, 8.0, json!([])).await;
    }
    let trouble = async |day: u8, time: &str| {
        let new = json!({ "key": format!("came-{day}-{}", time.replace(':', "-")), "date": format!("2026-03-{day:02}"),
                          "time": time });
        admin.post("/api/troubles", new).await.ok();
    };
    trouble(5, "23:59").await;
    let two = read(&admin).await;
    assert_eq!(two["troubles"], 2);
    assert_eq!(
        (&two["meals"], &two["fat"]),
        (&json!([]), &Value::Null),
        "too few"
    );
    trouble(10, "00:00").await;
    // Too long after the dinner.
    trouble(14, "00:01").await;

    let found = read(&admin).await;
    assert_eq!(
        (
            &found["troubles"],
            &found["window_hours"],
            &found["minimum"]
        ),
        (&json!(4), &json!(6), &json!(3))
    );
    assert_eq!(found["all"], json!({ "times": 34, "before": 3 }));
    let expected = json!({ "name": "Řízek", "times": 5, "before": 3,
                           "others": { "times": 19, "before": 0 } });
    assert_eq!(found["meals"], json!([expected]), "{found}");
    assert_eq!(found["items"], json!([]), "the dish says it all");
    assert_eq!(
        found["flags"],
        json!([{ "flag": "fried", "times": 5, "before": 3, "others": { "times": 19, "before": 0 } }])
    );
    assert_eq!(
        found["fat"],
        json!({ "limit": 15.0, "over": { "times": 5, "before": 3 },
                "within": { "times": 29, "before": 0 },
                "average_before": 25.0, "average_others": 9.6, "stands_out": true })
    );
    assert_eq!(read(&eva).await["all"], json!({ "times": 0, "before": 0 }));

    // The one after the last midnight is of the next day everywhere.
    let period = "?from=2026-03-09&to=2026-03-09";
    let day = admin
        .get(&format!("/api/troubles/patterns{period}"))
        .await
        .ok();
    assert_eq!(
        (&day["troubles"], &day["all"]["before"]),
        (&json!(0), &json!(0))
    );
    let listed = admin.get(&format!("/api/troubles{period}")).await.ok();
    assert_eq!(listed, json!([]));
}

#[tokio::test]
async fn troubles_are_in_the_export() {
    let (_world, admin) = World::new().await;
    let meal = eat(&admin, 1, "12:00", "Řízek", 25.0, json!(["fried"])).await;
    eat(&admin, 2, "12:00", "Rýže", 1.0, json!([])).await;
    let about = json!({ "strength": 2, "hours": 1.5, "note": "=1+1;\"x\"" });
    mark(&admin, &meal, about).await;
    // More than one part of the export.
    for n in 0..130 {
        let new = json!({ "key": format!("many-{n:05}"), "date": format!("2026-03-{:02}", n / 20 + 1),
                          "time": "20:00", "note": format!("č. {n}") });
        admin.post("/api/troubles", new).await.ok();
    }
    for (day, kg) in [
        ("2026-02-28", 80.0),
        ("2026-03-02", 79.5),
        ("2026-03-04", 79.0),
    ] {
        let path = format!("/api/weights/{day}");
        assert_eq!(admin.put(&path, json!({ "kg": kg })).await.status, 204);
    }
    let period = "?from=2026-03-01&to=2026-03-31";
    let json = admin.get(&format!("/api/export/json{period}")).await.ok();
    assert_eq!(
        json["entries"][0]["trouble"],
        json!({ "strength": 2, "hours": 1.5, "note": "=1+1;\"x\"" })
    );
    assert_eq!(json["entries"][1]["trouble"], Value::Null);
    assert_eq!(
        json["weights"],
        json!([{ "date": "2026-03-02", "kg": 79.5 }, { "date": "2026-03-04", "kg": 79.0 }])
    );
    let troubles = json["troubles"].as_array().expect("troubles");
    let notes: Vec<_> = troubles.iter().map(|one| one["note"].clone()).collect();
    let expected: Vec<_> = (0..130).map(|n| json!(format!("č. {n}"))).collect();
    assert_eq!(notes, expected, "each once, in order");
    assert_eq!(
        troubles[0],
        json!({ "date": "2026-03-01", "time": "20:00", "strength": null, "note": "č. 0" })
    );

    let csv = admin.get(&format!("/api/export/csv{period}")).await.text;
    let lines: Vec<_> = csv.trim_end().split("\r\n").collect();
    assert_eq!(lines.len(), 1 + 2 + 130);
    assert!(
        lines[1].ends_with(";0;ano;2;1,5;\"'=1+1;\"\"x\"\"\";g;;;;;;"),
        "{}",
        lines[1]
    );
    assert!(lines[2].ends_with(";0;;;;;g;;;;;;"), "{}", lines[2]);
    assert_eq!(lines[3], "2026-03-01;20:00;;;;;;;;;;;ano;;;\"č. 0\";;;;;;;");
    // The same number of cells everywhere; the note of the first has a `;`.
    let cells = |line: &str| line.matches(';').count();
    assert_eq!(cells(lines[0]), 22);
    assert_eq!(
        (cells(lines[1]), cells(lines[2]), cells(lines[3])),
        (23, 22, 22)
    );

    let without = "?from=2025-03-01&to=2025-03-31";
    let empty = admin.get(&format!("/api/export/json{without}")).await.ok();
    assert_eq!(empty["troubles"], json!([]));
}

/// Adds full days before March: 30 items an entry, `names` of them different.
fn fill_days(world: &World, days: u32, entries: u32, names: u32) {
    let fill = format!(
        "WITH RECURSIVE n (n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM n WHERE n < {days} * {entries} - 1)
         INSERT INTO entry (user_id, date, time, meal, title, flags)
         SELECT user_id, date('2026-03-01', printf('-%d days', 1 + n / {entries})),
            printf('%02d:%02d', n % {entries} * 20 / 60, n % {entries} * 20 % 60), 'lunch', title, flags
         FROM entry, n;
         WITH RECURSIVE p (p) AS (SELECT 1 UNION ALL SELECT p + 1 FROM p WHERE p < 30)
         INSERT INTO item (entry_id, position, name, grams, kcal, protein, carbs, fat, fat_high, fiber)
         SELECT entry.id, p, printf('jídlo %d %.60c', (entry.id * 30 + p) % {names}, 'x'),
            100, 130, 3, 28, 1, 1, 0
         FROM entry, p WHERE entry.id > 1;"
    );
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    database.execute_batch(&fill).expect("full days");
}

#[tokio::test]
async fn a_period_with_too_many_foods_is_refused() {
    let (world, admin) = World::new().await;
    eat(&admin, 1, "12:00", "Oběd", 5.0, json!([])).await;
    fill_days(&world, 60, 60, 1_000_000);
    for path in ["troubles/patterns", "report"] {
        let ask = async |from| {
            let path = format!("/api/{path}?from={from}&to=2026-03-01");
            admin.get(&path).await
        };
        let refused = ask("2026-01-01").await;
        let message = "V tomhle období je moc různých jídel najednou. Zvol kratší.";
        assert_eq!(
            (refused.status, refused.message().as_str()),
            (422, message),
            "{path}"
        );
        ask("2026-02-25").await.ok();
    }
}

#[tokio::test]
async fn a_year_of_an_eager_writer_is_not_refused() {
    let (world, admin) = World::new().await;
    eat(&admin, 1, "12:00", "Oběd", 5.0, json!([])).await;
    // 109,200 items, ten times an ordinary year.
    fill_days(&world, 364, 10, 3000);
    let path = "/api/troubles/patterns?from=2025-03-02&to=2026-03-01";
    let sittings = admin.get(path).await.ok()["all"]["times"].as_u64();
    assert!(sittings > Some(364), "{sittings:?}");
}
