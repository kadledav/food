//! Fiber, protein and regular meals over days that are whole.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::products::{Say, YOGURT, product};
use crate::world::{User, World};

/// A Monday, long before today.
const MONDAY: Date = Date::constant(2026, 3, 2);
const WEEK: &str = "/api/nourishment?from=2026-03-02&to=2026-03-08";

fn day(n: i32) -> Date {
    MONDAY.checked_add(n.days()).expect("a date")
}

struct Food {
    title: &'static str,
    kcal: f64,
    fat: f64,
    fiber: f64,
    flags: Value,
}

fn food(title: &'static str, kcal: f64, fat: f64, fiber: f64) -> Food {
    let flags = json!([]);
    Food {
        title,
        kcal,
        fat,
        fiber,
        flags,
    }
}

async fn eat(user: &User, day: Date, time: &str, food: &Food) -> Value {
    eat_as(user, day, time, None, food).await
}

/// Without a kind of meal it is the usual one of that time.
async fn eat_as(user: &User, day: Date, time: &str, meal: Option<&str>, food: &Food) -> Value {
    let item = json!({ "name": food.title, "grams": 400, "kcal": food.kcal, "protein": 20,
                       "carbs": 60, "fat": food.fat, "fiber": food.fiber });
    let entry = json!({
        "key": format!("{day}-{}", time.replace(':', "-")), "date": day, "time": time,
        "title": food.title, "flags": food.flags, "items": [item], "meal": meal,
    });
    user.post("/api/entries", entry).await.ok()
}

/// 1800 kcal a day, so 25 g of fiber; with the diet 15 g of fat a meal.
async fn set_target(user: &User) {
    let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": true } });
    let change = json!({ "revision": 0, "profile": profile });
    user.put("/api/profile", change).await.ok();
}

/// 1500 kcal, 9 g of fiber and 60 g of protein.
async fn whole_day(user: &User, day: Date) {
    eat(user, day, "07:00", &food("Rohlík", 300.0, 3.0, 2.0)).await;
    eat(user, day, "12:00", &food("Těstoviny", 700.0, 14.0, 4.0)).await;
    eat(user, day, "18:30", &food("Ryba", 500.0, 9.0, 3.0)).await;
}

async fn week(user: &User) -> Value {
    user.get(WEEK).await.ok()
}

#[tokio::test]
async fn only_whole_days_count_and_a_gap_is_no_hunger() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    set_target(&admin).await;
    let empty = week(&admin).await;
    assert_eq!(
        (&empty["days"], &empty["enough"], &empty["idea"]),
        (&json!(0), &json!(false), &Value::Null)
    );

    whole_day(&admin, day(0)).await;
    whole_day(&admin, day(1)).await;
    let few = week(&admin).await;
    assert_eq!(few["days"], 2);
    for unknown in [&few["fiber"]["average"], &few["protein"]["average"]] {
        assert_eq!(unknown, &Value::Null);
    }
    assert_eq!((&few["night"], &few["pause"]), (&Value::Null, &Value::Null));

    // Nothing on Wednesday, only a lunch on Thursday, no lunch on Saturday.
    eat(&admin, day(3), "12:00", &food("Čočka", 600.0, 5.0, 15.0)).await;
    whole_day(&admin, day(4)).await;
    eat(&admin, day(5), "08:00", &food("Rohlík", 700.0, 3.0, 2.0)).await;
    eat(&admin, day(5), "19:30", &food("Ryba", 800.0, 9.0, 3.0)).await;
    eat(&admin, day(5), "22:00", &food("Čaj", 0.0, 0.0, 0.0)).await;
    eat(&admin, day(6), "06:00", &food("Čaj", 0.0, 0.0, 0.0)).await;
    whole_day(&admin, day(6)).await;
    let shown = week(&admin).await;
    assert_eq!(
        (&shown["days"], &shown["enough"]),
        (&json!(5), &json!(true))
    );
    let fiber = &shown["fiber"];
    // 4 times 9 g and 5 g; the lentils were on a day that is not whole.
    assert_eq!(
        (&fiber["average"], &fiber["target"], &fiber["maybe_missing"]),
        (&json!(8.2), &json!(25.0), &json!(0))
    );
    assert_eq!(fiber["sources"][0]["title"], "Těstoviny");
    assert_eq!(fiber["sources"][0]["count"], 4);
    assert_eq!(fiber["sources"].as_array().map(Vec::len), Some(3));
    assert_eq!(shown["breakfast"], json!({ "days": 5 }));
    // Monday, Friday and Saturday to the next day, plain tea on both sides of one.
    assert_eq!(
        shown["night"],
        json!({ "usual_hours": 12.5, "counted": 3, "over_12": 2 })
    );
    // Not the 11.5 hours of Saturday.
    assert_eq!(
        shown["pause"],
        json!({ "hours": 6.5, "date": day(0), "from": "12:00", "to": "18:30" })
    );
    assert_eq!(week(&eva).await["days"], 0);

    // The same days everywhere.
    let period = "from=2026-03-02&to=2026-03-08";
    let report = admin.get(&format!("/api/report?{period}")).await.ok();
    let mut numbers = shown.clone();
    let of_user = numbers.as_object_mut().expect("an object");
    assert_eq!(of_user.remove("too_little"), Some(json!(false)));
    assert!(of_user.remove("idea").is_some());
    assert_eq!(report["nourishment"], numbers);
    assert_eq!(report["diary"]["complete"], shown["days"]);
    let balance = admin.get("/api/weeks/2026-03-08").await.ok();
    assert_eq!(balance["days"], shown["days"]);
    let long = "/api/nourishment?from=2025-01-01&to=2026-03-08";
    assert_eq!(admin.get(long).await.status, 422);
}

