//! What follows from the diary: what to eat now, the last week, the energy
//! that is really needed, a report for a doctor.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{User, World, item};

async fn today(user: &User) -> Date {
    let session = user.get("/api/session").await.ok();
    let today = session["today"].as_str().expect("a day");
    today.parse().expect("a date")
}

fn before(day: Date, days: i32) -> Date {
    day.checked_sub(days.days()).expect("a date")
}

async fn eat(user: &User, day: Date, time: &str, title: &str, kcal: f64, fat: f64) -> Value {
    let entry = json!({
        "key": format!("{day}-{}", time.replace(':', "-")), "date": day, "time": time,
        "title": title, "flags": [], "items": [item(title, 300.0, kcal, fat)],
    });
    user.post("/api/entries", entry).await.ok()
}

/// 1800 kcal a day, with the diet 15 g of fat in a meal and 50 g a day.
async fn set_target(user: &User) {
    let profile = json!({ "manual": { "kcal": 1800 }, "diet": { "enabled": true } });
    let change = json!({ "revision": 0, "profile": profile });
    user.put("/api/profile", change).await.ok();
}

/// Of a list of meals.
fn titles_of(meals: &Value) -> Vec<&str> {
    let meals = meals.as_array().expect("meals").iter();
    meals
        .map(|meal| meal["title"].as_str().expect("a title"))
        .collect()
}

fn titles(answer: &Value) -> Vec<&str> {
    let suggestions = answer["suggestions"].as_array().expect("suggestions");
    let titles = suggestions.iter().map(|one| one["title"].as_str());
    titles.map(|title| title.expect("a title")).collect()
}

#[tokio::test]
async fn suggestions_are_usual_meals_that_fit() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    set_target(&admin).await;
    let today = today(&admin).await;
    let path = "/api/suggestions?meal=lunch";
    assert_eq!(titles(&admin.get(path).await.ok()), Vec::<&str>::new());

    for (title, days, time, kcal, fat) in [
        ("Kuře s rýží", &[3, 5, 7][..], "12:00", 500.0, 8.0),
        ("Čočka", &[4, 6], "18:00", 450.0, 6.0),
        ("Ryba", &[1, 8, 9, 10], "12:00", 400.0, 9.0),
        ("Smažený sýr", &[11, 12], "12:00", 700.0, 35.0),
        ("Pečené koleno", &[13, 14], "12:00", 1810.0, 12.0),
        ("Fazole", &[15, 16], "12:00", 400.0, 5.0),
        ("Těstoviny", &[17], "12:00", 500.0, 5.0),
        ("Kaše", &[2, 3, 4], "07:00", 300.0, 5.0),
        ("Gulášovka", &[18, 19], "12:00", 300.0, 9.0),
        ("Dávno", &[200, 201], "12:00", 300.0, 2.0),
    ] {
        for days in days {
            let entry = eat(&admin, before(today, *days), time, title, kcal, fat).await;
            if title == "Fazole" && *days == 15 {
                let path = format!("/api/entries/{}/trouble", entry["id"]);
                admin.post(&path, json!({})).await.ok();
            }
        }
    }
    let answer = admin.get(path).await.ok();
    // Not what was before a trouble, once only, in the morning or long ago; what
    // was yesterday is the last one.
    assert_eq!(
        titles(&answer),
        ["Kuře s rýží", "Gulášovka", "Čočka", "Ryba"],
        "{answer}"
    );
    assert_eq!(
        answer["left_out"],
        json!({ "fat": 0, "meal_fat": 1, "energy": 1, "today": 0, "troubles": 1, "unknown": 0, "examples": [
            { "title": "Pečené koleno", "fat_high": 12.0, "why": "energy" },
            { "title": "Smažený sýr", "fat_high": 35.0, "why": "meal_fat" },
        ] })
    );
    assert_eq!(
        answer["left"],
        json!({ "fat": 50.0, "kcal": 1800.0, "meal_fat": 15.0 })
    );
    let first = &answer["suggestions"][0];
    assert_eq!(
        first["why"],
        json!({ "count": 3, "at_this_meal": 3, "last": before(today, 3), "troubles": 0 })
    );
    assert_eq!(first["verdict"]["portion"], Value::Null);
    assert_eq!(first["after"], json!({ "fat": 42.0, "kcal": 1300.0 }));
    assert_eq!(admin.get(path).await.ok(), answer, "the same every time");
    assert_eq!(titles(&eva.get(path).await.ok()), Vec::<&str>::new());

    // Today's meals take away from the energy, the fat and the choice.
    eat(&admin, today, "00:05", "Čočka", 1400.0, 1.0).await;
    let later = admin.get(path).await.ok();
    assert_eq!(titles(&later), ["Gulášovka", "Ryba"]);
    let left_out = &later["left_out"];
    let counts =
        ["fat", "meal_fat", "energy", "today", "troubles", "unknown"].map(|why| &left_out[why]);
    assert_eq!(json!(counts), json!([0, 1, 2, 1, 1, 0]));
    // The one that is eaten more often is the first.
    assert_eq!(left_out["examples"].as_array().map(Vec::len), Some(3));
    assert_eq!(left_out["examples"][0]["title"], "Kuře s rýží");
    let kinds = &admin.get("/api/recent").await.ok()["meals"];
    let lentils = kinds.as_array().expect("meals").iter();
    let lentils = lentils.clone().find(|meal| meal["title"] == "Čočka");
    let lentils = lentils.expect("eaten three times");
    assert_eq!(
        (&lentils["kinds"], &lentils["fat_high"], &lentils["photo"]),
        (
            &json!({ "dinner": 2, "late_snack": 1 }),
            &json!(1.0),
            &Value::Null
        )
    );

    // Not even the whole rest of the day is enough for one of them now.
    eat(&admin, today, "00:10", "Slanina", 10.0, 20.0).await;
    let answer = admin.get(path).await.ok();
    let left_out = &answer["left_out"];
    assert_eq!(
        (&left_out["fat"], &left_out["meal_fat"]),
        (&json!(1), &json!(0))
    );
    // That was no lunch, so all of its limit is left; the soup now is.
    assert_eq!(answer["left"]["meal_fat"], 15.0);
    let soup = json!({ "key": "soup-now-1", "meal": "lunch", "flags": [],
                       "items": [item("polévka", 300.0, 100.0, 4.0)] });
    admin.post("/api/entries", soup).await.ok();
    let left = &admin.get(path).await.ok()["left"];
    assert_eq!(left["meal_fat"], 11.0);
    let without_diet = eva.get(path).await.ok();
    assert_eq!(without_diet["left"]["meal_fat"], Value::Null);
    eva.start_diet().await;
    for days in [3, 4] {
        eat(&eva, before(today, days), "12:00", "Husa", 700.0, 60.0).await;
    }
    let left_out = &eva.get(path).await.ok()["left_out"];
    let goose = json!([{ "title": "Husa", "fat_high": 60.0, "why": "fat" }]);
    assert_eq!(left_out["examples"], goose, "more than a day allows");
}

