//! Entries by hand, days, foods, profiles, the export, and who sees them.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::world::{Reply, User, World, dish, item, jpeg};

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
        "/api/eaten".to_owned(),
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
        json!({ "limits": { "meal": 15.0, "day": 50.0 }, "eaten": 54.0, "left": 0.0, "missing": 0 })
    );
    let statistics = admin
        .get("/api/statistics?from=2026-02-01&to=2026-03-31")
        .await
        .ok();
    assert_eq!(statistics["all"]["average"]["kcal"], 1000.0);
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
async fn unknown_flags_are_known_to_be_unknown() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let beer = json!({
        "name": "pivo", "grams": 500, "kcal": 210, "protein": 2, "carbs": 17, "fat": 0,
    });
    let write = async |key: &str, flags: Value, items: Value| {
        let entry = json!({ "key": key, "date": "2026-03-01", "time": "12:00", "flags": flags, "items": items });
        let entry = admin.post("/api/entries", entry).await.ok();
        let level = entry["verdict"]["level"].clone();
        (entry, level)
    };
    let (_, level) = write("flags-0001", Value::Null, json!([beer])).await;
    assert_eq!(level, "careful");
    let (_, level) = write("flags-0002", json!([]), json!([beer])).await;
    assert_eq!(level, "ok");
    let (entry, _) = write("flags-0003", json!(["alcohol"]), json!([beer])).await;

    // What is written again from the recent items keeps its flags.
    let recent = admin.get("/api/recent").await.ok();
    let again = json!([recent["items"][0]]);
    assert_eq!(again[0]["flags"], json!(["alcohol"]));
    let (again, level) = write("flags-0004", Value::Null, again).await;
    assert_eq!(
        (&again["flags"], level),
        (&json!(["alcohol"]), json!("careful"))
    );
    let copy = json!({ "key": "flags-0005", "date": "2026-03-01", "time": "11:00" });
    let copy = admin
        .post(&format!("/api/entries/{}/copy", entry["id"]), copy)
        .await
        .ok();
    assert_eq!(copy["flags"], json!(["alcohol"]));

    // Own foods are unknown until the user decides.
    let per_100 = json!({ "kcal": 60, "protein": 12, "carbs": 4, "fat": 0.3 });
    let mut food = json!({ "name": "Tvaroh", "per_100": per_100 });
    let made = admin.post("/api/foods", food.clone()).await.ok();
    assert_eq!(made["flags"], Value::Null);
    let portion = json!([{ "food_id": made["id"], "grams": 100 }]);
    let (entry, level) = write("flags-0006", Value::Null, portion.clone()).await;
    assert_eq!((&entry["flags"], level), (&Value::Null, json!("careful")));
    food["revision"] = json!(1);
    food["flags"] = json!([]);
    admin.put("/api/foods/1", food).await.ok();
    let (entry, level) = write("flags-0007", Value::Null, portion.clone()).await;
    assert_eq!((&entry["flags"], level), (&json!([]), json!("ok")));

    // One of several items may be anything.
    let mixed = json!([portion[0], beer]);
    let (entry, _) = write("flags-0008", Value::Null, mixed.clone()).await;
    assert_eq!(entry["flags"], Value::Null);
    write("flags-0009", json!(["spicy"]), mixed).await;
    let recent = admin.get("/api/recent").await.ok();
    assert_eq!(recent["items"][0]["flags"], Value::Null);
}

#[tokio::test]
async fn what_is_eaten_often_comes_first() {
    let (_world, admin) = World::new().await;
    let today: jiff::civil::Date = admin.get("/api/session").await.ok()["today"]
        .as_str()
        .and_then(|date| date.parse().ok())
        .expect("a date");
    let days_ago = |days: i64| {
        let date = today.checked_sub(jiff::ToSpan::days(days));
        date.expect("a date").to_string()
    };
    for (n, (name, days)) in [
        ("kaše", 100),
        ("kaše", 90),
        ("kaše", 80),
        ("chléb", 50),
        ("chléb", 40),
        ("chléb", 2),
        ("rýže", 1),
        ("polévka", 0),
    ]
    .into_iter()
    .enumerate()
    {
        let items = json!([item(name, 100.0, 100.0, 1.0)]);
        let key = format!("often-{n:04}");
        write(&admin, &key, &days_ago(days), "12:00", items).await;
    }
    let recent = admin.get("/api/recent").await.ok();
    for (kind, name) in [("items", "name"), ("meals", "title")] {
        let shown: Vec<_> = recent[kind]
            .as_array()
            .expect("a list")
            .iter()
            .map(|one| (one[name].as_str().expect("a name"), &one["count"]))
            .collect();
        let expected = [("chléb", 3), ("polévka", 1), ("rýže", 1), ("kaše", 1)];
        let expected = expected.map(|(name, count)| (name, json!(count)));
        assert_eq!(shown.len(), 4);
        for (shown, expected) in shown.iter().zip(&expected) {
            assert_eq!((shown.0, shown.1), (expected.0, &expected.1), "{kind}");
        }
    }
    assert_eq!(recent["meals"][0]["entry_id"], 6);
}