#[tokio::test]
async fn a_forgotten_breakfast_is_no_long_night() {
    let (_world, admin) = World::new().await;
    for n in 0..7 {
        eat(&admin, day(n), "10:00", &food("Jablko", 90.0, 0.5, 4.0)).await;
        eat(
            &admin,
            day(n),
            "12:30",
            &food("Těstoviny", 800.0, 14.0, 4.0),
        )
        .await;
        eat(&admin, day(n), "19:00", &food("Ryba", 700.0, 9.0, 3.0)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["days"], 7);
    assert_eq!(shown["breakfast"], json!({ "days": 0 }));
    assert_eq!(shown["night"], Value::Null);
    // Three written ones are three nights, nothing is said of the others.
    for n in 1..4 {
        eat(&admin, day(n), "07:00", &food("Rohlík", 300.0, 3.0, 2.0)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["breakfast"], json!({ "days": 3 }));
    assert_eq!(
        shown["night"],
        json!({ "usual_hours": 12.0, "counted": 3, "over_12": 0 })
    );
}

#[tokio::test]
async fn small_things_that_are_written_count() {
    let (_world, admin) = World::new().await;
    for n in 0..4 {
        eat(&admin, day(n), "07:00", &food("Káva", 45.0, 1.0, 0.0)).await;
        eat(
            &admin,
            day(n),
            "12:00",
            &food("Těstoviny", 800.0, 14.0, 4.0),
        )
        .await;
        eat(&admin, day(n), "18:00", &food("Ryba", 700.0, 9.0, 3.0)).await;
        eat(&admin, day(n), "22:00", &food("Jablko", 50.0, 0.0, 2.0)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["breakfast"], json!({ "days": 4 }));
    assert_eq!(
        shown["night"],
        json!({ "usual_hours": 9.0, "counted": 3, "over_12": 0 })
    );
}

#[tokio::test]
async fn the_sleep_of_a_day_is_no_pause() {
    let (_world, admin) = World::new().await;
    for n in 0..4 {
        for (time, meal) in [
            ("06:30", "dinner"),
            ("16:00", "breakfast"),
            ("23:00", "lunch"),
        ] {
            let food = food("Těstoviny", 600.0, 9.0, 4.0);
            eat_as(&admin, day(n), time, Some(meal), &food).await;
        }
    }
    let shown = week(&admin).await;
    assert_eq!(shown["days"], 4);
    assert_eq!(shown["pause"], Value::Null);
}

#[tokio::test]
async fn today_is_not_over() {
    let (_world, admin) = World::new().await;
    let session = admin.get("/api/session").await.ok();
    let today: Date = session["today"]
        .as_str()
        .expect("a day")
        .parse()
        .expect("a date");
    let before = |n: i32| today.checked_sub(n.days()).expect("a date");
    for n in 1..=3 {
        whole_day(&admin, before(n)).await;
    }
    let path = format!("/api/nourishment?from={}&to={today}", before(6));
    let earlier = admin.get(&path).await.ok();
    assert_eq!(
        (&earlier["days"], &earlier["fiber"]["target"]),
        (&json!(3), &Value::Null)
    );
    assert_eq!(earlier["fiber"]["average"], 9.0);
    assert_eq!(earlier["idea"], Value::Null, "nothing to compare with");
    whole_day(&admin, today).await;
    assert_eq!(admin.get(&path).await.ok(), earlier);
}

#[tokio::test]
async fn unknown_fiber_is_told() {
    let (world, admin) = World::new().await;
    set_target(&admin).await;
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    for days in [20, 21] {
        eat(&admin, day(-days), "07:00", &food("Kaše", 350.0, 5.0, 9.0)).await;
    }
    assert_eq!(week(&admin).await["idea"]["title"], "Kaše");

    let bread = |fiber: Option<f64>| {
        let mut bread = product("Chléb", (500.0, "g"), [250.0, 8.0, 50.0, 1.0]);
        if let Some(fiber) = fiber {
            let nutrients = &mut bread["nutrition"]["aggregated_set"]["nutrients"];
            nutrients["fiber"] = json!({ "value": fiber, "unit": "g", "source": "packaging" });
        }
        Say::Product(bread)
    };
    let write = async |key: &str, day: Date, code: &str| {
        let entry = json!({ "key": key, "date": day, "time": "10:00", "meal": "morning_snack",
                            "items": [{ "code": code, "grams": 100 }] });
        admin.post("/api/entries", entry).await.ok()
    };
    const SAID: &str = "4006381333931";
    world.products.set(YOGURT, bread(None));
    world.products.set(SAID, bread(Some(0.0)));
    for code in [YOGURT, SAID] {
        admin.get(&format!("/api/barcodes/{code}")).await.ok();
    }
    write("bread-with-a-zero", day(0), SAID).await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 0, "the package says zero");
    write("bread-monday", day(0), YOGURT).await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 1);
    assert_eq!(shown["idea"]["title"], "Kaše", "the other days are enough");
    write("bread-tuesday", day(1), YOGURT).await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 1, "one product");
    assert_eq!(shown["fiber"]["average"], 9.0);
    assert_eq!(shown["idea"], Value::Null, "nobody knows that it is little");
}