#[tokio::test]
async fn what_is_left_out_has_a_few_examples_by_the_upper_fat() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    let today = today(&admin).await;
    for (days, title) in [(3, "Husa"), (4, "Kachna"), (5, "Koleno"), (6, "Řízek")] {
        let mut much = item(title, 300.0, 600.0, 10.0);
        much["fat_high"] = json!(60.0);
        for (key, days) in [("a", days), ("b", days + 7)] {
            let entry = json!({ "key": format!("much-{key}-{days}"), "date": before(today, days),
                                "time": "12:00", "title": title, "flags": [], "items": [much] });
            admin.post("/api/entries", entry).await.ok();
        }
    }
    let answer = admin.get("/api/suggestions?meal=lunch").await.ok();
    let left_out = &answer["left_out"];
    assert_eq!(left_out["fat"], 4, "{answer}");
    let example = |title: &str| json!({ "title": title, "fat_high": 60.0, "why": "fat" });
    let few = ["Husa", "Kachna", "Koleno"].map(example);
    assert_eq!(left_out["examples"], json!(few));
}

#[tokio::test]
async fn an_own_meal_is_suggested_once_and_not_what_was_eaten_today() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let own = async |title: &str, key: &str| {
        let items = json!([item(title, 100.0, 200.0, 2.0)]);
        let entry = json!({ "key": format!("{key}-e"), "date": before(today, 100), "time": "12:00",
                            "title": title, "items": items, "flags": [] });
        let entry = admin.post("/api/entries", entry).await.ok();
        let meal = json!({ "key": key, "entry_id": entry["id"] });
        admin.post("/api/meals", meal).await.ok()
    };
    let salad = own("Salát", "own-meal-1").await;
    own("Rohlík", "own-meal-2").await;
    own("2 rohlíky", "own-meal-3").await;
    eat(&admin, before(today, 2), "12:00", "salat", 210.0, 3.0).await;
    let path = "/api/suggestions?meal=dinner";
    let answer = admin.get(path).await.ok();
    assert_eq!(titles(&answer).len(), 2, "one of the rolls: {answer}");
    let found = &answer["suggestions"][0];
    assert_eq!(
        (&found["title"], &found["meal_id"], &found["why"]["count"]),
        (&json!("Salát"), &salad["id"], &json!(1))
    );
    assert_eq!(found["totals"]["kcal"], 200.0, "as it was saved");
    let meals = admin.get("/api/meals").await.ok();
    let meals = meals.as_array().expect("meals");
    let kinds = meals.iter().find(|meal| meal["title"] == "Salát");
    assert_eq!(kinds.expect("a meal")["kinds"], json!({ "lunch": 1 }));
    eat(&admin, today, "00:01", "rohlík", 210.0, 3.0).await;
    let answer = admin.get(path).await.ok();
    assert_eq!(titles(&answer), ["Salát"], "both rolls are gone");
}

