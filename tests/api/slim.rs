//! Losing weight: energy, the balance of a week, the trend of the weight.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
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
    // Eaten at another meal than the one that is asked about, which is now.
    let morning = Timestamp::now().to_zoned(TimeZone::UTC).hour() < 10;
    let other = if morning { "12:00" } else { "07:00" };
    eat(&admin, today, other, 500.0, 25.0).await;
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
    let mut empty = week("2026-03-08").await;
    let all = empty.as_object_mut().and_then(|week| week.remove("all"));
    assert_eq!(all.expect("the averages")["complete"], 0);
    assert_eq!(
        empty,
        json!({ "from": "2026-03-02", "to": "2026-03-08", "days": 0, "energy": null, "fat": null,
                "low_days": 0, "low_under": 800.0, "eat_more": null })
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
    let few = week("2026-03-08").await;
    assert_eq!(
        (&few["days"], &few["energy"], &few["fat"]),
        (&json!(2), &Value::Null, &Value::Null),
        "two days say nothing about a week"
    );
    whole(6, 1000.0).await;
    let shown = week("2026-03-08").await;
    assert_eq!(
        shown["energy"],
        json!({ "eaten": 5300.0, "target": 5400.0, "difference": -100.0 })
    );
    assert_eq!(
        shown["fat"],
        json!({ "eaten": 120.0, "target": 180.0, "difference": -60.0 })
    );
    set_target(&admin, true).await;
    assert_eq!(week("2026-03-08").await["fat"]["target"], 150.0);

    for day in [7, 8] {
        whole(day, 1000.0).await;
    }
    let low = week("2026-03-08").await;
    assert_eq!((&low["days"], &low["low_days"]), (&json!(5), &json!(3)));
    assert_eq!(low["low_under"], 1200.0);
    assert_eq!(week("2026-03-07").await["low_days"], 0);
    // A breakfast alone counts, a day with nothing says nothing.
    eat(&admin, Date::constant(2026, 3, 9), "08:00", 400.0, 1.0).await;
    assert_eq!(week("2026-03-10").await["low_days"], 4);

    // Today is not over.
    let today = today(&admin).await;
    let shown = week(&today.to_string()).await;
    assert_eq!(shown["to"], json!(today - 1_i32.day()));
    assert_eq!(week("9999-12-31").await, shown);

    let eva = world.user(&admin, "eva").await;
    let foreign = eva.get("/api/weeks/2026-03-08").await.ok();
    assert_eq!(foreign["days"], 0);
}

/// Pages of 0.3.0 read both ends of an estimate that is there, and print the
/// message when it is not.
#[tokio::test]
async fn an_estimate_is_whole_or_none() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let profile = json!({ "height_cm": 168, "birth_year": 1988, "sex": "female",
                          "activity": "light", "goal": "lose", "pace": 0.25,
                          "target_weight_kg": 62 });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    // Loses 0.2 kg a week, with water that stays for days.
    for ago in 0..56 {
        let water = if ago / 9 % 2 == 1 { 0.43 } else { -0.43 };
        let jump = if ago % 2 == 1 { 0.5 } else { -0.5 };
        let kg = 66.5 + f64::from(ago) * 0.2 / 7.0 + water + jump;
        let path = format!("/api/weights/{}", today - ago.days());
        assert_eq!(admin.put(&path, json!({ "kg": kg })).await.status, 204);
    }
    let path = format!("/api/weights/trend?from={today}&to={today}");
    let goal = admin.get(&path).await.ok()["goal"].clone();
    assert_eq!(goal["estimate"], Value::Null, "{goal}");
    assert_eq!(goal["reason"]["code"], "not_before", "{goal}");
    let earliest: Date = goal["earliest"]
        .as_str()
        .expect("a day")
        .parse()
        .expect("a date");
    assert!(earliest > today + 28_i32.days(), "{goal}");
    let message = goal["reason"]["message"].as_str().expect("a message");
    let year = earliest.year().to_string();
    assert!(message.starts_with("Na 62 kg to při stejném tempu vychází nejdřív asi na "));
    assert!(message.contains(&year) && message.ends_with("přesněji to zatím nejde říct."));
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
            .is_some_and(|m| m.contains("6 vážení")),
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
    assert!(day("to") > today + 42_i32.days() && day("to") < today + 100_i32.days());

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