#[tokio::test]
async fn what_is_eaten_often_is_found_behind_newer_names() {
    let (_world, admin) = World::new().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today = today.as_str().expect("a date");
    let names = ["kaše", "kaše"].map(str::to_owned).into_iter();
    let new = |n: u8| ["novinka ", &"x".repeat(n.into()), "q"].concat();
    // Numbers do not make another meal.
    let names = names.chain((0..32).map(new));
    for (n, name) in names.enumerate() {
        let items = json!([item(&name, 100.0, 100.0, 1.0)]);
        write(&admin, &format!("behind-{n:03}"), today, "12:00", items).await;
    }
    let recent = admin.get("/api/recent").await.ok();
    for (kind, name) in [("items", "name"), ("meals", "title")] {
        let shown = recent[kind].as_array().expect("a list");
        assert_eq!(shown.len(), 30);
        assert_eq!(
            (&shown[0][name], &shown[0]["count"]),
            (&json!("kaše"), &json!(2))
        );
        assert_eq!(shown[1][name], new(31));
        assert_eq!(shown[29][name], new(3));
    }
}

/// Everything of the last year can be found, once and as it was the last time.
#[tokio::test]
async fn what_was_eaten_long_ago_is_still_known() {
    let (world, admin) = World::new().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today: Date = today.as_str().expect("a date").parse().expect("a date");
    let days_ago = |days: i64| {
        let date = today.checked_sub(days.days());
        date.expect("a date").to_string()
    };
    let mut written = Vec::new();
    for (n, (name, days, fat)) in [
        ("svíčková", 400, 1.0),
        ("Pečený losos", 365, 9.0),
        ("guláš", 200, 12.0),
        ("pečený losos", 120, 7.0),
        ("rizoto", 100, 3.0),
        ("polévka", 0, 2.0),
    ]
    .into_iter()
    .enumerate()
    {
        let items = json!([item(name, 100.0, 100.0, fat)]);
        let key = format!("long-ago-{n}");
        written.push(write(&admin, &key, &days_ago(days), "12:00", items).await);
    }
    // More different ones than are offered for writing again.
    for n in 0..35_u8 {
        let name = ["novinka ", &"x".repeat(n.into()), "q"].concat();
        let items = json!([item(&name, 100.0, 100.0, 1.0)]);
        write(
            &admin,
            &format!("new-one-{n:02}"),
            &days_ago(1),
            "12:00",
            items,
        )
        .await;
    }
    // Deleted, and one that could not be estimated, so it has no values.
    let gone = format!("/api/entries/{}", written[4]["id"]);
    assert_eq!(admin.delete(&gone).await.status, 204);
    world.fake.set(Reply::Stop("refusal"));
    let refused = admin.eat("refused-01", "vývar").await;
    admin.finished("entries", &refused["id"]).await;
    let names = |eaten: &Value, kind: &str, name: &str| -> Vec<String> {
        let list = eaten[kind].as_array().expect("a list").iter();
        let names = list.map(|one| one[name].as_str().expect("a name").to_owned());
        names.filter(|name| !name.starts_with("novinka")).collect()
    };
    let eaten = admin.get("/api/eaten").await.ok();
    assert_eq!(
        names(&eaten, "meals", "title"),
        ["pečený losos", "polévka", "guláš"]
    );
    assert_eq!(eaten["meals"].as_array().map(Vec::len), Some(38));
    let salmon = &eaten["meals"][0];
    assert_eq!(
        (&salmon["entry_id"], &salmon["fat"], &salmon["count"]),
        (&written[3]["id"], &json!(7.0), &json!(2))
    );
    let items = names(&eaten, "items", "name");
    for name in ["pečený losos", "guláš", "polévka"] {
        assert!(items.iter().any(|item| item == name), "{items:?}");
    }
    for name in ["svíčková", "rizoto", "vývar"] {
        assert!(!items.iter().any(|item| item == name), "{items:?}");
    }
    // The short list is as short as it was.
    let recent = admin.get("/api/recent").await.ok();
    assert_eq!(recent["meals"].as_array().map(Vec::len), Some(30));
    assert!(!recent.to_string().contains("losos"));
    // Nobody else sees any of it.
    let eva = world.user(&admin, "eva").await;
    let nothing = eva.get("/api/eaten").await.ok();
    assert_eq!(
        (&nothing["items"], &nothing["meals"]),
        (&json!([]), &json!([]))
    );
    assert_eq!(
        eva.get("/api/eaten/item?name=gul%C3%A1%C5%A1").await.ok(),
        json!({ "item": null })
    );
}