#[tokio::test]
async fn the_last_week_is_summed_up() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    set_target(&admin).await;
    let monday: Date = "2026-03-02".parse().expect("a Monday");
    let day = |n: i32| monday.checked_add(n.days()).expect("a date");
    let path = "/api/summary?date=2026-03-11";
    let empty = admin.get(path).await.ok();
    assert_eq!(
        (&empty["from"], &empty["to"], &empty["enough"]),
        (&json!("2026-03-02"), &json!("2026-03-08"), &json!(false))
    );
    assert_eq!(
        (&empty["fat"], &empty["swap"]),
        (&Value::Null, &Value::Null)
    );

    // The week before: 40 g and 1700 kcal a day.
    for n in -7..-3 {
        eat(&admin, day(n), "12:00", "Těstoviny", 900.0, 10.0).await;
        eat(&admin, day(n), "18:00", "Rizoto", 800.0, 30.0).await;
    }
    for (n, dinner, kcal, fat) in [
        (0, "Smažený sýr", 1000.0, 45.0),
        (1, "Smažený sýr", 1100.0, 55.0),
        (2, "Kuře s rýží", 800.0, 10.0),
        (3, "Kuře s rýží", 800.0, 10.0),
    ] {
        eat(&admin, day(n), "12:00", "Těstoviny", 900.0, 10.0).await;
        eat(&admin, day(n), "18:00", dinner, kcal, fat).await;
    }
    let whole = admin.get(path).await.ok();
    assert_eq!(whole["change"], json!({ "fat": 0.0, "energy": 125.0 }));
    // One meal is not a whole day, and Monday is another week.
    eat(&admin, day(4), "12:00", "Těstoviny", 900.0, 10.0).await;
    eat(&admin, day(7), "12:00", "Husa", 900.0, 90.0).await;
    for (n, kg) in [(-7, 70.0), (0, 69.8), (6, 69.6)] {
        let path = format!("/api/weights/{}", day(n));
        admin.put(&path, json!({ "kg": kg })).await;
    }
    let shown = admin.get(path).await.ok();
    assert_eq!(
        (&shown["written"], &shown["complete"], &shown["enough"]),
        (&json!(5), &json!(4), &json!(true))
    );
    assert_eq!(
        shown["fat"],
        json!({ "limit": 50.0, "days": 2, "average": 40.0, "partly_over": 0 })
    );
    assert_eq!(
        shown["energy"],
        json!({ "target": 1800.0, "days": 2, "average": 1825.0, "partly_over": 0 }),
        "1900 and 2000 are over by more than 5 %"
    );
    assert_eq!(
        shown["change"],
        Value::Null,
        "nobody knows the rest of a day"
    );
    assert_eq!(shown["fat_sources"][0]["title"], "Smažený sýr");
    assert_eq!(
        shown["fat_sources"][0]["entry"]["date"],
        json!(day(1)),
        "the one with the most"
    );
    assert!(shown["weight"]["trend"].is_f64());
    let swap = &shown["swap"];
    assert_eq!(
        (&swap["from"]["fat"], &swap["from"]["kcal"]),
        (&json!(50.0), &json!(1050.0)),
        "on average"
    );
    assert_eq!(swap["to"]["title"], "Těstoviny");
    assert_eq!(eva.get(path).await.ok()["written"], 0);
}

#[tokio::test]
async fn weeks_are_compared_only_when_all_their_days_are_whole() {
    let (world, admin) = World::new().await;
    let monday: Date = "2026-03-02".parse().expect("a Monday");
    let day = |n: i32| monday.checked_add(n.days()).expect("a date");
    // Only a dinner: over the limit already, or nobody knows whether.
    for (name, unfinished, over, change) in [
        ("eva", None, 0, json!({ "fat": -10.0, "energy": 0.0 })),
        ("ota", Some((3, 95.0)), 1, Value::Null),
        ("iva", Some((3, 20.0)), 0, Value::Null),
        ("jan", Some((-3, 95.0)), 0, Value::Null),
        ("jin", Some((-3, 20.0)), 0, Value::Null),
    ] {
        let user = world.user(&admin, name).await;
        set_target(&user).await;
        for (days, fat) in [(-7..-3, 20.0), (0..3, 15.0)] {
            for n in days {
                eat(&user, day(n), "12:00", "Těstoviny", 900.0, fat).await;
                eat(&user, day(n), "18:00", "Rizoto", 900.0, fat).await;
            }
        }
        if let Some((n, fat)) = unfinished {
            eat(&user, day(n), "18:00", "Smažený sýr", 900.0, fat).await;
        }
        let shown = user.get("/api/summary?date=2026-03-11").await.ok();
        assert_eq!(
            (&shown["enough"], &shown["fat"]["partly_over"]),
            (&json!(true), &json!(over)),
            "{name}"
        );
        assert_eq!(shown["change"], change, "{name}");
    }
}

#[tokio::test]
async fn a_leaner_meal_of_the_same_kind_is_offered() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let monday = i32::from(today.weekday().to_monday_zero_offset());
    let sunday = before(today, monday + 1);
    for n in 0..4 {
        let day = before(sunday, n);
        eat(&admin, day, "12:00", "Smažený sýr", 800.0, 40.0).await;
        eat(&admin, day, "18:00", "Rizoto", 700.0, 12.0).await;
        // Too little to replace a lunch, and never a lunch.
        eat(&admin, day, "15:00", "Jablko", 80.0, 0.5).await;
        eat(&admin, day, "07:00", "Kaše", 700.0, 5.0).await;
    }
    let shown = admin.get("/api/summary").await.ok();
    assert_eq!(
        (&shown["to"], &shown["enough"]),
        (&json!(sunday), &json!(true))
    );
    let swap = &shown["swap"];
    assert_eq!(
        (&swap["meal"], &swap["saves"]),
        (&json!("lunch"), &json!(28.0)),
        "{shown}"
    );
    assert_eq!(
        (&swap["from"]["title"], &swap["to"]["title"]),
        (&json!("Smažený sýr"), &json!("Rizoto"))
    );

    // Not one that may have more fat than is known.
    let last = admin.get(&format!("/api/days/{sunday}")).await.ok();
    let entries = last["entries"].as_array().expect("entries").iter();
    let risotto = entries.clone().find(|entry| entry["title"] == "Rizoto");
    let mut change = risotto.expect("the last one").clone();
    change["unknown"] = json!(["chilli olej"]);
    let path = format!("/api/entries/{}", change["id"]);
    admin.put(&path, change).await.ok();
    let shown = admin.get("/api/summary").await.ok();
    assert_eq!(
        (&shown["enough"], &shown["swap"]),
        (&json!(true), &Value::Null)
    );
}

