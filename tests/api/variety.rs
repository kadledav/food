//! How varied the food of whole days was.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{User, World};

/// A Monday, long before today.
const MONDAY: Date = Date::constant(2026, 3, 2);
const TWO_WEEKS: &str = "/api/nourishment?from=2026-03-02&to=2026-03-15";

fn day(n: i32) -> Date {
    MONDAY.checked_add(n.days()).expect("a date")
}

/// An entry with items of these names and grams, each of at most 300 kcal with
/// 3 g of fat, and with so much fiber in the first one.
async fn eat(user: &User, day: Date, time: &str, items: &[(&str, f64)], fiber: f64) -> Value {
    let item = |(at, (name, grams)): (usize, &(&str, f64))| {
        let kcal = f64::min(300.0, grams * 5.0);
        json!({ "name": name, "grams": grams, "kcal": kcal, "protein": 2, "carbs": 3, "fat": 3,
                "fiber": if at == 0 { fiber } else { 0.0 } })
    };
    let entry = json!({
        "key": format!("{day}-{}", time.replace(':', "-")), "date": day, "time": time,
        "title": items[0].0, "flags": [],
        "items": items.iter().enumerate().map(item).collect::<Vec<_>>(),
    });
    user.post("/api/entries", entry).await.ok()
}

/// 1800 kcal a day, so 25 g of fiber.
async fn set_target(user: &User, diet: bool) {
    let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": diet } });
    let change = json!({ "revision": 0, "profile": profile });
    user.put("/api/profile", change).await.ok();
}

/// Over 1500 kcal with chicken, vegetables and fruit, and with so much fiber.
async fn chicken_day(user: &User, day: Date, fiber: f64) {
    eat(
        user,
        day,
        "07:00",
        &[("Rohlík", 90.0), ("Eidam", 40.0)],
        0.0,
    )
    .await;
    let lunch = [("Kuře s rýží", 400.0), ("Rajče", 80.0)];
    eat(user, day, "12:00", &lunch, fiber).await;
    let dinner = [("Těstoviny s brokolicí", 300.0), ("Jablko", 150.0)];
    eat(user, day, "18:30", &dinner, 0.0).await;
}

async fn answer(user: &User) -> Value {
    user.get(TWO_WEEKS).await.ok()
}

fn days_of(variety: &Value, group: &str) -> Value {
    let groups = variety["groups"].as_array().expect("groups");
    let found = groups.iter().find(|one| one["group"] == group);
    found.expect("the group")["days"].clone()
}

#[tokio::test]
async fn with_few_whole_days_nothing_is_known() {
    let (_world, admin) = World::new().await;
    for n in 0..4 {
        chicken_day(&admin, day(n), 0.0).await;
    }
    // A day that is not whole.
    eat(&admin, day(4), "12:00", &[("Losos", 200.0)], 0.0).await;
    let few = json!({ "days": 4, "enough": false, "groups": null, "plants": null,
                      "unknown_share": null, "unclear": null, "says": null,
                      "repeated": null });
    assert_eq!(answer(&admin).await["variety"], few);

    chicken_day(&admin, day(5), 0.0).await;
    let shown = answer(&admin).await;
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["days"], &variety["enough"]),
        (&json!(5), &json!(true))
    );
    let groups = variety["groups"].as_array().expect("groups");
    let names: Vec<_> = groups.iter().map(|one| &one["group"]).collect();
    let all = [
        "vegetables",
        "fruit",
        "legumes",
        "nuts",
        "dairy",
        "eggs",
        "fish",
        "meat",
        "sides",
    ];
    assert_eq!(names, all);
    assert_eq!(days_of(variety, "vegetables"), 5);
    assert_eq!(days_of(variety, "fish"), 0, "not on a whole day");
    // Tomatoes, broccoli and apples.
    assert_eq!(variety["plants"], 3);
    assert_eq!(variety["says"], Value::Null);
}

/// It says neither what is missing nor what to eat, with a trouble or without.
#[tokio::test]
async fn it_describes_and_never_advises() {
    let (world, admin) = World::new().await;
    set_target(&admin, true).await;
    for n in 0..14 {
        chicken_day(&admin, day(n), 25.0).await;
    }
    for days in [20, 21] {
        eat(&admin, day(-days), "18:00", &[("Treska", 150.0)], 0.0).await;
    }
    let shown = answer(&admin).await["variety"].clone();
    assert_eq!(days_of(&shown, "fish"), 0);
    assert_eq!(shown["says"], "repeated");
    assert_eq!(shown["repeated"], json!({ "food": "kuře", "days": 14 }));
    let keys: Vec<_> = shown.as_object().expect("an object").keys().collect();
    let known = [
        "days",
        "enough",
        "groups",
        "plants",
        "repeated",
        "says",
        "unclear",
        "unknown_share",
    ];
    assert_eq!(
        BTreeSet::from_iter(keys.iter().map(|key| key.as_str())),
        BTreeSet::from(known)
    );

    let entry = eat(&admin, day(-30), "12:00", &[("Losos", 150.0)], 0.0).await;
    let trouble = format!("/api/entries/{}/trouble", entry["id"]);
    admin.post(&trouble, json!({})).await.ok();
    assert_eq!(
        answer(&admin).await["variety"],
        shown,
        "troubles are not read"
    );
    // Neither on paper nor for anybody else.
    let report = admin.get("/api/report?from=2026-03-02&to=2026-03-15").await;
    assert_eq!(report.ok()["nourishment"]["variety"], Value::Null);
    let eva = world.user(&admin, "eva").await;
    assert_eq!(answer(&eva).await["variety"]["days"], 0);
}

#[tokio::test]
async fn after_too_little_food_nothing_is_said() {
    let (_world, admin) = World::new().await;
    set_target(&admin, false).await;
    for n in 0..11 {
        chicken_day(&admin, day(n), 25.0).await;
    }
    for days in [20, 21] {
        eat(&admin, day(-days), "18:00", &[("Treska", 150.0)], 0.0).await;
    }
    // 600 kcal, three days in a row.
    for n in 11..14 {
        eat(&admin, day(n), "08:00", &[("Rohlík", 90.0)], 0.0).await;
        eat(&admin, day(n), "18:00", &[("Kuřecí prsa", 90.0)], 0.0).await;
    }
    let shown = answer(&admin).await;
    assert_eq!(shown["too_little"], true);
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["days"], &variety["says"]),
        (&json!(14), &Value::Null)
    );
    assert_eq!(days_of(variety, "fish"), 0);
}

#[tokio::test]
async fn days_before_the_period_do_not_count() {
    let (_world, admin) = World::new().await;
    for n in 0..14 {
        chicken_day(&admin, day(n), 0.0).await;
    }
    for n in -4..0 {
        chicken_day(&admin, day(n), 0.0).await;
        eat(&admin, day(n), "15:00", &[("Losos", 100.0)], 0.0).await;
    }
    let shown = answer(&admin).await;
    let variety = &shown["variety"];
    assert_eq!(variety["days"], 14);
    assert_eq!(days_of(variety, "fish"), 0);
    assert_eq!(days_of(variety, "sides"), 14);
}