/// What was typed in later is not what was eaten later.
#[tokio::test]
async fn the_last_values_are_those_eaten_last() {
    let (_world, admin) = World::new().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today: Date = today.as_str().expect("a date").parse().expect("a date");
    for (n, (name, days, time, fat)) in [
        ("sýr", 2, "18:00", 20.0),
        ("sýr", 2, "08:00", 9.0),
        ("sýr", 50, "19:00", 5.0),
        ("jogurt bílý", 60, "12:00", 3.0),
        ("jogurt bílý", 61, "12:00", 3.0),
        ("Jogurt bílý", 1, "12:00", 10.0),
    ]
    .into_iter()
    .enumerate()
    {
        let day = today.checked_sub(days.days()).expect("a date").to_string();
        let items = json!([item(name, 100.0, 100.0, fat)]);
        write(&admin, &format!("eaten-last-{n}"), &day, time, items).await;
    }
    for path in ["/api/recent", "/api/eaten"] {
        let known = admin.get(path).await.ok();
        let fat = |name: &str| {
            let items = known["items"].as_array().expect("a list");
            let item = items.iter().find(|item| item["name"] == name);
            item.expect("the item")["fat"].clone()
        };
        assert_eq!(fat("sýr"), 20.0, "{path}");
        // Names that are nearly the same are no reason to hide one of them.
        assert_eq!(
            (fat("jogurt bílý"), fat("Jogurt bílý")),
            (json!(3.0), json!(10.0))
        );
    }
    let one = admin.get("/api/eaten/item?name=s%C3%BDr").await.ok();
    assert_eq!(
        (&one["item"]["fat"], &one["item"]["count"]),
        (&json!(20.0), &json!(3))
    );
}

/// The whole year goes over the network only when it is another than the phone has.
#[tokio::test]
async fn a_known_year_is_not_sent_again() {
    let (_world, admin) = World::new().await;
    let entry = write(
        &admin,
        "year-00001",
        "2026-03-01",
        "12:00",
        json!([item("guláš", 100.0, 100.0, 3.0)]),
    )
    .await;
    let year = admin.get("/api/eaten").await.ok();
    assert_eq!(year["whole"], true);
    let again = format!(
        "/api/eaten?known={}",
        year["revision"].as_str().expect("a revision")
    );
    assert_eq!(admin.get(&again).await.status, 204);
    let mut changed = entry.clone();
    changed["items"][0]["fat"] = json!(30);
    changed["items"][0]["fat_high"] = json!(30);
    let content = json!({ "revision": entry["revision"], "date": entry["date"], "time": entry["time"], "meal": entry["meal"],
        "title": entry["title"], "flags": ["fried"], "items": changed["items"] });
    admin
        .put(&format!("/api/entries/{}", entry["id"]), content)
        .await
        .ok();
    let now = admin.get(&again).await.ok();
    assert_eq!(
        (&now["items"][0]["fat"], &now["items"][0]["flags"]),
        (&json!(30.0), &json!(["fried"]))
    );
    assert_ne!(now["revision"], year["revision"]);
}

#[tokio::test]
async fn a_portion_is_remembered_until_a_new_estimate() {
    let (_world, admin) = World::new().await;
    admin.eat("portion-01", "polévka").await;
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["portion"], 1.0);
    let change = |entry: &Value, portion: Value, kcal: f64| {
        let mut change = entry.clone();
        change["items"][0]["kcal"] = json!(kcal);
        change["items"][0]["grams"] = json!(kcal * 2.0);
        change["portion"] = portion;
        change
    };
    let path = "/api/entries/1";
    for wrong in [0.0, -1.0, 20.1] {
        let refused = admin.put(path, change(&entry, json!(wrong), 160.0)).await;
        assert_eq!(refused.status, 422, "{wrong}");
    }
    let half = admin.put(path, change(&entry, json!(1.50506), 240.0)).await;
    let entry = half.ok();
    assert_eq!(
        (&entry["portion"], &entry["totals"]["kcal"]),
        (&json!(1.5051), &json!(240.0))
    );
    // An older page does not know it.
    let mut silent = change(&entry, Value::Null, 250.0);
    silent.as_object_mut().expect("an entry").remove("portion");
    let entry = admin.put(path, silent).await.ok();
    assert_eq!(entry["portion"], 1.5051);

    let copy = json!({ "key": "portion-02" });
    let copy = admin.post("/api/entries/1/copy", copy).await.ok();
    assert_eq!(copy["portion"], 1.5051);
    let mut partly = entry.clone();
    partly["unknown"] = json!(["smetana"]);
    let entry = admin.put(path, partly).await.ok();
    let again = json!({ "revision": entry["revision"] });
    let running = admin.post("/api/entries/1/analyse", again).await.ok();
    // The old values are still there, and so is what they stand for.
    assert_eq!(
        (&running["portion"], &running["unknown"]),
        (&json!(1.5051), &json!(["smetana"]))
    );
    let entry = admin.finished("entries", &json!(1)).await;
    assert_eq!(entry["unknown"], json!([]), "all of it is estimated anew");
    assert_eq!(
        (&entry["portion"], &entry["totals"]["kcal"]),
        (&json!(1.0), &json!(160.0))
    );

    let new =
        json!({ "key": "portion-03", "portion": 2, "items": [item("rohlík", 90.0, 240.0, 2.0)] });
    assert_eq!(admin.post("/api/entries", new).await.ok()["portion"], 2.0);
    let day = entry["date"].as_str().expect("a date");
    let path = format!("/api/export/json?from={day}&to={day}");
    assert!(admin.get(&path).await.text.contains("rohlík"));
}