#[tokio::test]
async fn a_swap_suits_the_diet_and_really_saves() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let today = today(&admin).await;
    let monday = i32::from(today.weekday().to_monday_zero_offset());
    for n in 0..3 {
        let day = before(today, monday + 1 + n);
        // Nothing eaten for lunch is leaner than the fattest one by enough
        // and within its limit.
        eat(&admin, day, "12:00", "Pečená kachna", 900.0, 45.0).await;
        eat(&admin, day, "12:30", "Bůček", 850.0, 17.0).await;
        eat(&admin, day, "18:00", "Vajíčková pomazánka", 400.0, 25.0).await;
        eat(&admin, day, "18:30", "Tvaroh s chlebem", 380.0, 4.0).await;
    }
    let swap = admin.get("/api/summary").await.ok()["swap"].clone();
    assert_eq!(
        (&swap["from"]["title"], &swap["to"]["title"], &swap["saves"]),
        (
            &json!("Vajíčková pomazánka"),
            &json!("Tvaroh s chlebem"),
            &json!(21.0)
        ),
        "{swap}"
    );
}

#[tokio::test]
async fn the_energy_follows_what_really_happens() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let code = async |user: &User| user.get("/api/energy").await.ok()["reason"]["code"].clone();
    assert_eq!(code(&admin).await, "no_profile");
    let today = today(&admin).await;
    let mut profile = json!({ "height_cm": 180, "birth_year": 1985, "sex": "male",
                              "activity": "light", "goal": "lose", "pace": 0.25 });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    admin
        .put(&format!("/api/weights/{today}"), json!({ "kg": 85 }))
        .await;
    assert_eq!(code(&admin).await, "few_data");

    // Eats 1900 kcal and the weight stands still: needs less than computed.
    for n in 1..=56 {
        let day = before(today, n);
        eat(&admin, day, "12:00", "Oběd", 1100.0, 20.0).await;
        eat(&admin, day, "18:00", "Večeře", 800.0, 20.0).await;
        if n % 3 == 0 {
            let path = format!("/api/weights/{day}");
            let kg = if n % 2 == 0 { 85.1 } else { 84.9 };
            admin.put(&path, json!({ "kg": kg })).await;
        }
    }
    let present = admin.get("/api/profile").await.ok()["target"]["kcal"].clone();
    let shown = admin.get("/api/energy").await.ok();
    let proposal = &shown["proposal"];
    assert_eq!(proposal["eaten"], 1900.0, "{shown}");
    assert_eq!(proposal["present"], present);
    let kcal = |value: &Value| value.as_f64().expect("a number");
    assert_eq!(
        kcal(&proposal["kcal"]),
        kcal(&present) - 150.0,
        "a small step"
    );
    assert_eq!(
        (&shown["data"]["days"], &shown["data"]["complete"]),
        (&json!(54), &json!(54))
    );

    // Nothing changed yet. A wrong number or an old profile is not accepted.
    let accept = |revision: i64, kcal: f64| {
        let body = json!({ "revision": revision, "kcal": kcal });
        admin.post("/api/energy/accept", body)
    };
    let wanted = kcal(&proposal["kcal"]);
    assert_eq!(accept(1, wanted - 100.0).await.status, 409);
    assert_eq!(accept(0, wanted).await.status, 409);
    assert_eq!(code(&eva).await, "no_profile");
    let accepted = accept(1, wanted).await.ok();
    assert_eq!(accepted["target"]["kcal"], json!(wanted));
    assert!(kcal(&accepted["profile"]["adjustment_kcal"]) < -100.0);
    let waiting = admin.get("/api/energy").await.ok();
    assert_eq!(waiting["proposal"], Value::Null);
    assert_eq!(
        (&waiting["reason"]["code"], &waiting["reason"]["until"]),
        (&json!("waiting"), &json!(before(today, -21)))
    );
    assert_eq!(accept(2, wanted).await.status, 409);
    // The days that led to it do not count again.
    assert_eq!(waiting["data"]["complete"], 0);

    // What was learned with another activity does not hold.
    profile = accepted["profile"].clone();
    profile["activity"] = json!("moderate");
    let change = json!({ "revision": 2, "profile": profile });
    let changed = admin.put("/api/profile", change).await.ok();
    assert_eq!(changed["profile"]["adjustment_kcal"], 0.0);
    profile["adjustment_kcal"] = json!(5000);
    let change = json!({ "revision": 3, "profile": profile });
    assert_eq!(admin.put("/api/profile", change).await.status, 422);
}

/// A woman who wants to lose, with the days of `kcal` up to yesterday and a
/// steady weight.
async fn steady(admin: &User, days: i32, kcal: impl Fn(i32) -> f64) -> Date {
    let today = today(admin).await;
    let profile = json!({ "height_cm": 168, "birth_year": 1981, "sex": "female",
                          "activity": "light", "goal": "lose", "pace": 0.25 });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    for n in 0..=days {
        let day = before(today, n);
        if n > 0 {
            eat(admin, day, "12:00", "Oběd", kcal(n) - 300.0, 10.0).await;
            eat(admin, day, "18:00", "Večeře", 300.0, 10.0).await;
        }
        if n % 2 == 0 {
            let path = format!("/api/weights/{day}");
            let known = admin.put(&path, json!({ "kg": 80 })).await;
            assert_eq!(known.status, 204);
        }
    }
    today
}