/// 180 cm, born in 1990, light activity, losing half a kilogram a week.
fn losing(change: Value) -> Value {
    let mut profile = json!({
        "height_cm": 180, "birth_year": 1990, "sex": "male", "activity": "light", "goal": "lose",
        "pace": 0.5,
    });
    let all = profile.as_object_mut().expect("an object");
    all.extend(change.as_object().expect("an object").clone());
    profile
}

async fn put_profile(user: &User, profile: Value) -> crate::world::Answer {
    let revision = user.get("/api/profile").await.ok()["revision"].clone();
    let change = json!({ "revision": revision, "profile": profile });
    user.put("/api/profile", change).await
}

async fn weigh(user: &User, day: Date, body: Value) -> crate::world::Answer {
    user.put(&format!("/api/weights/{day}"), body).await
}

#[tokio::test]
async fn nothing_is_taken_off_at_the_target_weight() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    for ago in 0..20 {
        weigh(&admin, today - ago.days(), json!({ "kg": 80 })).await;
    }
    let energy = async |target_weight: Value| {
        let profile = losing(json!({ "target_weight_kg": target_weight }));
        let shown = put_profile(&admin, profile).await.ok();
        let target = &shown["target"];
        (
            target["kcal"].as_f64().expect("energy"),
            target["bounds"]["kcal"].clone(),
        )
    };
    let (full, bound) = energy(json!(70)).await;
    assert_eq!(bound, Value::Null);
    let (none, bound) = energy(json!(80)).await;
    assert_eq!((none, bound), (full + 550.0, json!("target_weight")));
    // The weight may cross the target later, and the rest can be changed then.
    let beyond = json!({ "kg": 76, "sure": true });
    weigh(&admin, today, beyond).await;
    let crossed = losing(json!({ "target_weight_kg": 80, "hand_cm": 18 }));
    let crossed = put_profile(&admin, crossed).await.ok();
    assert_eq!(crossed["target"]["bounds"]["kcal"], "target_weight");
    // The weight of one day hardly moves it.
    weigh(&admin, today, json!({ "kg": 80.4 })).await;
    let (after, _) = energy(json!(80)).await;
    assert!((none - after).abs() <= 80.0, "{none} {after}");
}

#[tokio::test]
async fn the_target_weight_is_where_the_goal_leads() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let wish = async |goal: &str, kg: f64, height: i32| {
        let profile = json!({ "goal": goal, "target_weight_kg": kg, "height_cm": height });
        put_profile(&admin, losing(profile)).await
    };
    // Nobody knows the weight yet.
    wish("lose", 90.0, 180).await.ok();
    weigh(&admin, today, json!({ "kg": 78.4 })).await;
    wish("lose", 90.0, 181).await.ok();
    for (goal, kg, height, message) in [
        (
            "lose",
            78.5,
            180,
            "Cílová váha je vyšší než současná, ta je 78,4 kg. Na hubnutí zvol nižší, nebo si \
             nastav, že chceš přibrat.",
        ),
        (
            "gain",
            78.3,
            180,
            "Cílová váha je nižší než současná, ta je 78,4 kg. Na přibírání zvol vyšší, nebo si \
             nastav, že chceš zhubnout.",
        ),
        // Lower ones are refused too, so none is asked for.
        (
            "lose",
            80.0,
            207,
            "Cílová váha je vyšší než současná, ta je 78,4 kg. Hubnout by ti teď nedělalo dobře, \
             zvol raději držet váhu nebo přibrat.",
        ),
    ] {
        let refused = wish(goal, kg, height).await;
        assert_eq!((refused.status, refused.message()), (422, message.into()));
    }
    for (goal, kg) in [
        ("lose", 78.4),
        ("gain", 90.0),
        ("gain", 78.4),
        ("keep", 90.0),
    ] {
        wish(goal, kg, 180).await.ok();
    }
    assert_eq!(wish("lose", 90.0, 180).await.status, 422, "another goal");

    // A weight of long ago says nothing about the present one.
    let path = format!("/api/weights/{today}");
    assert_eq!(admin.delete(&path).await.status, 204);
    weigh(&admin, today - 28_i32.days(), json!({ "kg": 60 })).await;
    wish("lose", 65.0, 180).await.ok();
    weigh(&admin, today - 27_i32.days(), json!({ "kg": 60 })).await;
    assert_eq!(wish("lose", 66.0, 180).await.status, 422);
}