#[tokio::test]
async fn a_day_sums_up_each_kind_of_meal() {
    let (world, admin) = World::new().await;
    let day = "2026-03-01";
    let path = format!("/api/days/{day}");
    assert_eq!(admin.get(&path).await.ok()["meals"], json!([]));
    // Written later, but lunch is before dinner.
    for (key, time, fat) in [
        ("kinds-0001", "19:00", 4.0),
        ("kinds-0002", "12:00", 7.1),
        ("kinds-0003", "12:30", 8.2),
    ] {
        let items = json!([item("jídlo", 200.0, 300.0, fat)]);
        write(&admin, key, day, time, items).await;
    }
    world.fake.set(Reply::Status(500));
    for (key, time) in [("kinds-0004", "12:40"), ("kinds-0005", "08:00")] {
        let meta = json!({ "key": key, "note": "něco", "date": day, "time": time });
        let entry = admin.upload("/api/entries/analyse", &meta, None).await.ok();
        admin.finished("entries", &entry["id"]).await;
    }
    let meals = admin.get(&path).await.ok()["meals"].clone();
    let shown: Vec<_> = meals
        .as_array()
        .expect("meals")
        .iter()
        .map(|meal| {
            json!([
                meal["meal"],
                meal["fat_high"],
                meal["missing"],
                meal["verdict"]
            ])
        })
        .collect();
    assert_eq!(
        json!(shown),
        json!([
            ["breakfast", 0.0, 1, null],
            ["lunch", 15.3, 1, null],
            ["dinner", 4.0, 0, null],
        ])
    );

    admin.start_diet().await;
    let meals = admin.get(&path).await.ok()["meals"].clone();
    assert_eq!(meals[0]["verdict"], Value::Null, "nothing is known");
    assert_eq!(
        meals[1]["verdict"],
        json!({
            "level": "avoid", "reason": "15,3 g tuku, limit na jídlo je 15 g.",
            "causes": ["meal"], "portion": 0.75, "meal_so_far": null, "too_fat": true, "alone": null, "said": "too_fat",
        })
    );
    assert_eq!(meals[2]["verdict"]["causes"], json!([]));
}

#[tokio::test]
async fn unknown_values_are_not_zero() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let day = "2026-03-01";
    let bread = json!([item("chléb", 100.0, 250.0, 4.0)]);
    write(&admin, "known-0001", day, "08:00", bread).await;
    world.fake.set(Reply::Status(500));
    for (n, date) in [day, "2026-03-02"].into_iter().enumerate() {
        let meta = json!({ "key": format!("missing-{n}"), "note": "oběd", "date": date });
        let entry = admin.upload("/api/entries/analyse", &meta, None).await.ok();
        admin.finished("entries", &entry["id"]).await;
    }
    let shown = admin.get(&format!("/api/days/{day}")).await.ok();
    assert_eq!(
        (&shown["missing"], &shown["diet"]["missing"]),
        (&json!(1), &json!(1))
    );
    let statistics = admin
        .get("/api/statistics?from=2026-03-01&to=2026-03-31")
        .await
        .ok();
    assert_eq!(statistics["missing"], 2);
    let days = statistics["days"].as_array().expect("days");
    let missing: Vec<_> = days
        .iter()
        .map(|day| (&day["missing"], &day["kcal"]))
        .collect();
    assert_eq!(
        missing,
        [(&json!(1), &json!(250.0)), (&json!(1), &json!(0.0))]
    );
    // Nobody knows enough about any of them, so there is nothing to average.
    let all = &statistics["all"];
    assert_eq!(
        (&all["written"], &all["complete"], &all["average"]),
        (&json!(2), &json!(0), &Value::Null)
    );
}