#[tokio::test]
async fn less_energy_is_never_proposed_next_to_too_little_food() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    steady(&admin, 56, |_| 1650.0).await;
    let shown = admin.get("/api/energy").await.ok();
    let proposal = &shown["proposal"];
    let kcal = |name: &str| proposal[name].as_f64().expect("a number");
    assert_eq!(kcal("kcal"), kcal("present") - 150.0, "{shown}");
    assert_eq!(kcal("need"), 1650.0);
    // The need less the pace would be under what the body takes at rest.
    assert_eq!(proposal["bound"], "step");
    assert!(kcal("wanted") < kcal("kcal"));

    // Five days with next to nothing written, the last of them yesterday.
    let few = |n| if n <= 5 { 600.0 } else { 1700.0 };
    let today = steady(&eva, 56, few).await;
    let week = eva.get(&format!("/api/weeks/{today}")).await.ok();
    assert_eq!(week["low_days"], 5);
    let shown = eva.get("/api/energy").await.ok();
    assert_eq!(shown["proposal"], Value::Null);
    assert_eq!(shown["reason"]["code"], "not_less", "{shown}");
}

#[tokio::test]
async fn less_energy_is_never_proposed_next_to_a_summary_that_says_to_eat_more() {
    let (world, admin) = World::new().await;
    let sunday = i32::from(today(&admin).await.weekday().to_monday_zero_offset()) + 1;
    let monday = sunday + 6;
    // Small days of the last week, how many days ago: too few of them, every
    // other day, and a row that began before the week and ended in it.
    for (name, small, low, too_little) in [
        ("eva", vec![monday - 1], 1, false),
        ("ota", vec![monday - 1, monday - 3], 2, false),
        ("iva", vec![monday - 1, monday - 3, monday - 5], 3, true),
        ("jan", vec![monday, monday + 1, monday + 2], 1, true),
        ("jin", vec![monday + 1, monday + 2, monday + 3], 0, true),
    ] {
        let user = world.user(&admin, name).await;
        let kcal = |n| if small.contains(&n) { 1300.0 } else { 1650.0 };
        steady(&user, 56, kcal).await;
        let summary = user.get("/api/summary").await.ok();
        // The row that ended before the week is only in the days before.
        let is_told = too_little && name != "jin";
        assert_eq!(
            (&summary["low"], &summary["too_little"]),
            (&json!(low), &json!(is_told)),
            "{name}: {summary}"
        );
        let energy = user.get("/api/energy").await.ok();
        assert_eq!(energy["proposal"].is_null(), too_little, "{name}: {energy}");
        if too_little {
            assert_eq!(energy["reason"]["code"], "not_less");
        }
    }
}

/// 900 kcal is far too little of the 1800, and more than 50 g of fat too much:
/// then the advice stays, only for something lean.
#[tokio::test]
async fn more_food_is_advised_whenever_it_is_known_to_be_little() {
    let (world, admin) = World::new().await;
    let monday = Date::constant(2026, 3, 2);
    let whole = |n: i32, kcal: f64, fat: f64| (n, true, kcal, fat);
    let dinner = |n: i32, fat: f64| (n, false, 900.0, fat);
    let usual = |n| whole(n, 1800.0, 30.0);
    let low = |n| whole(n, 900.0, 10.0);
    // The row up to Sunday, its advice, then the same of the whole week.
    for (name, days, row, now, too_little, then) in [
        (
            "eva",
            vec![low(4), low(5), low(6)],
            3,
            json!("any"),
            true,
            json!("any"),
        ),
        (
            "ota",
            vec![
                usual(0),
                usual(1),
                usual(2),
                dinner(4, 90.0),
                dinner(5, 90.0),
                dinner(6, 90.0),
            ],
            3,
            json!("unsure"),
            true,
            json!("unsure"),
        ),
        (
            "iva",
            vec![
                usual(0),
                usual(1),
                low(3),
                low(4),
                dinner(5, 10.0),
                dinner(6, 10.0),
            ],
            4,
            json!("unsure"),
            true,
            json!("unsure"),
        ),
        // One other day of the week was over.
        (
            "jan",
            vec![whole(0, 1800.0, 60.0), low(4), low(5), low(6)],
            3,
            json!("lean"),
            true,
            json!("lean"),
        ),
        // The row began before the week.
        (
            "jin",
            vec![low(-2), low(-1), low(0), usual(1), usual(2)],
            0,
            Value::Null,
            true,
            json!("any"),
        ),
        (
            "ela",
            vec![low(-2), whole(-1, 900.0, 60.0), low(0), usual(1), usual(2)],
            0,
            Value::Null,
            true,
            json!("lean"),
        ),
        // After the week, before it is looked back at.
        (
            "ida",
            vec![
                low(0),
                low(1),
                low(2),
                usual(5),
                usual(6),
                whole(8, 1800.0, 90.0),
            ],
            0,
            Value::Null,
            true,
            json!("lean"),
        ),
        (
            "una",
            vec![usual(0), usual(1), usual(2), low(3)],
            0,
            Value::Null,
            false,
            Value::Null,
        ),
    ] {
        let user = world.user(&admin, name).await;
        set_target(&user).await;
        for (n, is_whole, kcal, fat) in days {
            let day = monday.checked_add(n.days()).expect("a date");
            let rest = if is_whole { 400.0 } else { 0.0 };
            if is_whole {
                eat(&user, day, "12:00", "Oběd", rest, 0.0).await;
            }
            eat(&user, day, "18:00", "Večeře", kcal - rest, fat).await;
        }
        let week = user.get("/api/weeks/2026-03-08").await.ok();
        assert_eq!(
            (&week["low_days"], &week["eat_more"]),
            (&json!(row), &now),
            "{name}: {week}"
        );
        let summary = user.get("/api/summary?date=2026-03-11").await.ok();
        assert_eq!(
            (&summary["too_little"], &summary["eat_more"]),
            (&json!(too_little), &then),
            "{name}: {summary}"
        );
    }

    // Today is no part of the row, but the fat in it is eaten.
    let today = today(&admin).await;
    set_target(&admin).await;
    for ago in 1..=3 {
        eat(&admin, before(today, ago), "12:00", "Oběd", 400.0, 5.0).await;
        eat(&admin, before(today, ago), "18:00", "Večeře", 500.0, 5.0).await;
    }
    let now = async || {
        let week = admin.get(&format!("/api/weeks/{today}")).await.ok();
        (week["low_days"].clone(), week["eat_more"].clone())
    };
    assert_eq!(now().await, (json!(3), json!("any")));
    eat(&admin, today, "00:01", "Smažený sýr", 900.0, 90.0).await;
    assert_eq!(now().await, (json!(3), json!("lean")));
}