#[tokio::test]
async fn the_computed_energy_may_be_set_by_hand() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    // As a new goal at this weight losing would be refused.
    put_profile(&admin, losing(json!({}))).await.ok();
    weigh(&admin, today, json!({ "kg": 52 })).await;
    let year = today.year();
    for (born, bound) in [(year - 40, "under_healthy"), (year - 16, "minor")] {
        let profile = |more: Value| {
            let mut profile = losing(json!({
                "sex": "female", "height_cm": 170, "birth_year": born, "adjustment_kcal": -200,
            }));
            let all = profile.as_object_mut().expect("an object");
            all.extend(more.as_object().expect("an object").clone());
            profile
        };
        let usual = put_profile(&admin, profile(json!({ "adjustment_kcal": 0 }))).await;
        let usual = usual.ok()["target"]["kcal"].clone();
        let computed = put_profile(&admin, profile(json!({}))).await.ok();
        let target = &computed["target"];
        assert_eq!(
            (&target["kcal"], &target["bounds"]["kcal"]),
            (&usual, &json!(bound))
        );
        let by_hand = profile(json!({ "manual": { "kcal": usual } }));
        let by_hand = put_profile(&admin, by_hand).await.ok();
        assert_eq!(by_hand["target"]["bounds"]["kcal"], Value::Null);
    }
}

#[tokio::test]
async fn odd_targets_by_hand_are_refused_or_told() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    weigh(&admin, today, json!({ "kg": 80 })).await;
    let by_hand = async |goal: &str, manual: Value, diet: bool| {
        let limits = json!({ "meal": 10, "day": 30 });
        let diet = json!({ "enabled": diet, "limits": limits });
        let profile = json!({ "goal": goal, "manual": manual, "diet": diet });
        put_profile(&admin, losing(profile)).await
    };
    for (manual, least) in [
        (json!({ "protein": 5 }), "aspoň 64 g"),
        (json!({ "carbs": 0 }), "aspoň 50 g"),
        (json!({ "fat": 0 }), "aspoň 40 g"),
        (json!({ "fiber": 3 }), "aspoň 15 g"),
    ] {
        let refused = by_hand("lose", manual, false).await;
        assert_eq!(refused.status, 422);
        assert!(refused.message().contains(least), "{}", refused.text);
    }
    for goal in ["lose", "keep"] {
        let refused = by_hand(goal, json!({ "fiber": 500 }), false).await;
        assert_eq!(refused.status, 422);
        assert!(
            refused.message().contains("nejvýš 70 g"),
            "{}",
            refused.text
        );
    }
    // Only the limit of the diet lowers the fat.
    let refused = by_hand("lose", json!({ "fat": 29 }), true).await;
    assert!(refused.message().contains("aspoň 30 g"), "{}", refused.text);
    let fits = by_hand("lose", json!({ "fat": 30 }), true).await.ok();
    assert_eq!(fits["target"]["bounds"]["fat"], Value::Null);
    // Without the diet it is too little, but it was there before.
    let kept = by_hand("lose", json!({ "fat": 30 }), false).await.ok();
    assert_eq!(kept["target"]["bounds"]["fat"], "under_minimum");

    let little = json!({ "protein": 5, "carbs": 0 });
    let told = by_hand("keep", little.clone(), false).await.ok();
    let bounds = &told["target"]["bounds"];
    assert_eq!(bounds["protein"], "under_minimum");
    assert_eq!(bounds["carbs"], "under_minimum");
    assert_eq!(by_hand("lose", little, false).await.status, 422);
}

