//! Fiber, protein and regular meals over days that are whole.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::products::{Say, YOGURT, product};
use crate::world::{Reply, User, World};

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
    assert!(of_user.remove("variety").is_some());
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
        // Water is none of them.
        for time in ["05:00", "23:30"] {
            eat(&admin, day(n), time, &food("Voda", 0.0, 0.0, 0.0)).await;
        }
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
        // As flaxseed: hardly any carbohydrates.
        let mut bread = product("Semínka", (500.0, "g"), [250.0, 18.0, 2.0, 12.0]);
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
    // Neither on a day that does not count nor in the diary of somebody else.
    write("bread-sunday", day(6), YOGURT).await;
    let eva = world.user(&admin, "eva").await;
    let hers = json!({ "key": "bread-of-eva", "date": day(0), "time": "10:00",
                       "items": [{ "code": YOGURT, "grams": 100 }] });
    eva.post("/api/entries", hers).await.ok();
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 0);
    assert_eq!(shown["idea"]["title"], "Kaše");
    write("bread-monday", day(0), YOGURT).await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 1);
    assert_eq!(shown["idea"], Value::Null, "nobody knows that it is little");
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

/// An own meal of what was eaten.
async fn keep(user: &User, entry: &Value) {
    let meal = json!({ "key": format!("own-meal-{}", entry["id"]), "entry_id": entry["id"] });
    user.post("/api/meals", meal).await.ok();
}

#[tokio::test]
async fn what_ever_made_ill_is_no_idea() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    let salad = eat(&admin, day(-110), "12:00", &food("Salát", 400.0, 3.0, 14.0)).await;
    keep(&admin, &salad).await;
    assert_eq!(week(&admin).await["idea"]["title"], "Salát");
    let mark = format!("/api/entries/{}/trouble", salad["id"]);
    admin.post(&mark, json!({ "strength": 3 })).await.ok();
    assert_eq!(week(&admin).await["idea"], Value::Null);

    // Nor when nobody said which meal it was.
    let soup = eat(
        &admin,
        day(-200),
        "12:00",
        &food("Polévka", 400.0, 3.0, 13.0),
    )
    .await;
    keep(&admin, &soup).await;
    assert_eq!(week(&admin).await["idea"]["title"], "Polévka");
    let trouble = json!({ "key": "trouble-0001", "date": day(-200), "time": "15:00" });
    admin.post("/api/troubles", trouble).await.ok();
    assert_eq!(week(&admin).await["idea"], Value::Null);
    // It does not matter that it was all right since then.
    eat(
        &admin,
        day(-20),
        "12:00",
        &food("Polévka", 400.0, 3.0, 13.0),
    )
    .await;
    assert_eq!(week(&admin).await["idea"], Value::Null);
}

#[tokio::test]
async fn what_is_not_known_is_no_idea() {
    let (world, admin) = World::new().await;
    set_target(&admin).await;
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    // A recipe that was never eaten, with something nobody knows.
    let items = json!([{ "name": "čočka", "grams": 300, "kcal": 400, "protein": 20, "carbs": 60,
                         "fat": 3, "fat_high": 3, "fiber": 15 }]);
    let recipe = json!({ "title": "Čočka", "items": items, "flags": [], "portions": 1,
                         "cooked_grams": null });
    let mut answer = recipe.clone();
    answer["unknown"] = json!(["omáčka"]);
    answer["confidence"] = json!("medium");
    world.fake.set(Reply::Json(answer));
    let note = json!({ "key": "draft-0001", "note": "čočka s omáčkou" });
    let draft = admin.upload("/api/drafts", &note, None).await.ok();
    admin.finished("drafts", &draft["id"]).await;
    let mut save = recipe;
    save["key"] = json!("own-meal-0001");
    save["draft_id"] = draft["id"].clone();
    save["unknown"] = json!(["omáčka"]);
    let saved = admin.post("/api/meals", save).await.ok();
    assert_eq!(saved["unknown"], json!(["omáčka"]));
    assert_eq!(week(&admin).await["idea"], Value::Null);

    // An own meal is known, but the last time nobody said what was in it.
    let salad = |flags| Food {
        flags,
        ..food("Salát", 400.0, 3.0, 14.0)
    };
    let known = eat(&admin, day(-110), "12:00", &salad(json!([]))).await;
    keep(&admin, &known).await;
    assert_eq!(week(&admin).await["idea"]["title"], "Salát");
    eat(&admin, day(-20), "12:00", &salad(Value::Null)).await;
    assert_eq!(week(&admin).await["idea"], Value::Null);
    eat(&admin, day(-19), "12:00", &salad(json!([]))).await;
    assert_eq!(week(&admin).await["idea"]["title"], "Salát");
}