#[tokio::test]
async fn statistics_say_where_the_fat_came_from() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let mut n = 0;
    let mut eat = async |user: &User, date: &str, name: &str, fat: f64| {
        n += 1;
        let items = json!([
            item(name, 200.0, 500.0, fat),
            item("jablko", 100.0, 50.0, 0.0)
        ]);
        write(user, &format!("source-{n:03}"), date, "12:00", items).await;
    };
    eat(&admin, "2026-03-01", "sýr", 20.0).await;
    eat(&admin, "2026-03-05", "sýr", 25.5).await;
    let fattest = 2;
    eat(&admin, "2026-03-02", "řízek", 40.0).await;
    for (name, fat) in [
        ("a", 5.0),
        ("b", 4.0),
        ("c", 3.0),
        ("d", 2.0),
        ("okurka", 0.0),
    ] {
        eat(&admin, "2026-03-03", name, fat).await;
    }
    // Up to 30 g, but likely nothing, and an estimate that is wide as usual.
    for (key, name, fat, high) in [
        ("wide-0001", "sušenky", 0.0, 30.0),
        ("wide-0002", "e", 4.5, 12.0),
    ] {
        let mut wide = item(name, 60.0, 330.0, fat);
        wide["fat_high"] = json!(high);
        write(&admin, key, "2026-03-04", "12:00", json!([wide])).await;
    }
    eat(&admin, "2026-04-01", "bůček", 90.0).await;
    eat(&eva, "2026-03-03", "husa", 80.0).await;
    let path = "/api/statistics?from=2026-03-01&to=2026-03-31";
    let sources = admin.get(path).await.ok()["fat_sources"].clone();
    assert_eq!(sources.as_array().map(Vec::len), Some(5));
    assert_eq!(
        sources[0],
        json!({ "title": "sýr", "fat": 45.5, "fat_high": 45.5, "count": 2, "incomplete": false,
                "entry": { "id": fattest, "date": "2026-03-05" } })
    );
    assert_eq!(sources[1]["title"], "řízek");
    assert_eq!(
        (
            &sources[2]["title"],
            &sources[2]["fat"],
            &sources[2]["fat_high"]
        ),
        (&json!("sušenky"), &json!(0.0), &json!(30.0))
    );
    assert_eq!(
        (&sources[3]["title"], &sources[4]["title"]),
        (&json!("a"), &json!("e"))
    );
    let empty = "/api/statistics?from=2025-03-01&to=2025-03-31";
    let empty = admin.get(empty).await.ok();
    assert_eq!(
        (&empty["fat_sources"], &empty["all"]["average"]),
        (&json!([]), &Value::Null)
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
    let meal = &recent["meals"][0];
    assert_eq!(meal["entry_id"], copied["id"]);
    assert_eq!(meal["portion"], 1.0);

    // Two portions of the last one, with the values that belong to them.
    let mut double = copied.clone();
    double["portion"] = json!(2);
    double["items"] = json!([item("Sýr", 100.0, 320.0, 24.0)]);
    let path = format!("/api/entries/{}", copied["id"]);
    admin.put(&path, double).await.ok();
    let recent = admin.get("/api/recent").await.ok();
    let meal = &recent["meals"][0];
    assert_eq!(meal["entry_id"], copied["id"]);
    assert_eq!(
        (&meal["portion"], &meal["kcal"]),
        (&json!(2.0), &json!(320.0))
    );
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
    // Without a meal it follows from the time.
    let later = json!({
        "revision": one.ok()["revision"], "date": "2026-03-01", "time": "12:30",
        "title": "Snídaně", "items": entry["items"],
    });
    let moved = admin.put("/api/entries/1", later).await.ok();
    assert_eq!(moved["meal"], "lunch");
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
        format!("2026-03-01;08:00;Snídaně;{safe};{safe};60;150;1;1;1,5;1,5;0;;;;;g;;;;;;")
    );
    assert!(
        lines[2..122]
            .iter()
            .all(|line| line.contains(";\"rýže\";100;130;"))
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
async fn a_full_day_says_so() {
    let (world, admin) = World::new().await;
    let rice = || json!([item("rýže", 100.0, 130.0, 0.3)]);
    let first = write(&admin, "first-001", "2026-03-01", "12:00", rice()).await;
    let other = write(&admin, "other-001", "2026-03-02", "08:00", rice()).await;
    rusqlite::Connection::open(world.database())
        .expect("the database")
        .execute_batch(
            "WITH RECURSIVE n (n) AS (SELECT 2 UNION ALL SELECT n + 1 FROM n WHERE n < 500)
             INSERT INTO entry (user_id, date, time, meal, title, flags)
             SELECT user_id, date, time, meal, title, flags FROM entry, n WHERE id = 1",
        )
        .expect("a full day");
    let day = async || admin.get("/api/days/2026-03-01").await.ok()["entries"].clone();
    assert_eq!(day().await.as_array().map(Vec::len), Some(500));

    let photo = jpeg("", 100);
    // Also at the beginning of the day, where the last entry would disappear.
    let when =
        json!({ "key": "one-more-1", "date": "2026-03-01", "time": "07:00", "items": rice() });
    let path = |id: &Value, what: &str| format!("/api/entries/{id}{what}");
    let days = json!({ "key": "one-more-2", "dates": ["2026-03-03", "2026-03-01"] });
    let mut moved = when.clone();
    moved["revision"] = other["revision"].clone();
    for refused in [
        admin.post("/api/entries", when.clone()).await,
        admin
            .upload("/api/entries/analyse", &when, Some((&photo, &photo)))
            .await,
        admin.post(&path(&other["id"], "/copy"), when.clone()).await,
        admin.post(&path(&other["id"], "/copies"), days).await,
        admin.put(&path(&other["id"], ""), moved).await,
    ] {
        assert_eq!(refused.status, 422, "{}", refused.text);
        assert_eq!(
            refused.message(),
            "Na jeden den jde zapsat nejvýš 60 jídel."
        );
    }
    assert_eq!(day().await.as_array().map(Vec::len), Some(500));
    let third = admin.get("/api/days/2026-03-03").await.ok();
    assert_eq!(third["entries"], json!([]));
    // What is there can still be changed.
    let mut change = when;
    change["revision"] = first["revision"].clone();
    admin.put(&path(&first["id"], ""), change).await.ok();
    // So is what the phone sends again because the answer was lost.
    let again = write(&admin, "first-001", "2026-03-01", "12:00", rice()).await;
    assert_eq!(again["id"], first["id"]);
    let export = "/api/export/csv?from=2026-03-01&to=2026-03-01";
    let rows = admin.get(export).await.text.lines().count();
    assert_eq!(rows, 501);
}

#[tokio::test]
async fn a_day_has_room_for_sixty_new_entries() {
    let (_world, admin) = World::new().await;
    let entry = |n: usize| {
        json!({ "key": format!("one-of-many-{n}"), "date": "2026-03-01", "time": "12:00",
                "items": [item("rýže", 100.0, 130.0, 0.3)] })
    };
    for n in 0..60 {
        admin.post("/api/entries", entry(n)).await.ok();
    }
    let refused = admin.post("/api/entries", entry(60)).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    admin.post("/api/entries", entry(59)).await.ok();
}

#[tokio::test]
async fn no_other_way_writes_more_to_a_full_day() {
    let (world, admin) = World::new().await;
    let full = "2026-03-01";
    let rice = || json!([item("rýže", 100.0, 130.0, 0.3)]);
    let other = write(&admin, "other-001", "2026-03-02", "08:00", rice()).await;
    let id = other["id"].clone();
    let meal = json!({ "key": "meal-0001", "entry_id": id });
    let meal = admin.post("/api/meals", meal).await.ok();
    let recipe = json!({ "key": "recipe-01", "title": "Rizoto", "items": rice(),
                         "unknown": [], "portions": 4 });
    let recipe = admin.post("/api/meals", recipe).await.ok();
    world.fake.set(Reply::Json(
        json!({ "dishes": [dish("Polévka", 5.0, &[])] }),
    ));
    let query = admin.ask("asked-0001", "polévka").await;
    let query = admin.finished("queries", &query["id"]).await;
    for n in 0..60 {
        write(&admin, &format!("one-of-{n}"), full, "12:00", rice()).await;
    }

    let when = |key: &str| json!({ "key": key, "date": full, "time": "13:00" });
    let photo = jpeg("", 100);
    let photos = async |key: &str| {
        let when = when(key);
        let sent = admin.upload("/api/entries/analyse", &when, Some((&photo, &photo)));
        sent.await
    };
    let dish = json!({ "key": "dish-0001", "revision": query["revision"], "date": full });
    let several = json!({ "key": "copies-01", "dates": ["2026-03-03", full] });
    let mut moved = other.clone();
    moved["date"] = json!(full);
    for refused in [
        admin
            .post(&format!("/api/entries/{id}/copy"), when("copy-0001"))
            .await,
        admin
            .post(&format!("/api/entries/{id}/copies"), several)
            .await,
        admin
            .post(&format!("/api/meals/{}/eat", meal["id"]), when("meal-0002"))
            .await,
        admin
            .post(
                &format!("/api/meals/{}/eat", recipe["id"]),
                when("recipe-02"),
            )
            .await,
        admin
            .post(&format!("/api/queries/{}/dishes/0/eat", query["id"]), dish)
            .await,
        // More photos at once come one after another.
        photos("photo-0001").await,
        photos("photo-0002").await,
        admin.put(&format!("/api/entries/{id}"), moved).await,
    ] {
        assert_eq!(refused.status, 422, "{}", refused.text);
        assert_eq!(
            refused.message(),
            "Na jeden den jde zapsat nejvýš 60 jídel."
        );
    }
    let day = admin.get(&format!("/api/days/{full}")).await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(60));
    let day = admin.get("/api/days/2026-03-03").await.ok();
    assert_eq!(day["entries"], json!([]), "all copies or none");
}

