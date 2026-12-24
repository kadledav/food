//! Losing weight: energy, the balance of a week, the trend of the weight.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{Reply, User, World, dish, item};

async fn today(user: &User) -> Date {
    let session = user.get("/api/session").await.ok();
    let today = session["today"].as_str().expect("a day");
    today.parse().expect("a date")
}

async fn eat(user: &User, day: Date, time: &str, kcal: f64, fat: f64) -> Value {
    let entry = json!({
        "key": format!("{day}-{}", time.replace(':', "-")), "date": day, "time": time, "flags": [],
        "items": [item("jídlo", 500.0, kcal, fat)],
    });
    user.post("/api/entries", entry).await.ok()
}

/// 1800 kcal and 60 g of fat a day.
async fn set_target(user: &User, diet: bool) {
    let shown = user.get("/api/profile").await.ok();
    let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": diet } });
    let change = json!({ "revision": shown["revision"], "profile": profile });
    user.put("/api/profile", change).await.ok();
}

#[tokio::test]
async fn a_dish_is_judged_by_the_portion_that_was_eaten() {
    let (world, admin) = World::new().await;
    set_target(&admin, true).await;
    let today = today(&admin).await;
    // 25 g of fat are left, which is less than the limit of a day.
    eat(&admin, today, "07:00", 500.0, 25.0).await;
    let menu = json!({ "dishes": [dish("Svíčková", 24.0, &[]), dish("Salát", 6.0, &[])] });
    world.fake.set(Reply::Json(menu));
    let query = admin.ask("query-0001", "co z toho?").await;
    let query = admin.finished("queries", &query["id"]).await;
    let titles = |query: &Value| [0, 1].map(|n| query["dishes"][n]["title"].clone());
    assert_eq!(titles(&query), ["Salát", "Svíčková"]);
    assert_eq!(
        query["energy"],
        json!({ "target": 1800.0, "eaten": 500.0, "left": 1300.0, "missing": 0 })
    );
    let sauce = &query["dishes"][1];
    assert_eq!(sauce["verdict"]["level"], "careful");
    assert_eq!(sauce["verdict"]["portion"], 0.5);
    assert_eq!(sauce["written"], Value::Null);
    // 308 kcal.
    assert_eq!(sauce["after"], json!({ "fat": 1.0, "kcal": 992.0 }));

    let path = format!("/api/queries/{}", query["id"]);
    let eating = |portion: f64| json!({ "revision": query["revision"], "portion": portion });
    let position = &sauce["position"];
    let eat_path = format!("{path}/dishes/{position}/eat");
    assert_eq!(admin.post(&eat_path, eating(0.0)).await.status, 422);
    let entry = admin.post(&eat_path, eating(0.5)).await.ok();
    assert_eq!(
        (&entry["portion"], &entry["totals"]["fat_high"]),
        (&json!(0.5), &json!(12.0))
    );
    let shown = admin.get(&path).await.ok();
    assert_eq!(titles(&shown), ["Salát", "Svíčková"], "nothing moves");
    let sauce = &shown["dishes"][1];
    assert_eq!(sauce["written"]["portion"], 0.5);
    assert_eq!(sauce["written"]["totals"], entry["totals"]);
    assert_eq!(sauce["totals"]["fat_high"], 24.0, "the whole dish stays");
    let verdict = &sauce["verdict"];
    assert_eq!(verdict["portion"], Value::Null);
    assert!(
        verdict["reason"]
            .as_str()
            .is_some_and(|r| r.contains("12 g")),
        "{verdict}"
    );
    assert_eq!(sauce["after"], json!({ "fat": 13.0, "kcal": 1146.0 }));
    assert_eq!(entry["after"], sauce["after"]);

    // A later change in the diary counts too: the whole one after all.
    let whole = json!({
        "revision": entry["revision"], "date": entry["date"], "time": entry["time"],
        "meal": entry["meal"], "title": entry["title"], "flags": ["cream"], "portion": 1,
        "items": [item("svíčková", 300.0, 308.0, 24.0)],
    });
    let entry = format!("/api/entries/{}", entry["id"]);
    admin.put(&entry, whole).await.ok();
    let sauce = admin.get(&path).await.ok()["dishes"][1].clone();
    assert_eq!(sauce["verdict"]["level"], "avoid");
    assert_eq!(sauce["verdict"]["causes"], json!(["meal", "flags"]));
    // Deleted, it is a dish of the menu again.
    admin.delete(&entry).await;
    assert_eq!(admin.get(&path).await.ok(), query);
}