#[tokio::test]
async fn an_idea_is_for_now_and_not_the_fattest_food() {
    let (_world, admin) = World::new().await;
    let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": false } });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    // All of it only after that week.
    let bloating = Food {
        flags: json!(["bloating"]),
        ..food("Fazole", 400.0, 3.0, 16.0)
    };
    let spicy = Food {
        flags: json!(["spicy"]),
        ..food("Pálivá čočka", 400.0, 12.0, 15.0)
    };
    for n in [20, 21] {
        eat(&admin, day(n), "12:00", &bloating).await;
        eat(&admin, day(n), "18:00", &spicy).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["idea"]["title"], "Pálivá čočka", "{shown}");
    // In that week it brings the most fat of all.
    let much = Food {
        flags: json!([]),
        ..food("Pálivá čočka", 900.0, 60.0, 6.0)
    };
    eat(&admin, day(2), "15:00", &much).await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["average"], 10.5);
    assert_eq!(shown["idea"], Value::Null);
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
        low_day(&admin, day(n)).await;
    }
    let shown = week(&admin).await;
    assert_eq!(shown["too_little"], true);
    assert_eq!(shown["idea"], Value::Null);
    assert_eq!(shown["days"], 7);
}

/// 600 kcal, far too little.
async fn low_day(user: &User, day: Date) {
    eat(user, day, "08:00", &food("Rohlík", 300.0, 3.0, 2.0)).await;
    eat(user, day, "18:00", &food("Ryba", 300.0, 3.0, 2.0)).await;
}

#[tokio::test]
async fn a_row_of_low_days_may_begin_before_the_period() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    for days in [20, 30] {
        eat(&admin, day(-days), "07:00", &food("Kaše", 350.0, 5.0, 9.0)).await;
    }
    for n in 1..5 {
        whole_day(&admin, day(n)).await;
    }
    for n in [-1, 0] {
        low_day(&admin, day(n)).await;
    }
    let two = week(&admin).await;
    assert_eq!(two["too_little"], false, "two are no row");
    assert_eq!(two["idea"]["title"], "Kaše");
    low_day(&admin, day(-2)).await;
    let three = week(&admin).await;
    assert_eq!(three["too_little"], true);
    assert_eq!(three["idea"], Value::Null);
}

/// What is said today holds for any period that is looked at.
#[tokio::test]
async fn too_little_food_now_silences_an_earlier_week() {
    let too_little = async |low: &dyn Fn(Date, i32) -> bool| {
        let (_world, admin) = World::new().await;
        set_target(&admin).await;
        for n in 0..4 {
            whole_day(&admin, day(n)).await;
        }
        let session = admin.get("/api/session").await.ok();
        let today = session["today"].as_str().expect("a day");
        let today: Date = today.parse().expect("a date");
        for n in 1..=14 {
            let date = today.checked_sub(n.days()).expect("a date");
            if low(today, n) {
                low_day(&admin, date).await;
            } else {
                whole_day(&admin, date).await;
            }
        }
        let shown = week(&admin).await;
        assert_eq!(shown["days"], 4);
        shown["too_little"].clone()
    };
    assert_eq!(too_little(&|_, _| false).await, false);
    // The notice about the last days.
    assert_eq!(too_little(&|_, n| n <= 3).await, true);
    // The summary of the last week, for days that are no row.
    let every_other = |today: Date, n: i32| {
        let sunday = i32::from(today.weekday().to_sunday_zero_offset());
        let since = n - if sunday == 0 { 7 } else { sunday };
        [2, 4, 6].contains(&since)
    };
    assert_eq!(too_little(&every_other).await, true);
}

