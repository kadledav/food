//! How varied the food of whole days was.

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
                      "unknown_share": null, "unclear": null, "says": null, "group": null,
                      "repeated": null, "idea": null });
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

#[tokio::test]
async fn what_is_missing_comes_with_an_own_meal() {
    let (world, admin) = World::new().await;
    set_target(&admin, true).await;
    for n in 0..14 {
        chicken_day(&admin, day(n), 25.0).await;
    }
    let shown = answer(&admin).await;
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["says"], &variety["group"], &variety["idea"]),
        (&json!("without"), &json!("fish"), &Value::Null),
        "{variety}"
    );
    assert_eq!(variety["repeated"], json!({ "food": "kuře", "days": 14 }));

    // Twice, so that it is a habit. A bit of tuna is no fish for dinner.
    let salad = [("Zelený salát", 200.0), ("Tuňák", 10.0)];
    let cod = [("Brambory", 200.0), ("Treska", 150.0)];
    for days in [20, 21] {
        eat(&admin, day(-days), "12:00", &salad, 0.0).await;
        eat(&admin, day(-days), "18:00", &cod, 0.0).await;
    }
    let shown = answer(&admin).await;
    let idea = &shown["variety"]["idea"];
    assert_eq!(
        (&idea["title"], &idea["fat_high"], &idea["meal_id"]),
        (&json!("Brambory"), &json!(6.0), &Value::Null),
        "{shown}"
    );
    assert!(idea["entry_id"].is_i64());
    assert_eq!(idea.as_object().map(|idea| idea.len()), Some(4));
    assert_eq!(answer(&admin).await, shown, "always the same");
    // Neither on paper nor for anybody else.
    let report = admin.get("/api/report?from=2026-03-02&to=2026-03-15").await;
    assert_eq!(report.ok()["nourishment"]["variety"], Value::Null);
    let eva = world.user(&admin, "eva").await;
    assert_eq!(answer(&eva).await["variety"]["days"], 0);

    // After a trouble with fish at any time nothing about fish, and with the
    // diet nothing about legumes either.
    let fish = [("Losos", 150.0), ("Rýže", 200.0)];
    let entry = eat(&admin, day(-200), "12:00", &fish, 0.0).await;
    let trouble = format!("/api/entries/{}/trouble", entry["id"]);
    admin.post(&trouble, json!({})).await.ok();
    let shown = answer(&admin).await;
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["says"], &variety["group"], &variety["idea"]),
        (&json!("repeated"), &Value::Null, &Value::Null)
    );
}

#[tokio::test]
async fn a_portion_of_an_own_meal_has_to_have_enough_of_it() {
    let (_world, admin) = World::new().await;
    for n in 0..14 {
        chicken_day(&admin, day(n), 0.0).await;
    }
    let keep = async |title: &str, cod: f64| {
        let item = |name: &str, grams: f64| {
            json!({ "name": name, "grams": grams, "kcal": 100, "protein": 10, "carbs": 5,
                    "fat": 1, "fiber": 0 })
        };
        let meal = json!({ "key": format!("own-meal-{cod}"), "title": title, "flags": [],
                           "items": [item("brambory", 800.0), item("treska", cod)],
                           "portions": 4 });
        admin.post("/api/meals", meal).await.ok()
    };
    keep("Bramborový hrnec", 50.0).await;
    assert_eq!(answer(&admin).await["variety"]["idea"], Value::Null);
    let pot = keep("Rybí hrnec", 400.0).await;
    let idea = answer(&admin).await["variety"]["idea"].clone();
    assert_eq!(
        (&idea["title"], &idea["meal_id"], &idea["entry_id"]),
        (&json!("Rybí hrnec"), &pot["id"], &Value::Null)
    );
}