#[tokio::test]
async fn small_days_are_told_also_without_a_target() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let monday = Date::constant(2026, 3, 2);
    for n in 0..7 {
        let day = monday.checked_add(n.days()).expect("a date");
        let kcal = if n % 2 == 1 { 225.0 } else { 900.0 };
        eat(&admin, day, "12:00", "Oběd", kcal, 8.0).await;
        eat(&admin, day, "18:00", "Večeře", kcal, 8.0).await;
    }
    let week = admin.get("/api/summary?date=2026-03-11").await.ok();
    assert_eq!(
        (&week["energy"], &week["fat"]["days"]),
        (&Value::Null, &json!(7))
    );
    assert_eq!(
        (&week["low"], &week["too_little"]),
        (&json!(3), &json!(true))
    );
    // The report marks the same days.
    let report = admin.get("/api/report?from=2026-03-02&to=2026-03-08").await;
    let report = report.ok();
    let days = report["fat"]["days"].as_array().expect("days").iter();
    assert_eq!(days.filter(|day| day["low"] == true).count(), 3);
}

#[tokio::test]
async fn the_lowest_target_is_not_said_to_fit_when_the_weight_stands_still() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let profile = json!({ "height_cm": 155, "birth_year": today.year() - 70, "sex": "female",
                          "activity": "moderate", "goal": "lose", "pace": 0.5 });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    for n in 0..=40 {
        let day = before(today, n);
        if n > 0 {
            eat(&admin, day, "12:00", "Oběd", 800.0, 10.0).await;
            eat(&admin, day, "18:00", "Večeře", 600.0, 10.0).await;
        }
        let path = format!("/api/weights/{day}");
        assert_eq!(admin.put(&path, json!({ "kg": 67.3 })).await.status, 204);
    }
    let target = &admin.get("/api/profile").await.ok()["target"];
    assert_eq!(
        (&target["kcal"], &target["bounds"]["kcal"]),
        (&json!(1350.0), &json!("too_little"))
    );
    let shown = admin.get("/api/energy").await.ok();
    assert_eq!(shown["proposal"], Value::Null);
    let reason = &shown["reason"];
    assert_eq!(reason["code"], "lowest", "{shown}");
    let message = reason["message"].as_str().expect("a message");
    assert!(message.contains("víc pohybu"), "{message}");
}

#[tokio::test]
async fn a_target_is_not_said_to_fit_before_it_is_known() {
    let (_world, admin) = World::new().await;
    steady(&admin, 42, |_| 2200.0).await;
    let shown = admin.get("/api/energy").await.ok();
    let reason = &shown["reason"];
    assert_eq!(reason["code"], "not_sure", "{shown}");
    assert_eq!(reason["days"], 14);
    assert_eq!(reason["over"]["eaten"], 2200.0);
    let target = &admin.get("/api/profile").await.ok()["target"]["kcal"];
    assert_eq!(reason["over"]["target"], *target);
}

#[tokio::test]
async fn a_refused_energy_is_not_proposed_for_weeks() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let profile = json!({ "height_cm": 180, "birth_year": 1985, "sex": "male",
                          "activity": "light", "goal": "keep" });
    let change = json!({ "revision": 0, "profile": profile });
    admin.put("/api/profile", change).await.ok();
    let path = format!("/api/weights/{today}");
    admin.put(&path, json!({ "kg": 85 })).await;
    let refused = admin.post("/api/energy/refuse", json!({})).await;
    assert_eq!(refused.status, 204);
    let shown = admin.get("/api/energy").await.ok();
    assert_eq!(
        (&shown["reason"]["code"], &shown["reason"]["until"]),
        (&json!("waiting"), &json!(before(today, -21)))
    );
}