#[tokio::test]
async fn a_day_tells_what_energy_is_left() {
    let (world, admin) = World::new().await;
    let day = Date::constant(2026, 3, 1);
    let path = "/api/days/2026-03-01";
    let entry = eat(&admin, day, "08:00", 600.0, 10.0).await;
    assert_eq!(entry["after"], json!({ "fat": null, "kcal": null }));
    assert_eq!(admin.get(path).await.ok()["energy"], Value::Null);
    set_target(&admin, false).await;
    eat(&admin, day, "12:00", 900.0, 20.0).await;
    world.fake.set(Reply::Status(500));
    let meta = json!({ "key": "unknown-01", "note": "něco", "date": day, "time": "13:00" });
    let unknown = admin.upload("/api/entries/analyse", &meta, None).await.ok();
    assert_eq!(unknown["after"], Value::Null);
    let shown = admin.get(path).await.ok();
    assert_eq!(
        shown["energy"],
        json!({ "target": 1800.0, "eaten": 1500.0, "left": 300.0, "missing": 1 })
    );
    let first = &shown["entries"][0];
    assert_eq!(first["after"], json!({ "fat": null, "kcal": 300.0 }));
    assert_eq!(first["verdict"], Value::Null, "energy is no reason for one");
    eat(&admin, day, "19:00", 900.0, 5.0).await;
    let energy = admin.get(path).await.ok()["energy"].clone();
    assert_eq!(
        (&energy["eaten"], &energy["left"]),
        (&json!(2400.0), &json!(0.0))
    );
}

#[tokio::test]
async fn a_week_counts_only_complete_days() {
    let (world, admin) = World::new().await;
    let whole = async |day: i8, kcal: f64| {
        let day = Date::constant(2026, 3, day);
        eat(&admin, day, "08:00", kcal / 2.0, 20.0).await;
        eat(&admin, day, "12:00", kcal / 2.0, 20.0).await;
    };
    let week = async |date: &str| admin.get(&format!("/api/weeks/{date}")).await.ok();
    let empty = week("2026-03-08").await;
    assert_eq!(
        empty,
        json!({ "from": "2026-03-02", "to": "2026-03-08", "days": 0, "energy": null, "fat": null,
                "low_days": 0 })
    );
    whole(1, 5000.0).await;
    whole(2, 1700.0).await;
    whole(3, 2600.0).await;
    // Only a breakfast, and a day with something unknown.
    eat(&admin, Date::constant(2026, 3, 4), "08:00", 300.0, 1.0).await;
    whole(5, 1500.0).await;
    world.fake.set(Reply::Status(500));
    let meta = json!({ "key": "unknown-01", "note": "něco", "date": "2026-03-05" });
    admin.upload("/api/entries/analyse", &meta, None).await.ok();
    let without = week("2026-03-08").await;
    assert_eq!(
        (&without["days"], &without["energy"]),
        (&json!(2), &Value::Null)
    );
    set_target(&admin, false).await;
    let shown = week("2026-03-08").await;
    assert_eq!(
        shown["energy"],
        json!({ "eaten": 4300.0, "target": 3600.0, "difference": 700.0 })
    );
    assert_eq!(
        shown["fat"],
        json!({ "eaten": 80.0, "target": 120.0, "difference": -40.0 })
    );
    set_target(&admin, true).await;
    assert_eq!(week("2026-03-08").await["fat"]["target"], 100.0);

    for day in [6, 7, 8] {
        whole(day, 1000.0).await;
    }
    let low = week("2026-03-08").await;
    assert_eq!((&low["days"], &low["low_days"]), (&json!(5), &json!(3)));
    assert_eq!(week("2026-03-07").await["low_days"], 0);

    // Today is not over.
    let today = today(&admin).await;
    let shown = week(&today.to_string()).await;
    assert_eq!(shown["to"], json!(today - 1_i32.day()));
    assert_eq!(week("9999-12-31").await, shown);

    let eva = world.user(&admin, "eva").await;
    let foreign = eva.get("/api/weeks/2026-03-08").await.ok();
    assert_eq!(foreign["days"], 0);
}