#[tokio::test]
async fn names_of_one_entry_are_not_too_long_together() {
    let (world, admin) = World::new().await;
    let entry = |key: &str, name: &str| {
        let name = |n| format!("{n:02}{}", name.repeat(98));
        let items: Vec<_> = (0..30).map(|n| item(&name(n), 10.0, 13.0, 0.1)).collect();
        json!({ "key": key, "date": "2026-03-01", "time": "12:00", "items": items })
    };
    // Names of a hundred letters pass, also when some have two bytes.
    let mut czech = entry("long-name-1", "a");
    czech["items"][0]["name"] = json!("ž".repeat(100));
    let written = admin.post("/api/entries", czech).await.ok();
    let refused = admin.post("/api/entries", entry("long-name-2", "🍞")).await;
    assert_eq!(refused.status, 422);
    assert!(refused.message().contains("Zkrať"), "{}", refused.text);
    let unknown: Vec<_> = (0..30)
        .map(|n| format!("{n:02}{}", "🍞".repeat(98)))
        .collect();
    let mut more = entry("long-name-3", "a");
    more["unknown"] = json!(unknown);
    assert_eq!(admin.post("/api/entries", more).await.status, 422);
    let mut recipe = entry("long-name-4", "🍞");
    recipe["title"] = json!("Chleba");
    recipe["unknown"] = json!([]);
    recipe["portions"] = json!(4);
    let refused = admin.post("/api/meals", recipe).await;
    assert!(refused.message().contains("Zkrať"), "{}", refused.text);

    // One of an older version still goes to another time.
    let old = "UPDATE item SET name = printf('%02d', position) || replace(printf('%98c', ' '), ' ', '🍞')";
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    assert_eq!(database.execute(old, []), Ok(30));
    let path = format!("/api/entries/{}", written["id"]);
    let mut shown = admin.get(&path).await.ok();
    shown["time"] = json!("13:00");
    let moved = admin.put(&path, shown).await.ok();
    assert_eq!(moved["time"], "13:00");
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

#[tokio::test]
async fn an_entry_is_not_from_the_far_future_or_past() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(
        json!({ "dishes": [dish("Polévka", 5.0, &[])] }),
    ));
    let query = admin.ask("dates-0002", "polévka").await["id"].clone();
    let query = admin.finished("queries", &query).await;
    let own = json!({ "key": "dates-0001", "items": [item("chléb", 60.0, 250.0, 1.0)] });
    let entry = admin.post("/api/entries", own).await.ok();
    let today: Date = entry["date"]
        .as_str()
        .expect("a date")
        .parse()
        .expect("ISO");
    let id = entry["id"].as_i64().expect("an id");
    let path = format!("/api/entries/{id}");
    let eat = format!("/api/queries/{}/dishes/0/eat", query["id"]);

    let requests = |key: &str, date: Date| {
        let items = json!([item("rohlík", 60.0, 280.0, 3.0)]);
        [
            (
                "POST",
                "/api/entries".to_owned(),
                json!({ "key": key, "date": date, "items": items }),
            ),
            (
                "POST",
                format!("{path}/copy"),
                json!({ "key": format!("{key}-copy"), "date": date }),
            ),
            (
                "POST",
                eat.clone(),
                json!({ "revision": query["revision"], "date": date }),
            ),
            (
                "PUT",
                path.clone(),
                json!({
                    "revision": entry["revision"], "date": date, "time": "10:00", "meal": "lunch",
                    "title": "Rohlík", "items": items,
                }),
            ),
        ]
    };
    // Midnight may pass during the test, so not exactly the first refused day.
    let refused = [
        today + 9_i32.days(),
        Date::MAX,
        Date::constant(1999, 12, 31),
        Date::constant(206, 3, 1),
    ];
    for (n, date) in refused.into_iter().enumerate() {
        for (method, path, body) in requests(&format!("refused-{n}"), date) {
            let answer = admin.call(method, &path, body).await;
            assert_eq!(
                answer.status, 422,
                "{method} {path} {date}: {}",
                answer.text
            );
            assert!(answer.message().starts_with("Datum je"), "{}", answer.text);
        }
        let meta = json!({ "key": format!("upload-{n}"), "note": "chléb", "date": date });
        let answer = admin.upload("/api/entries/analyse", &meta, None).await;
        assert_eq!(answer.status, 422, "{}", answer.text);
    }
    // The clock of the server may be some days behind that of the phone.
    let ahead = today + 3_i32.days();
    let [(method, path, body), ..] = requests("ahead-001", ahead);
    assert_eq!(
        admin.call(method, &path, body).await.ok()["date"],
        json!(ahead)
    );
    // Nothing else was stored, and tomorrow is fine everywhere.
    let tomorrow = today + 1_i32.day();
    let meta = json!({ "key": "upload-good", "note": "chléb", "date": tomorrow });
    admin.upload("/api/entries/analyse", &meta, None).await.ok();
    for (method, path, body) in requests("tomorrow-1", tomorrow) {
        assert_eq!(
            admin.call(method, &path, body).await.ok()["date"],
            json!(tomorrow)
        );
    }
    let day = admin.get(&format!("/api/days/{tomorrow}")).await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(5));
}