#[tokio::test]
async fn a_report_has_all_for_a_doctor() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    set_target(&admin).await;
    let first: Date = "2026-03-01".parse().expect("a date");
    let day = |n: i32| first.checked_add(n.days()).expect("a date");
    for n in 0..12 {
        eat(&admin, day(n), "12:00", "Oběd", 900.0, 10.0 + f64::from(n)).await;
        eat(&admin, day(n), "18:00", "Večeře", 800.0, 35.0).await;
    }
    eat(&admin, day(20), "12:00", "Jen oběd", 800.0, 15.0).await;
    let trouble = json!({ "key": "trouble-01", "date": day(3), "time": "20:00", "strength": 3 });
    admin.post("/api/troubles", trouble).await.ok();
    // Marked a day before the period, came in it.
    let before = eat(&admin, before(first, 1), "22:00", "Řízek", 800.0, 40.0).await;
    let path = format!("/api/entries/{}/trouble", before["id"]);
    admin.post(&path, json!({ "hours": 4 })).await.ok();
    for (n, kg) in [(0, 80.0), (10, 79.0), (25, 78.5)] {
        let path = format!("/api/weights/{}", day(n));
        admin.put(&path, json!({ "kg": kg })).await;
    }

    let path = "/api/report?from=2026-03-01&to=2026-03-31";
    let report = admin.get(path).await.ok();
    assert_eq!(
        report["diary"],
        json!({ "days": 31, "written": 13, "complete": 12, "missing": 0, "from_packages": false })
    );
    let fat = &report["fat"];
    assert_eq!(
        (&fat["limit"], &fat["over"], &fat["average"]),
        (&json!(50.0), &json!(6), &json!(50.5))
    );
    assert_eq!(fat["days"].as_array().map(Vec::len), Some(13));
    assert_eq!(fat["days"][12]["complete"], false);
    let troubles = report["troubles"].as_array().expect("troubles");
    let meals = |n: usize| {
        let meals = troubles[n]["meals"].as_array().expect("meals");
        let titles = meals.iter().map(|meal| meal["title"].as_str());
        titles.map(Option::unwrap).collect::<Vec<_>>()
    };
    assert_eq!(troubles.len(), 2);
    assert_eq!((meals(0), meals(1)), (vec!["Řízek"], vec!["Večeře"]));
    assert_eq!(troubles[0]["date"], "2026-03-01");
    let fattiest = report["fattiest"].as_array().expect("meals");
    assert_eq!(fattiest.len(), 10);
    assert_eq!(
        (&fattiest[0]["title"], &fattiest[0]["date"]),
        (&json!("Večeře"), &json!("2026-03-01"))
    );
    assert_eq!(report["weight"]["points"].as_array().map(Vec::len), Some(3));
    assert!(
        report["weight"]["change"]
            .as_f64()
            .is_some_and(|kg| kg < 0.0)
    );
    assert_eq!(report["patterns"]["troubles"], 2);

    let of = |to: &str| format!("/api/report?from=2026-03-01&to={to}");
    assert_eq!(admin.get(&of("2026-05-31")).await.status, 200, "92 days");
    let long = admin.get(&of("2026-06-01")).await;
    assert_eq!(long.status, 422);
    assert!(long.message().contains("92"), "{}", long.text);
    let hers = eva.get(path).await.ok();
    assert_eq!(
        (
            &hers["diary"]["written"],
            &hers["troubles"],
            &hers["fattiest"]
        ),
        (&json!(0), &json!([]), &json!([]))
    );
}

#[tokio::test]
async fn a_report_of_a_thin_diary_says_what_it_is() {
    let (_world, admin) = World::new().await;
    set_target(&admin).await;
    let day = |n: i8| Date::constant(2026, 3, n);
    // A breakfast and snacks, two main meals with next to nothing, a usual day.
    for (n, time, title, kcal, fat) in [
        (1, "07:00", "Kaše", 300.0, 4.0),
        (1, "10:00", "Jablko", 52.0, 0.0),
        (1, "15:00", "Jogurt", 100.0, 4.0),
        (2, "07:00", "Kaše", 300.0, 4.0),
        (2, "18:00", "Polévka", 200.0, 5.0),
        (3, "12:00", "Rizoto", 900.0, 8.0),
        (3, "18:00", "Ryba", 900.0, 14.0),
    ] {
        eat(&admin, day(n), time, title, kcal, fat).await;
    }
    for n in 1..=3 {
        let key = format!("trouble-0{n}");
        let trouble = json!({ "key": key, "date": day(n), "time": "20:00" });
        admin.post("/api/troubles", trouble).await.ok();
    }
    let path = "/api/report?from=2026-03-01&to=2026-03-31";
    let report = admin.get(path).await.ok();
    let diary = &report["diary"];
    assert_eq!(
        (&diary["written"], &diary["complete"]),
        (&json!(3), &json!(2))
    );
    let days = report["fat"]["days"].as_array().expect("days").iter();
    let marks: Vec<_> = days
        .map(|day| (day["complete"].clone(), day["low"].clone()))
        .collect();
    let [yes, no] = [true, false].map(Value::from);
    assert_eq!(
        marks,
        [
            (no.clone(), no.clone()),
            (yes.clone(), yes.clone()),
            (yes, no)
        ]
    );
    assert_eq!(report["fat"]["average"], 15.5, "the low day is in it");
    // Nothing is over the limit of a meal, 15 g.
    assert_eq!(report["patterns"]["troubles"], 3);
    assert_eq!(report["patterns"]["fat"], Value::Null);
    assert_eq!(titles_of(&report["fattiest"]), ["Ryba", "Rizoto"]);

    // Without the diet its limit says nothing.
    let shown = admin.get("/api/profile").await.ok();
    let mut profile = shown["profile"].clone();
    profile["diet"]["enabled"] = json!(false);
    let change = json!({ "revision": shown["revision"], "profile": profile });
    admin.put("/api/profile", change).await.ok();
    eat(&admin, day(4), "12:00", "Kachna", 900.0, 15.1).await;
    let report = admin.get(path).await.ok();
    assert_eq!(titles_of(&report["fattiest"]), ["Kachna"]);
}