/// Per 100 g: energy, protein, carbohydrates, fat; no word about fiber.
#[tokio::test]
async fn fiber_hides_only_where_it_has_room() {
    let (world, admin) = World::new().await;
    set_target(&admin).await;
    for n in 0..4 {
        whole_day(&admin, day(n)).await;
    }
    for days in [20, 21] {
        eat(&admin, day(-days), "07:00", &food("Kaše", 350.0, 5.0, 9.0)).await;
    }
    let foods = [
        ("8590000000022", "Olej", [900.0, 0.0, 0.0, 100.0]),
        ("8590000000039", "Psyllium", [200.0, 2.0, 2.0, 0.5]),
        ("8590000000046", "Lněné semínko", [530.0, 18.0, 2.0, 42.0]),
        ("8590000000053", "Brokolice", [34.0, 3.0, 4.0, 0.4]),
        ("8590000000060", "Cukr", [380.0, 0.0, 95.0, 0.0]),
    ];
    for (code, name, values) in foods {
        let food = product(name, (500.0, "g"), values);
        world.products.set(code, Say::Product(food));
        admin.get(&format!("/api/barcodes/{code}")).await.ok();
    }
    let with = async |food: usize, grams: f64, key: &str| {
        let entry = json!({ "key": key, "date": day(1), "time": "10:00", "meal": "morning_snack",
                            "items": [{ "code": foods[food].0, "grams": grams }] });
        let entry = admin.post("/api/entries", entry).await.ok();
        format!("/api/entries/{}", entry["id"])
    };
    // A spoon of oil every day would else hide the idea for good.
    let oil = with(0, 14.0, "oil-00001").await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 0);
    assert_eq!(shown["idea"]["title"], "Kaše");
    for (food, grams) in [(1, 5.0), (2, 10.0), (3, 200.0)] {
        let unknown = with(food, grams, &format!("food-000{food}")).await;
        let shown = week(&admin).await;
        // The oil next to it is still exact.
        assert_eq!(shown["fiber"]["maybe_missing"], 1, "{}", foods[food].1);
        assert_eq!(shown["idea"], Value::Null);
        admin.delete(&unknown).await;
    }
    admin.delete(&oil).await;
    // Of each only 0.6 g, together it is seen.
    with(4, 12.0, "sugar-001").await;
    assert_eq!(week(&admin).await["fiber"]["maybe_missing"], 0);
    with(4, 12.0, "sugar-002").await;
    let shown = week(&admin).await;
    assert_eq!(shown["fiber"]["maybe_missing"], 1);
    assert_eq!(shown["idea"], Value::Null);
}

#[tokio::test]
async fn a_period_with_too_many_foods_is_refused() {
    let (world, admin) = World::new().await;
    for n in 0..60 {
        whole_day(&admin, day(n)).await;
    }
    // Own foods that say nothing about fiber, all of them different.
    let fill = "WITH RECURSIVE p (p) AS (SELECT 2 UNION ALL SELECT p + 1 FROM p WHERE p < 700)
        INSERT INTO item (entry_id, position, name, grams, kcal, protein, carbs, fat, fat_high,
            fiber, source)
        SELECT entry.id, p, printf('jídlo %d %.60c', entry.id * 1000 + p, 'x'),
            100, 1, 3, 28, 0, 0, 0, 'own_food'
        FROM entry, p";
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    database.execute_batch(fill).expect("full days");
    let ask = async |days: i32| {
        let to = day(days - 1);
        let path = format!("/api/nourishment?from={MONDAY}&to={to}");
        admin.get(&path).await
    };
    let refused = ask(60).await;
    let message = "V tomhle období je moc různých jídel najednou. Zvol kratší.";
    assert_eq!((refused.status, refused.message().as_str()), (422, message));
    let shown = ask(7).await.ok();
    assert_eq!(shown["fiber"]["maybe_missing"], 7 * 3 * 699);
}