#[tokio::test]
async fn the_trend_of_the_weight_leads_to_an_estimate() {
    let (world, admin) = World::new().await;
    let today = today(&admin).await;
    let from = today - 40_i32.days();
    let path = format!("/api/weights/trend?from={from}&to={today}");
    let nothing = admin.get(&path).await.ok();
    assert_eq!(nothing, json!({ "points": [], "now": null, "goal": null }));
    // Half a kilogram a week, every second day.
    let weigh = async |ago: i32| {
        let day = today - ago.days();
        let kg = 80.0 + f64::from(ago) * 0.5 / 7.0;
        let path = format!("/api/weights/{day}");
        assert_eq!(admin.put(&path, json!({ "kg": kg })).await.status, 204);
    };
    weigh(2).await;
    let goal = |kg: f64| {
        json!({ "height_cm": 180, "birth_year": 1990, "sex": "male", "activity": "light",
                "goal": "lose", "pace": 0.5, "target_weight_kg": kg })
    };
    let put = async |profile: Value| {
        let revision = admin.get("/api/profile").await.ok()["revision"].clone();
        let change = json!({ "revision": revision, "profile": profile });
        admin.put("/api/profile", change).await
    };
    let set = put(goal(77.0)).await.ok();
    assert_eq!(set["profile"]["pace"], 0.5);
    let few = admin.get(&path).await.ok();
    assert_eq!(few["now"]["per_week"], Value::Null);
    let reason = &few["goal"]["reason"];
    assert_eq!(
        (&few["goal"]["estimate"], &reason["code"]),
        (&Value::Null, &json!("few_data"))
    );
    assert!(
        reason["message"]
            .as_str()
            .is_some_and(|m| m.contains("4 vážení")),
        "{reason}"
    );

    for ago in (0..60).step_by(2) {
        weigh(ago).await;
    }
    let shown = admin.get(&path).await.ok();
    let points = shown["points"].as_array().expect("points");
    assert_eq!(points.len(), 21);
    for point in points {
        let off = point["trend"].as_f64().expect("a trend") - point["kg"].as_f64().expect("kg");
        assert!(off.abs() < 0.15, "{point}");
    }
    assert_eq!(points[20]["trend"], shown["now"]["trend"]);
    let per_week = shown["now"]["per_week"].as_f64().expect("a change");
    assert!((-0.52..=-0.45).contains(&per_week), "{per_week}");
    let estimate = &shown["goal"]["estimate"];
    let day = |name: &str| -> Date {
        let day = estimate[name].as_str().expect("a day");
        day.parse().expect("a date")
    };
    // Exactly in 42 days.
    assert!(day("from") > today + 20_i32.days() && day("from") < today + 42_i32.days());
    assert!(day("to") > today + 42_i32.days() && day("to") < today + 90_i32.days());

    // BMI 18.5 is 59.94 kg.
    let refused = put(goal(59.9)).await;
    assert_eq!(refused.status, 422);
    assert!(
        refused.message().contains("aspoň 60 kg"),
        "{}",
        refused.text
    );
    put(goal(60.0)).await.ok();
    for wrong in [
        json!({ "target_weight_kg": 70 }),
        json!({ "pace": 1 }),
        json!({ "height_cm": 180, "target_weight_kg": 401 }),
    ] {
        assert_eq!(put(wrong.clone()).await.status, 422, "{wrong}");
    }
    let long = format!("/api/weights/trend?from=2020-01-01&to={today}");
    assert_eq!(admin.get(&long).await.status, 422);
    let eva = world.user(&admin, "eva").await;
    assert_eq!(eva.get(&path).await.ok(), nothing);
}