#[tokio::test]
async fn too_little_energy_is_refused_or_told() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    weigh(&admin, today, json!({ "kg": 80 })).await;
    let by_hand =
        |goal: &str, kcal: i32| losing(json!({ "goal": goal, "manual": { "kcal": kcal } }));
    let refused = put_profile(&admin, by_hand("lose", 900)).await;
    assert_eq!(refused.status, 422);
    assert!(refused.message().contains("aspoň 1"), "{}", refused.text);
    let kept = put_profile(&admin, by_hand("keep", 900)).await.ok();
    assert_eq!(kept["target"]["kcal"], 900.0);
    assert_eq!(kept["target"]["bounds"]["kcal"], "under_minimum");
    assert_eq!(put_profile(&admin, by_hand("lose", 900)).await.status, 422);

    // The week goes by what the person needs, not by those 900 kcal.
    let yesterday = today - 1_i32.day();
    for ago in 0..3 {
        eat(&admin, yesterday - ago.days(), "12:00", 950.0, 10.0).await;
    }
    let path = format!("/api/weeks/{yesterday}");
    let week = admin.get(&path).await.ok();
    assert_eq!(week["low_days"], 3);
    let under = week["low_under"].as_f64().expect("energy");
    assert!((1500.0..1800.0).contains(&under), "{under}");

    // Under BMI 18.5, which is 89.5 kg here, nothing is taken off by hand either.
    // Losing was the goal before, as a new one it would be refused.
    put_profile(&admin, losing(json!({}))).await.ok();
    let tall = |goal: &str, kcal: i32| {
        losing(json!({ "goal": goal, "height_cm": 220, "manual": { "kcal": kcal } }))
    };
    let refused = put_profile(&admin, tall("lose", 2500)).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert!(refused.message().starts_with("Tak málo energie"));
    put_profile(&admin, tall("lose", 2800)).await.ok();
    // One that was there before the weight went down stays, with the warning.
    let by_hand =
        |kcal: i32, hand: i32| losing(json!({ "manual": { "kcal": kcal }, "hand_cm": hand }));
    put_profile(&admin, by_hand(1800, 18)).await.ok();
    weigh(&admin, today, json!({ "kg": 59, "sure": true })).await;
    let kept = put_profile(&admin, by_hand(1800, 19)).await.ok();
    assert_eq!(kept["target"]["bounds"]["kcal"], "under_minimum");
    assert_eq!(put_profile(&admin, by_hand(1810, 19)).await.status, 422);

    let year = today.year();
    for wrong in [year + 1, year - 121] {
        let answer = put_profile(&admin, losing(json!({ "birth_year": wrong }))).await;
        assert_eq!(answer.status, 422, "{wrong}");
    }
    let young = put_profile(&admin, losing(json!({ "birth_year": year - 17 })));
    let young = young.await.ok();
    assert_eq!(young["target"]["bounds"]["kcal"], "minor");
}

#[tokio::test]
async fn an_unusual_weight_waits_for_a_confirmation() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let path = format!("/api/weights?from={}&to={today}", today - 60_i32.days());
    // The first one has nothing to be compared with.
    for ago in [9, 6, 3] {
        let answer = weigh(&admin, today - ago.days(), json!({ "kg": 80 })).await;
        assert_eq!(answer.status, 204);
    }
    let before = admin.get(&path).await.ok();
    for kg in [180.0, 76.0, 84.5] {
        let answer = weigh(&admin, today, json!({ "kg": kg })).await;
        assert_eq!(answer.status, 409, "{kg}");
        assert_eq!(answer.json()["code"], "unusual_weight");
    }
    let asked = weigh(&admin, today, json!({ "kg": 180 })).await;
    assert_eq!(
        asked.message(),
        "180 kg je o 100 kg víc než obvykle. Je to správně?"
    );
    assert_eq!(admin.get(&path).await.ok(), before, "nothing is stored");
    assert_eq!(
        weigh(&admin, today, json!({ "kg": 82.5 })).await.status,
        204
    );
    let sure = json!({ "kg": 76, "sure": true });
    assert_eq!(weigh(&admin, today, sure).await.status, 204);
    // After weeks without a weight more is usual.
    let earlier = weigh(&admin, today - 50_i32.days(), json!({ "kg": 86 })).await;
    assert_eq!(earlier.status, 204);
    // Nonsense stays refused.
    let nonsense = json!({ "kg": 5, "sure": true });
    assert_eq!(weigh(&admin, today, nonsense).await.status, 422);
}