/// Another phone may have changed what the wrong value is about.
#[tokio::test]
async fn an_old_page_is_told_so_before_its_values_are_judged() {
    let (world, admin) = World::new().await;
    let per_100 = json!({ "kcal": 300, "protein": 20, "carbs": 1, "fat": 24 });
    let food = json!({ "name": "Sýr", "per_100": per_100 });
    admin.post("/api/foods", food).await.ok();
    let items = json!([item("rohlík", 60.0, 170.0, 2.0)]);
    let entry = write(&admin, "old-page-1", "2026-03-01", "08:00", items).await;
    let meal = json!({ "key": "old-page-2", "entry_id": entry["id"] });
    let meal = admin.post("/api/meals", meal).await.ok();
    let trouble = json!({ "key": "old-page-3" });
    let trouble = admin.post("/api/troubles", trouble).await.ok();
    let menu = json!({ "dishes": [dish("Salát", 6.0, &[])] });
    world.fake.set(Reply::Json(menu));
    let query = admin.ask("old-page-4", "menu").await;
    let query = admin.finished("queries", &query["id"]).await;

    let bad_item = json!([item("", 1.0, 1.0, 1.0)]);
    let far = "2199-01-01";
    for (method, path, body, revision) in [
        (
            "PUT",
            "/api/profile".to_owned(),
            json!({ "profile": { "height_cm": 5 } }),
            0,
        ),
        (
            "PUT",
            "/api/profile".to_owned(),
            json!({ "profile": { "birth_year": 2099 } }),
            0,
        ),
        (
            "PUT",
            "/api/foods/1".to_owned(),
            json!({ "name": "", "per_100": per_100 }),
            1,
        ),
        (
            "PUT",
            format!("/api/entries/{}", entry["id"]),
            json!({ "title": "x", "date": far, "time": "08:00", "items": bad_item, "flags": [] }),
            1,
        ),
        (
            "PUT",
            format!("/api/meals/{}", meal["id"]),
            json!({ "title": "x", "items": bad_item, "flags": [] }),
            1,
        ),
        (
            "PUT",
            format!("/api/troubles/{}", trouble["id"]),
            json!({ "date": far, "strength": 9, "hours": null, "note": "" }),
            1,
        ),
        (
            "POST",
            format!("/api/queries/{}/dishes/0/eat", query["id"]),
            json!({ "date": far, "portion": -1 }),
            query["revision"].as_i64().expect("a revision"),
        ),
    ] {
        for (revision, status) in [(revision + 1, 409), (revision, 422)] {
            let mut body = body.clone();
            body["revision"] = json!(revision);
            let answer = admin.call(method, &path, body).await;
            assert_eq!(answer.status, status, "{path}: {}", answer.text);
        }
    }
}

