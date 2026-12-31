//! What a usual day of a period had: averages of whole days only, and what
//! nobody knows never as if it were little.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{User, World};

/// A Monday, long before today.
const MONDAY: Date = Date::constant(2026, 3, 2);

/// Saturated fat, sugars and salt of one item.
type Details = [Value; 3];

fn known() -> Details {
    [json!(5.0), json!(10.0), json!(1.5)]
}

fn unknown() -> Details {
    [Value::Null, Value::Null, Value::Null]
}

/// 800 kcal, 35 g of protein, 100 g of carbohydrates, 20 g of fat, 25 g at most.
fn half(details: Details) -> Value {
    let [saturated_fat, sugars, salt] = details;
    json!({ "name": "jídlo", "grams": 400, "kcal": 800, "protein": 35, "carbs": 100, "fat": 20,
            "fat_high": 25, "fiber": 10, "saturated_fat": saturated_fat, "sugars": sugars, "salt": salt })
}

async fn eat(user: &User, day: i32, time: &str, items: Value) {
    let date = MONDAY.saturating_add(day.days());
    let key = format!("average-{date}-{}", time.replace(':', "-"));
    let entry = json!({ "key": key, "date": date, "time": time, "title": "Jídlo", "items": items });
    user.post("/api/entries", entry).await.ok();
}

/// A lunch and a dinner.
async fn whole_day(user: &User, day: i32, details: [Details; 2]) {
    for (time, details) in ["12:00", "18:30"].into_iter().zip(details) {
        eat(user, day, time, json!([half(details)])).await;
    }
}

async fn week(user: &User) -> Value {
    let path = "/api/statistics?from=2026-03-02&to=2026-03-08";
    user.get(path).await.ok()
}

#[tokio::test]
async fn only_whole_days_are_in_the_averages_and_in_the_shares() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let empty = week(&admin).await["all"].clone();
    assert_eq!(empty["energy_from"], Value::Null);
    assert_eq!(empty["details"]["salt"], Value::Null);
    for day in 0..3 {
        whole_day(&admin, day, [known(), known()]).await;
    }
    // Only a dinner, all of it fat: neither the average nor the shares have it.
    let lard = json!([{ "name": "sádlo", "grams": 100, "kcal": 900, "protein": 0, "carbs": 0, "fat": 100 }]);
    eat(&admin, 3, "18:30", lard).await;
    let shown = week(&admin).await;
    let all = &shown["all"];
    assert_eq!(
        (&all["written"], &all["complete"], &all["enough"]),
        (&json!(4), &json!(3), &json!(true))
    );
    let average = json!({ "kcal": 1600.0, "protein": 70.0, "carbs": 200.0, "fat": 40.0, "fat_high": 50.0,
                          "fiber": 20.0, "saturated_fat": 10.0, "sugars": 20.0, "salt": 3.0 });
    assert_eq!(all["average"], average);
    assert_eq!(
        all["details"],
        json!({ "saturated_fat": 10.0, "sugars": 20.0, "salt": 3.0,
                "days": { "saturated_fat": 3, "sugars": 3, "salt": 3 } })
    );
    // 360, 800 and 280 of 1600 kcal, by the likely fat; at most 450 are from it.
    assert_eq!(
        all["energy_from"],
        json!({ "fat": 23, "fat_high": 28, "carbs": 50, "protein": 17, "rest": 10 })
    );
    // The balance and the quarter say the same of the same days.
    let balance = admin.get("/api/weeks/2026-03-08").await.ok();
    assert_eq!(&balance["all"], all);
    let quarter = admin.get("/api/quarters/2026-03-08").await.ok();
    assert_eq!(&quarter["weeks"][12], all);
    for part in ["average", "details", "energy_from"] {
        assert_eq!(quarter["all"][part], all[part], "{part}");
    }
    assert_eq!(week(&eva).await["all"], empty);
}

#[tokio::test]
async fn what_most_food_does_not_say_makes_no_low_average() {
    let (_world, admin) = World::new().await;
    // An older part of the diary, a day with a half of it said, and new ones.
    for day in 0..2 {
        whole_day(&admin, day, [unknown(), unknown()]).await;
    }
    whole_day(&admin, 2, [known(), unknown()]).await;
    for day in 3..5 {
        whole_day(&admin, day, [known(), known()]).await;
    }
    let shown = week(&admin).await;
    let details = &shown["all"]["details"];
    // Two days are too few.
    assert_eq!(details["saturated_fat"], Value::Null);
    assert_eq!(
        details["days"],
        json!({ "saturated_fat": 2, "sugars": 2, "salt": 2 })
    );
    // What was there before stays as it was for who has an older page open.
    assert_eq!(shown["all"]["average"]["saturated_fat"], 5.0);
    let days = shown["days"].as_array().expect("days");
    let untold: Vec<_> = days.iter().map(|day| day["untold"].clone()).collect();
    let all = json!(["saturated_fat", "sugars", "salt"]);
    assert_eq!(
        untold,
        [all.clone(), all.clone(), all, json!([]), json!([])]
    );

    // The third one has a cube of sugar without values besides: at least so much.
    whole_day(&admin, 5, [known(), known()]).await;
    let sugar =
        json!([{ "name": "cukr", "grams": 5, "kcal": 20, "protein": 0, "carbs": 5, "fat": 0 }]);
    eat(&admin, 5, "15:00", sugar).await;
    let shown = week(&admin).await;
    let details = &shown["all"]["details"];
    assert_eq!(
        (&details["saturated_fat"], &details["sugars"]),
        (&json!(10.0), &json!(20.0))
    );
    assert_eq!(
        details["at_least"],
        json!(["saturated_fat", "sugars", "salt"])
    );
    assert_eq!(details["days"]["sugars"], 3);
    assert_eq!(shown["days"][5]["untold"], json!([]));
}

/// Days without any fat have nothing that the saturated fat could be most of.
#[tokio::test]
async fn food_without_fat_that_says_no_saturated_fat_is_not_known() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    for (user, saturated_fat) in [(&admin, Value::Null), (&eva, json!(0.0))] {
        for day in 0..3 {
            let mut rice = half([saturated_fat.clone(), json!(1.0), json!(0.5)]);
            (rice["fat"], rice["fat_high"]) = (json!(0.0), json!(0.0));
            for time in ["12:00", "18:30"] {
                eat(user, day, time, json!([rice.clone()])).await;
            }
        }
    }
    let silent = week(&admin).await;
    assert_eq!(silent["all"]["complete"], 3);
    let details = &silent["all"]["details"];
    assert_eq!(details["saturated_fat"], Value::Null);
    assert_eq!(
        details["days"],
        json!({ "saturated_fat": 0, "sugars": 3, "salt": 3 })
    );
    assert_eq!(silent["days"][0]["untold"], json!(["saturated_fat"]));
    let stated = week(&eva).await;
    assert_eq!(stated["all"]["details"]["saturated_fat"], 0.0);
    assert_eq!(stated["all"]["details"]["days"]["saturated_fat"], 3);
    assert_eq!(stated["days"][0]["untold"], json!([]));
}