#[tokio::test]
async fn there_are_never_two_ideas() {
    let (_world, admin) = World::new().await;
    set_target(&admin, false).await;
    for n in 0..14 {
        chicken_day(&admin, day(n), 5.0).await;
    }
    let cod = [("Treska", 150.0), ("Brambory", 200.0)];
    for days in [20, 21] {
        eat(&admin, day(-days), "18:00", &cod, 9.0).await;
    }
    let shown = answer(&admin).await;
    assert_eq!(shown["idea"]["title"], "Treska");
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["says"], &variety["group"], &variety["idea"]),
        (&json!("without"), &json!("fish"), &Value::Null)
    );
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
    assert_eq!(
        (&variety["group"], &variety["idea"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(days_of(variety, "fish"), 0);
}

/// Two weeks with nothing missing but fish.
async fn weeks_without_fish(user: &User) {
    set_target(user, true).await;
    for n in 0..14 {
        chicken_day(user, day(n), 25.0).await;
    }
}

async fn eat_before_a_trouble(user: &User, on: Date, items: &[(&str, f64)]) {
    let entry = eat(user, on, "12:00", items, 0.0).await;
    let trouble = format!("/api/entries/{}/trouble", entry["id"]);
    user.post(&trouble, json!({})).await.ok();
}

/// What it says, of which group and with which idea.
async fn said(user: &User) -> [Value; 3] {
    let variety = &answer(user).await["variety"];
    let idea = &variety["idea"]["title"];
    [&variety["says"], &variety["group"], idea].map(Value::clone)
}

#[tokio::test]
async fn after_a_trouble_with_fish_by_any_name_no_word_about_it() {
    let (world, admin) = World::new().await;
    for (at, name) in [
        "Pražma na grilu",
        "Krabí tyčinky",
        "Filé na másle",
        "Mušle na víně",
        "Fish and chips",
        "Kuře nebo losos",
        // It may have been anything.
        "Omáčka",
    ]
    .into_iter()
    .enumerate()
    {
        let user = world.user(&admin, &format!("user{at}")).await;
        weeks_without_fish(&user).await;
        for days in [20, 21] {
            eat(&user, day(-days), "18:00", &[("Treska", 150.0)], 0.0).await;
        }
        let fish = [json!("without"), json!("fish"), json!("Treska")];
        assert_eq!(said(&user).await, fish);
        eat_before_a_trouble(&user, day(-30), &[(name, 200.0), ("Rohlík", 60.0)]).await;
        let repeated = [json!("repeated"), Value::Null, Value::Null];
        assert_eq!(said(&user).await, repeated, "{name}");
    }
}

#[tokio::test]
async fn after_a_trouble_with_a_cake_no_word_about_its_fruit() {
    let (_world, admin) = World::new().await;
    set_target(&admin, true).await;
    for n in 0..14 {
        eat(&admin, day(n), "07:00", &[("Rohlík", 90.0)], 25.0).await;
        let lunch = [("Kuře s rýží", 400.0), ("Losos", 20.0), ("Rajče", 80.0)];
        eat(&admin, day(n), "12:00", &lunch, 0.0).await;
        eat(&admin, day(n), "18:30", &[("Těstoviny", 300.0)], 0.0).await;
    }
    assert_eq!(said(&admin).await[1], "fruit");
    eat_before_a_trouble(&admin, day(-30), &[("Jahodový koláč", 200.0)]).await;
    assert_eq!(said(&admin).await[1], Value::Null);
}

#[tokio::test]
async fn an_idea_has_the_food_and_nothing_that_was_before_a_trouble() {
    let (_world, admin) = World::new().await;
    weeks_without_fish(&admin).await;
    let twice = async |back: i32, items: &[(&str, f64)]| {
        for days in [back, back + 1] {
            eat(&admin, day(-days), "18:00", items, 0.0).await;
        }
    };
    // Not what is without it.
    twice(20, &[("Salát bez tuňáka", 200.0)]).await;
    let fish = |idea| [json!("without"), json!("fish"), idea];
    assert_eq!(said(&admin).await, fish(Value::Null));
    twice(22, &[("Treska", 150.0), ("Vejce", 60.0)]).await;
    assert_eq!(said(&admin).await, fish(json!("Treska")));
    eat_before_a_trouble(&admin, day(-30), &[("Vejce natvrdo", 100.0)]).await;
    assert_eq!(said(&admin).await, fish(Value::Null));
    // The added fat is no food of its own, so nobody asks what was in it.
    for days in [24, 25] {
        let cod = eat(
            &admin,
            day(-days),
            "18:00",
            &[("Treska na páře", 150.0)],
            0.0,
        )
        .await;
        let path = format!("/api/entries/{}/added-fat", cod["id"]);
        let fat = json!({ "revision": cod["revision"], "grams": 1 });
        admin.post(&path, fat).await.ok();
    }
    assert_eq!(said(&admin).await, fish(json!("Treska na páře")));
}

#[tokio::test]
async fn days_before_the_period_do_not_count() {
    let (_world, admin) = World::new().await;
    weeks_without_fish(&admin).await;
    for n in -4..0 {
        chicken_day(&admin, day(n), 0.0).await;
        eat(&admin, day(n), "15:00", &[("Losos", 100.0)], 0.0).await;
    }
    let shown = answer(&admin).await;
    let variety = &shown["variety"];
    assert_eq!(
        (&variety["days"], &variety["group"]),
        (&json!(14), &json!("fish"))
    );
    assert_eq!(days_of(variety, "sides"), 14);
}