#[tokio::test]
async fn an_idea_is_harmless_and_always_the_same() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    let with = |food: Food, flags: Value| Food { flags, ..food };
    let marked = |entry: &Value| format!("/api/entries/{}/trouble", entry["id"]);
    for (n, other) in [
        with(food("Fazole", 400.0, 3.0, 16.0), json!(["bloating"])),
        with(food("Neznámé", 400.0, 3.0, 15.0), Value::Null),
        with(food("Pálivá čočka", 400.0, 3.0, 15.0), json!(["spicy"])),
        food("Ořechová kaše", 400.0, 8.0, 14.0),
        food("Po ní bylo zle", 400.0, 2.0, 13.0),
        food("Kaše s ořechy a malinami", 400.0, 7.5, 10.0),
        food("Kaše s malinami", 400.0, 5.0, 10.0),
        food("Jablko", 80.0, 0.5, 4.0),
    ]
    .iter()
    .enumerate()
    {
        for days in [20, 30, 40] {
            let time = format!("{:02}:00", 8 + n);
            let entry = eat(&admin, day(-days), &time, other).await;
            if other.title == "Po ní bylo zle" && days == 40 {
                admin.post(&marked(&entry), json!({})).await.ok();
            }
        }
    }
    // Only once.
    eat(&admin, day(-50), "08:00", &food("Zelí", 100.0, 1.0, 12.0)).await;
    let shown = week(&admin).await;
    let idea = &shown["idea"];
    assert_eq!(
        (&idea["title"], &idea["fiber"], &idea["fat_high"]),
        (&json!("Kaše s malinami"), &json!(10.0), &json!(5.0)),
        "{shown}"
    );
    assert_eq!(idea["meal_id"], Value::Null);
    assert!(idea["entry_id"].is_i64());
    for _ in 0..5 {
        assert_eq!(week(&admin).await, shown);
    }

    // Enough of it already.
    for n in 0..4 {
        eat(&admin, day(n), "15:00", &food("Hrušky", 200.0, 1.0, 12.0)).await;
    }
    let enough = week(&admin).await;
    assert_eq!(enough["fiber"]["average"], 21.0);
    assert_eq!(enough["idea"], Value::Null);
}

#[tokio::test]
async fn after_too_little_food_nothing_is_advised() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    for days in [20, 30] {
        eat(&admin, day(-days), "07:00", &food("Kaše", 350.0, 5.0, 9.0)).await;
    }
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["too_little"], false);
    assert_eq!(shown["idea"]["title"], "Kaše");
    for n in 4..7 {
        eat(&admin, day(n), "08:00", &food("Rohlík", 300.0, 3.0, 2.0)).await;
        eat(&admin, day(n), "18:00", &food("Ryba", 300.0, 3.0, 2.0)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["too_little"], true);
    assert_eq!(shown["idea"], Value::Null);
    assert_eq!(shown["days"], 7);
}