#[tokio::test]
async fn a_late_request_does_not_change_a_newer_weight() {
    let (world, admin) = World::new().await;
    let day = today(&admin).await;
    let path = format!("/api/weights/{day}");
    let stored = async || {
        let list = format!("/api/weights?from={day}&to={day}");
        admin.get(&list).await.ok()[0]["kg"].clone()
    };
    let put =
        async |known: Value, kg: f64| weigh(&admin, day, json!({ "kg": kg, "known": known })).await;
    let delete = async |known: Value| admin.call("DELETE", &path, json!({ "known": known })).await;
    let changed = |answer: &crate::world::Answer, stored: Value, message: &str| {
        let expected = json!({ "message": message, "code": "weight_changed", "stored": stored });
        assert_eq!((answer.status, answer.json()), (409, expected));
    };

    let gone = "Váha z toho dne je mezitím smazaná.";
    changed(&put(json!(80), 80.5).await, Value::Null, gone);
    assert_eq!(put(Value::Null, 80.04).await.status, 204);
    // Repeated after a lost answer.
    assert_eq!(put(Value::Null, 80.04).await.status, 204);
    // Compared as it is stored.
    assert_eq!(put(json!(80.01), 80.5).await.status, 204);
    assert_eq!(put(json!(80.5), 81.0).await.status, 204);

    // Those of before come late.
    let other = "Pro ten den je mezitím uložená jiná váha, 81 kg.";
    changed(&put(Value::Null, 80.04).await, json!(81.0), other);
    changed(&put(json!(80), 80.5).await, json!(81.0), other);
    changed(&delete(json!(80.5)).await, json!(81.0), other);
    changed(&delete(Value::Null).await, json!(81.0), other);
    assert_eq!(stored().await, 81.0);

    // Another user has other weights.
    let eva = world.user(&admin, "eva").await;
    let hers = json!({ "kg": 60, "known": null });
    assert_eq!(weigh(&eva, day, hers).await.status, 204);

    // Nonsense in the request must not pass as saying nothing.
    assert_eq!(delete(json!("81")).await.status, 422);
    for wrong in [
        json!([]),
        json!([81]),
        json!({ "Known": 1 }),
        json!({ "known": 81, "sure": true }),
        json!(81),
        Value::Null,
    ] {
        let answer = admin.call("DELETE", &path, wrong.clone()).await;
        assert_eq!(answer.status, 422, "{wrong}");
        assert_eq!(stored().await, 81.0);
    }
    let mut untyped = admin.bare("DELETE", &path);
    *untyped.body_mut() = axum::body::Body::from(r#"{"known":80}"#);
    assert_eq!(admin.send(untyped).await.status, 422);
    assert_eq!(delete(json!(81)).await.status, 204);
    assert_eq!(delete(json!(81)).await.status, 204);
    assert_eq!(stored().await, Value::Null);

    // The pages of 0.3.0 do not say what they knew, nor send a body.
    for kg in [80, 81] {
        let answer = weigh(&admin, day, json!({ "kg": kg })).await;
        assert_eq!(answer.status, 204);
    }
    assert_eq!(admin.delete(&path).await.status, 204);
    weigh(&admin, day, json!({ "kg": 80 })).await;
    let empty = admin.call("DELETE", &path, json!({})).await;
    assert_eq!(empty.status, 204);
    assert_eq!(stored().await, Value::Null);
}

#[tokio::test]
async fn a_changed_weight_is_told_before_an_unusual_one() {
    let (_world, admin) = World::new().await;
    let day = today(&admin).await;
    for ago in 0..5 {
        weigh(&admin, day - ago.days(), json!({ "kg": 80 })).await;
    }
    let put = async |known: i32, sure: bool| {
        let body = json!({ "kg": 120, "known": known, "sure": sure });
        weigh(&admin, day, body).await
    };
    for sure in [false, true] {
        assert_eq!(put(79, sure).await.json()["code"], "weight_changed");
    }
    assert_eq!(put(80, false).await.json()["code"], "unusual_weight");
    assert_eq!(put(80, true).await.status, 204);
    // It is there, so there is nothing to ask.
    assert_eq!(put(80, false).await.status, 204);
}

#[tokio::test]
async fn of_two_weights_at_once_one_wins() {
    let (_world, admin) = World::new().await;
    let day = today(&admin).await;
    let path = format!("/api/weights?from={day}&to={day}");
    let mut known = Value::Null;
    for round in 0..20 {
        let body = |kg: f64| json!({ "kg": kg, "known": known });
        let [one, two] = [800, 850].map(|tenths| f64::from(tenths + round) / 10.0);
        let (first, second) =
            tokio::join!(weigh(&admin, day, body(one)), weigh(&admin, day, body(two)));
        let (kg, lost) = match (first.status, second.status) {
            (204, 409) => (one, second),
            (409, 204) => (two, first),
            both => panic!("{both:?}"),
        };
        assert_eq!(lost.json()["stored"], kg);
        let stored = admin.get(&path).await.ok()[0]["kg"].clone();
        assert_eq!(stored, kg);
        known = stored;
    }
}

#[tokio::test]
async fn snacks_of_two_nights_are_two_meals() {
    let (_world, admin) = World::new().await;
    set_target(&admin, true).await;
    let day = today(&admin).await - 1_i32.day();
    eat(&admin, day, "00:20", 100.0, 9.0).await;
    let evening = eat(&admin, day, "22:00", 100.0, 8.0).await;
    assert_eq!(evening["meal"], "late_snack");
    assert_eq!(evening["verdict"]["meal_so_far"], Value::Null);
    let shown = async || admin.get(&format!("/api/days/{day}")).await.ok()["meals"].clone();
    // The sum of the day, but the verdict of the worst one: 9 g, not 17 g.
    let meals = shown().await;
    assert_eq!(meals.as_array().map(Vec::len), Some(1));
    assert_eq!(meals[0]["fat_high"], 17.0);
    assert_eq!(meals[0]["verdict"]["level"], "ok", "{meals}");
    let night = eat(&admin, day, "23:50", 100.0, 8.0).await;
    assert_eq!(night["verdict"]["meal_so_far"]["fat"], 8.0);
    let meals = shown().await;
    assert_eq!(meals[0]["fat_high"], 25.0);
    assert_eq!(meals[0]["verdict"]["level"], "avoid", "{meals}");

    // Of two that are both over the limit it is the one with more fat, whichever was first.
    for (back, night, evening) in [(2, 40.0, 20.0), (3, 20.0, 40.0)] {
        let day = day - back.day();
        eat(&admin, day, "00:20", 400.0, night).await;
        eat(&admin, day, "22:00", 400.0, evening).await;
        let shown = admin.get(&format!("/api/days/{day}")).await.ok();
        let reason = shown["meals"][0]["verdict"]["reason"].as_str();
        assert!(
            reason.is_some_and(|reason| reason.contains("40 g")),
            "{shown}"
        );
    }
}

#[tokio::test]
async fn today_is_shown_but_never_averaged() {
    let (_world, admin) = World::new().await;
    set_target(&admin, true).await;
    let today = today(&admin).await;
    let whole = async |day: Date, fat: f64| {
        eat(&admin, day, "08:00", 900.0, fat / 2.0).await;
        eat(&admin, day, "12:00", 900.0, fat / 2.0).await;
    };
    for (ago, fat) in [(3, 30.0), (2, 60.0), (1, 45.0)] {
        whole(today - ago.day(), fat).await;
    }
    let from = today - 9_i32.days();
    let shown = async |what: &str, to: Date| {
        let path = format!("/api/{what}?from={from}&to={to}");
        admin.get(&path).await.ok()
    };
    let yesterday = today - 1_i32.day();
    let report = shown("report", yesterday).await;
    let statistics = shown("statistics", yesterday).await;
    assert_eq!(report["fat"]["average"], 45.0);
    assert_eq!(report["fat"]["over"], 1);
    assert_eq!(statistics["all"]["average"]["fat_high"], 45.0);
    assert_eq!(statistics["all"]["days"], 9);
    let week = admin.get(&format!("/api/weeks/{today}")).await.ok();
    assert_eq!(
        (&week["days"], &week["fat"]["eaten"]),
        (&json!(3), &json!(135.0))
    );

    // Two meals already, far over the limit, and something for tomorrow.
    let tomorrow = today + 1_i32.day();
    whole(today, 90.0).await;
    whole(tomorrow, 90.0).await;
    assert_eq!(admin.get(&format!("/api/weeks/{today}")).await.ok(), week);
    for (to, listed) in [(yesterday, 3), (today, 4), (tomorrow, 5)] {
        let now = shown("report", to).await;
        for part in ["average", "over", "limit"] {
            assert_eq!(now["fat"][part], report["fat"][part], "{part} to {to}");
        }
        let diary = (&now["diary"]["written"], &now["diary"]["complete"]);
        assert_eq!(diary, (&json!(listed), &json!(3)));
        let rows = now["fat"]["days"].as_array().expect("days");
        for (n, day) in rows.iter().enumerate() {
            let is_over = json!(n < 3);
            assert_eq!((&day["finished"], &day["complete"]), (&is_over, &is_over));
        }
        assert_eq!(rows.len(), listed);

        let now = shown("statistics", to).await;
        for part in ["average", "over", "days", "written", "complete"] {
            assert_eq!(now["all"][part], statistics["all"][part], "{part} to {to}");
        }
        let rows = now["days"].as_array().expect("days");
        let finished: Vec<_> = rows.iter().map(|day| day["finished"] == true).collect();
        assert_eq!(finished, (0..listed).map(|n| n < 3).collect::<Vec<_>>());
    }
}

/// 13 weeks up to a day: an average is only of whole days, and says of how many.
#[tokio::test]
async fn a_quarter_is_told_by_weeks_of_whole_days() {
    let (world, admin) = World::new().await;
    set_target(&admin, true).await;
    let to = Date::constant(2026, 3, 29);
    let whole = async |ago: i32, kcal: f64, fat: f64| {
        for time in ["08:00", "12:00"] {
            eat(&admin, to - ago.days(), time, kcal / 2.0, fat / 2.0).await;
        }
    };
    let quarter = async |date: Date| {
        let path = format!("/api/quarters/{date}");
        admin.get(&path).await.ok()
    };
    let empty = quarter(to).await;
    assert_eq!(
        (&empty["from"], &empty["to"]),
        (&json!("2025-12-29"), &json!("2026-03-29"))
    );
    assert_eq!(
        empty["all"],
        json!({ "from": "2025-12-29", "to": "2026-03-29", "days": 91, "written": 0, "complete": 0,
                "enough": false, "over": 0, "average": null, "total": null, "energy_from": null,
                "details": { "saturated_fat": null, "sugars": null, "salt": null,
                             "days": { "saturated_fat": 0, "sugars": 0, "salt": 0 } } })
    );

    // Three whole days of the last week, and what would make them look better.
    for (ago, fat) in [(0, 70.0), (1, 60.0), (2, 50.0)] {
        whole(ago, 1800.0, fat).await;
    }
    eat(&admin, to - 3_i32.days(), "08:00", 200.0, 1.0).await;
    // One meal, and over the limit already.
    eat(&admin, to - 4_i32.days(), "18:00", 900.0, 80.0).await;
    // Two whole days of the first week, a day before it.
    whole(90, 1200.0, 20.0).await;
    whole(89, 1200.0, 20.0).await;
    whole(91, 4000.0, 200.0).await;

    let shown = quarter(to).await;
    let weeks = shown["weeks"].as_array().expect("weeks");
    assert_eq!(weeks.len(), 13);
    let told = |part: &Value| {
        let names = ["days", "written", "complete", "enough", "over"];
        json!(names.map(|name| part[name].clone()))
    };
    assert_eq!(told(&weeks[12]), json!([7, 5, 3, true, 3]));
    assert_eq!(weeks[12]["average"]["fat_high"], 60.0);
    assert_eq!(weeks[12]["average"]["kcal"], 1800.0);
    assert_eq!(told(&weeks[0]), json!([7, 2, 2, false, 0]));
    assert_eq!(weeks[0]["average"]["fat_high"], 20.0);
    assert_eq!(told(&weeks[5]), json!([7, 0, 0, false, 0]));
    assert_eq!(weeks[5]["average"], Value::Null);
    assert_eq!(told(&shown["all"]), json!([91, 7, 5, true, 3]));
    // Of days, not of weeks.
    assert_eq!(shown["all"]["average"]["fat_high"], 44.0);
    assert_eq!(shown["fat_limit"], 50.0);
    assert_eq!(shown["target"]["kcal"], 1800.0);
    assert_eq!(shown["fat_sources"][0]["title"], "jídlo");

    // Without the diet there is no limit to be over.
    set_target(&admin, false).await;
    let shown = quarter(to).await;
    assert_eq!(
        (&shown["all"]["over"], &shown["fat_limit"]),
        (&Value::Null, &Value::Null)
    );

    // Today is not over and nothing is later.
    let today = today(&admin).await;
    let shown = quarter(Date::constant(9999, 12, 31)).await;
    assert_eq!(shown["to"], json!(today));
    let last = &shown["weeks"][12];
    assert_eq!(
        (&last["to"], &last["days"], &shown["all"]["days"]),
        (&json!(today), &json!(6), &json!(90))
    );
    admin.get("/api/quarters/-009999-01-01").await.ok();

    let eva = world.user(&admin, "eva").await;
    let foreign = eva.get(&format!("/api/quarters/{to}")).await.ok();
    assert_eq!(foreign["all"]["written"], 0);
}

/// Holes in the diary look like less fat, so they are in no average.
#[tokio::test]
async fn unfinished_diaries_do_not_look_better() {
    let (_world, admin) = World::new().await;
    set_target(&admin, true).await;
    let day = |day: i8| Date::constant(2026, 3, day);
    for n in [2, 3, 4] {
        eat(&admin, day(n), "08:00", 900.0, 24.0).await;
        eat(&admin, day(n), "12:00", 900.0, 24.0).await;
    }
    eat(&admin, day(5), "08:00", 200.0, 2.0).await;
    // Only a dinner, over the limit already.
    eat(&admin, day(6), "18:00", 1900.0, 80.0).await;

    let period = "from=2026-03-02&to=2026-03-08";
    let shown = admin.get(&format!("/api/statistics?{period}")).await.ok();
    let all = &shown["all"];
    let told = ["days", "written", "complete", "over"].map(|name| all[name].clone());
    assert_eq!(json!(told), json!([7, 5, 3, 1]));
    assert_eq!(all["average"]["fat_high"], 48.0);
    assert_eq!(all["average"]["kcal"], 1800.0);
    let days = shown["days"].as_array().expect("days");
    let whole: Vec<_> = days.iter().map(|day| day["complete"] == true).collect();
    assert_eq!(whole, [true, true, true, false, false]);

    // The paper and the look back keep to whole days, and say what is known of the others.
    let report = admin.get(&format!("/api/report?{period}")).await.ok();
    let fat = &report["fat"];
    assert_eq!(
        (&fat["average"], &fat["over"], &fat["partly_over"]),
        (&json!(48.0), &json!(0), &json!(1))
    );
    let summary = admin.get("/api/summary?date=2026-03-09").await.ok();
    assert_eq!(
        summary["fat"],
        json!({ "limit": 50.0, "days": 3, "average": 48.0, "partly_over": 1 })
    );
    assert_eq!(
        summary["energy"],
        json!({ "target": 1800.0, "days": 3, "average": 1800.0, "partly_over": 1 })
    );
}