#[tokio::test]
async fn a_late_breakfast_is_a_breakfast() {
    let (_world, admin) = World::new().await;
    let day = |n: i8| Date::constant(2026, 3, n);
    for (n, times) in [
        (1, &["10:00", "18:00"][..]),
        (2, &["07:00", "10:00", "15:00", "22:00"]),
        (3, &["10:00", "15:00"]),
        (4, &["07:00", "10:00", "12:00"]),
        (5, &["15:00", "18:00"]),
    ] {
        for time in times {
            eat(&admin, day(n), time, "Něco", 500.0, 5.0).await;
        }
    }
    let path = "/api/report?from=2026-03-01&to=2026-03-31";
    let report = admin.get(path).await.ok();
    let days = report["fat"]["days"].as_array().expect("days").iter();
    let whole: Vec<_> = days.map(|day| day["complete"] == true).collect();
    assert_eq!(whole, [true, false, false, true, false]);
}

#[tokio::test]
async fn a_meal_is_usual_where_it_was_four_times_in_thirty_days() {
    let (_world, admin) = World::new().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today: Date = today.as_str().expect("a date").parse().expect("a date");
    let own = json!({ "key": "usual-own-1", "title": "Tvaroh", "flags": [],
                      "items": [item("tvaroh", 100.0, 100.0, 4.0)] });
    admin.post("/api/meals", own).await.ok();
    for (title, time, days) in [
        ("Kaše", "07:30", &[0, 1, 15, 29][..]),
        ("Kaše", "12:30", &[2, 3, 4]),
        // Once it was too long ago.
        ("Chléb", "07:40", &[1, 2, 3, 30]),
        ("Tvaroh", "07:30", &[5, 6, 7, 8]),
    ] {
        for days in days {
            eat(&admin, before(today, *days), time, title, 200.0, 4.0).await;
        }
    }
    let usual_at = async |path: &str| {
        let answer = admin.get(path).await.ok();
        let meals = answer.get("meals").unwrap_or(&answer).as_array().cloned();
        let meals = meals.expect("meals").into_iter();
        let meals = meals.map(|meal| json!([meal["title"], meal["usual_at"]]));
        Value::from(meals.collect::<Vec<_>>())
    };
    assert_eq!(
        usual_at("/api/recent").await,
        json!([
            ["Kaše", ["breakfast"]],
            ["Chléb", []],
            ["Tvaroh", ["breakfast"]]
        ])
    );
    assert_eq!(
        usual_at("/api/meals").await,
        json!([["Tvaroh", ["breakfast"]]])
    );
    assert_eq!(admin.get("/api/recent").await.ok()["meals"][0]["fat"], 4.0);

    // Not once troubles come after it.
    let recent = admin.get("/api/recent").await.ok();
    let curd = recent["meals"][2]["entry_id"].as_i64().expect("an entry");
    for id in curd..curd + 4 {
        let path = format!("/api/entries/{id}/trouble");
        admin.post(&path, json!({})).await;
    }
    assert_eq!(usual_at("/api/meals").await, json!([["Tvaroh", []]]));
}

#[tokio::test]
async fn a_meal_of_the_diary_is_judged_as_if_eaten_again() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    admin.start_diet().await;
    let today = admin.get("/api/session").await.ok()["today"].clone();
    let today: Date = today.as_str().expect("a date").parse().expect("a date");
    eat(&admin, before(today, 2), "12:00", "Husa", 700.0, 30.0).await;
    eat(&admin, today, "08:00", "Koláč", 400.0, 14.0).await;
    let path = format!("/api/entries/1/again?date={today}&time=12:00");
    let answer = admin.get(&path).await.ok();
    assert_eq!(
        (
            &answer["title"],
            &answer["totals"]["fat"],
            &answer["after"]["fat"]
        ),
        (&json!("Husa"), &json!(30.0), &json!(6.0))
    );
    assert_eq!(answer["verdict"]["level"], "avoid");
    assert_eq!(answer["diet"]["eaten"], 14.0);
    assert_eq!(
        admin.get("/api/entries/3").await.status,
        404,
        "nothing written"
    );
    assert_eq!(eva.get(&path).await.status, 404);

    let unknown = json!({ "key": "partly-001", "date": before(today, 1), "title": "Salát", "flags": [],
                          "items": [item("salát", 100.0, 20.0, 0.5)], "unknown": ["zálivka"] });
    let id = admin.post("/api/entries", unknown).await.ok()["id"].clone();
    let path = format!("/api/entries/{id}/again");
    let answer = admin.get(&path).await.ok();
    assert_eq!(answer["unknown"], json!(["zálivka"]));
    assert_eq!(answer["verdict"]["level"], "careful");
    assert_eq!(answer["verdict"]["causes"], json!(["incomplete"]));
}