#[tokio::test]
async fn an_export_that_breaks_off_does_not_look_whole() {
    let (world, admin) = World::new().await;
    for n in 0..120 {
        let items = json!([item("rýže", 100.0, 130.0, 0.3)]);
        write(
            &admin,
            &format!("broken-{n:04}"),
            ["2026-03-01", "2026-03-02", "2026-03-03"][n / 40],
            "12:00",
            items,
        )
        .await;
    }
    let address = world.listen(food::server::Limits::default()).await;
    let download = async || {
        let mut stream = TcpStream::connect(address).await.expect("connected");
        let request = format!(
            "GET /api/export/csv?from=2026-03-01&to=2026-03-03 HTTP/1.1\r\nHost: test\r\n\
             Connection: close\r\nCookie: {}\r\n\r\n",
            admin.cookies
        );
        stream.write_all(request.as_bytes()).await.expect("sent");
        let mut answer = Vec::new();
        // It may also end by a reset.
        let _ = stream.read_to_end(&mut answer).await;
        String::from_utf8_lossy(&answer).to_lowercase()
    };
    const END: &str = "\r\n0\r\n\r\n";
    let whole = download().await;
    assert!(whole.contains("transfer-encoding: chunked") && whole.ends_with(END));

    let other = rusqlite::Connection::open(world.database()).expect("the database");
    let spoil = "UPDATE entry SET flags = '[\"?\"]' WHERE id = 110";
    assert_eq!(other.execute(spoil, []), Ok(1));
    let broken = download().await;
    assert!(broken.starts_with("http/1.1 200") && broken.contains("rýže"));
    assert!(broken.contains("transfer-encoding: chunked") && !broken.ends_with(END));
}

#[tokio::test]
async fn a_harmless_food_is_judged_by_itself_in_a_meal_over_the_limit() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let write = async |time: &str, fat: f64, flags: Value| {
        let entry = json!({
            "key": format!("alone-{}", time.replace(':', "-")), "date": "2026-03-01", "time": time,
            "meal": "afternoon_snack", "flags": flags, "items": [item("jídlo", 300.0, 300.0, fat)],
        });
        admin.post("/api/entries", entry).await.ok()["verdict"].clone()
    };
    let fried = write("14:00", 60.0, json!(["fried"])).await;
    assert_eq!(
        (&fried["too_fat"], &fried["alone"]),
        (&json!(true), &Value::Null)
    );
    let soup = write("14:10", 4.0, json!([])).await;
    let own = json!({ "level": "ok", "reason": "Asi 4 g tuku.", "causes": [] });
    assert_eq!(soup["alone"]["level"], own["level"], "{soup}");
    assert_eq!(soup["alone"]["causes"], own["causes"]);
    // The one word that the page and the notifications say.
    assert_eq!(
        (&soup["said"], &fried["said"]),
        (&json!("fine_alone"), &json!("too_fat"))
    );
    assert_eq!(
        (&soup["level"], &soup["too_fat"]),
        (&json!("avoid"), &json!(false))
    );
    let unknown = write("14:20", 4.0, Value::Null).await;
    assert_eq!(unknown["alone"]["causes"], json!(["unknown_flags"]));
    // The meal stays what it was.
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["meals"][0]["verdict"]["level"], "avoid");
}

#[tokio::test]
async fn a_deletion_that_waited_spares_what_was_changed_since() {
    let (_world, admin) = World::new().await;
    let new = |key: &str| json!({ "key": key, "items": [item("chléb", 60.0, 150.0, 1.0)] });
    let entry = admin.post("/api/entries", new("changed-01")).await.ok();
    let path = format!("/api/entries/{}", entry["id"]);
    admin.post(&format!("{path}/trouble"), json!({})).await.ok();
    let change = json!({ "revision": 1, "date": entry["date"], "time": entry["time"],
        "title": "Chléb", "flags": [], "items": [item("chléb", 90.0, 225.0, 2.0)] });
    admin.put(&path, change).await.ok();
    let late = admin.delete(&format!("{path}?revision=1")).await;
    assert_eq!(late.status, 409);
    assert_eq!(late.json()["code"], "entry_changed");
    let kept = admin.get(&path).await.ok();
    assert_eq!(kept["title"], "Chléb");
    assert_eq!(kept["trouble"]["entry_id"], entry["id"]);
    let path = format!("{path}?revision={}", kept["revision"]);
    assert_eq!(admin.delete(&path).await.status, 204);
    assert_eq!(admin.delete(&path).await.status, 404);
}
