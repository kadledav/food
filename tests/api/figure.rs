//! The waist, and keeping the weight once it is reached.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::world::{Answer, User, World};

async fn today(user: &User) -> Date {
    let session = user.get("/api/session").await.ok();
    let today = session["today"].as_str().expect("a day");
    today.parse().expect("a date")
}

async fn weigh(user: &User, day: Date, kg: f64) {
    let weight = json!({ "kg": kg, "sure": true });
    let answer = user.put(&format!("/api/weights/{day}"), weight).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

/// The same weight every second day, over so many days up to `ago` days ago.
async fn weigh_for(user: &User, today: Date, days: i32, ago: i32, kg: f64) {
    for back in (ago..ago + days).step_by(2) {
        weigh(user, today - back.days(), kg).await;
    }
}

async fn change_profile(user: &User, change: Value) -> Answer {
    let shown = user.get("/api/profile").await.ok();
    let mut profile = shown["profile"].clone();
    let all = profile.as_object_mut().expect("an object");
    all.extend(change.as_object().expect("an object").clone());
    let change = json!({ "revision": shown["revision"], "profile": profile });
    user.put("/api/profile", change).await
}

/// 170 cm: the healthy range is from 53.5 kg up. Loses to 60 kg.
fn losing() -> Value {
    json!({ "height_cm": 170, "birth_year": 1990, "sex": "female", "activity": "light",
            "goal": "lose", "pace": 0.25, "target_weight_kg": 60 })
}

async fn keeping(user: &User) -> Value {
    user.get("/api/keeping").await.ok()
}

const NOTHING: Value = Value::Null;

#[tokio::test]
async fn keeping_is_offered_once_the_trend_is_there_and_changes_the_target() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let nothing = json!({ "offer": null, "kept": null, "away": null });
    assert_eq!(keeping(&admin).await, nothing);
    change_profile(&admin, losing()).await.ok();
    // One light day is no trend, nor is a weight still above.
    weigh(&admin, today, 59.8).await;
    assert_eq!(keeping(&admin).await, nothing);
    weigh_for(&admin, today, 20, 0, 60.5).await;
    assert_eq!(keeping(&admin).await, nothing);

    weigh_for(&admin, today, 28, 0, 60.1).await;
    let shown = admin.get("/api/profile").await.ok();
    let offer = keeping(&admin).await["offer"].clone();
    assert_eq!(
        (&offer["reached"], &offer["kg"]),
        (&json!(60.0), &json!(60.0))
    );
    assert_eq!(offer["present"], shown["target"]["kcal"]);
    // Another offer than the one on the server.
    let accept = |revision: &Value, kg: f64| {
        admin.post(
            "/api/keeping/accept",
            json!({ "revision": revision, "kg": kg }),
        )
    };
    assert_eq!(accept(&shown["revision"], 61.0).await.status, 409);
    assert_eq!(accept(&json!(99), 60.0).await.status, 409);
    let kept = accept(&shown["revision"], 60.0).await.ok();
    assert_eq!(kept["profile"]["goal"], "keep");
    assert_eq!(kept["profile"]["target_weight_kg"], 60.0);
    assert_eq!(kept["target"]["kcal"], offer["kcal"]);
    assert_eq!(kept["target"]["bounds"]["kcal"], NOTHING);
    assert_eq!(
        keeping(&admin).await,
        json!({ "offer": null, "kept": { "kg": 60.0, "since": today }, "away": null })
    );
    assert_eq!(accept(&kept["revision"], 60.0).await.status, 409, "done");
    // Nobody is on a way any more.
    let path = format!("/api/weights/trend?from={today}&to={today}");
    assert_eq!(admin.get(&path).await.ok()["goal"], NOTHING);
    // Another goal ends it.
    change_profile(&admin, json!({ "goal": "gain", "target_weight_kg": 65 }))
        .await
        .ok();
    assert_eq!(keeping(&admin).await, nothing);
}

#[tokio::test]
async fn a_refused_offer_does_not_come_back() {
    let (world, admin) = World::new().await;
    let today = today(&admin).await;
    change_profile(&admin, losing()).await.ok();
    weigh_for(&admin, today, 28, 0, 60.0).await;
    let refuse = json!({ "reached": 60 });
    assert_eq!(
        admin
            .post("/api/keeping/refuse", refuse.clone())
            .await
            .status,
        204
    );
    assert_eq!(keeping(&admin).await["offer"], NOTHING);
    // Not even after the weight was somewhere else, nor after another try.
    change_profile(&admin, json!({ "goal": null })).await.ok();
    change_profile(&admin, json!({ "goal": "lose" })).await.ok();
    assert_eq!(keeping(&admin).await["offer"], NOTHING);
    // Another weight is another goal.
    change_profile(&admin, json!({ "target_weight_kg": 58 }))
        .await
        .ok();
    weigh_for(&admin, today, 28, 0, 58.0).await;
    let offer = keeping(&admin).await["offer"].clone();
    assert_eq!(offer["kg"], 58.0);
    // It is only about this user.
    let eva = world.user(&admin, "eva").await;
    change_profile(&eva, losing()).await.ok();
    weigh_for(&eva, today, 28, 0, 60.0).await;
    assert_eq!(keeping(&eva).await["offer"]["kg"], 60.0);

    // A child is to grow.
    let young = today.year() - 17;
    change_profile(&eva, json!({ "birth_year": young }))
        .await
        .ok();
    assert_eq!(keeping(&eva).await["offer"], NOTHING);
}

#[tokio::test]
async fn it_is_said_once_that_the_weight_went_away() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    change_profile(&admin, losing()).await.ok();
    weigh_for(&admin, today, 28, 0, 60.0).await;
    let revision = admin.get("/api/profile").await.ok()["revision"].clone();
    let accept = json!({ "revision": revision, "kg": 60 });
    let kept = admin.post("/api/keeping/accept", accept).await.ok();
    let away = async || keeping(&admin).await["away"].clone();
    let tell = async |away: &Value| {
        let told = json!({ "date": away["date"] });
        assert_eq!(admin.post("/api/keeping/told", told).await.status, 204);
    };

    // The past moves instead of the calendar: 120 days ago it all began.
    for ago in (0..28).step_by(2) {
        admin
            .delete(&format!("/api/weights/{}", today - ago.days()))
            .await;
    }
    weigh_for(&admin, today, 28, 92, 60.0).await;
    // A single weighing after a pause is not enough, whatever it says.
    weigh(&admin, today - 60.days(), 63.0).await;
    assert_eq!(away().await, NOTHING);

    // 1.5 kg is still there, a little more is not.
    weigh_for(&admin, today, 28, 0, 61.5).await;
    assert_eq!(away().await, NOTHING);
    weigh_for(&admin, today, 28, 0, 61.6).await;
    let up = away().await;
    // The target does not grow with the weight, or it would lead away further.
    let target = admin.get("/api/profile").await.ok()["target"]["kcal"].clone();
    assert_eq!(target, kept["target"]["kcal"]);
    let day = admin.get(&format!("/api/days/{today}")).await.ok();
    assert_eq!(day["target"]["kcal"], target);
    assert_eq!(
        up,
        json!({ "by": 1.6, "trend": 61.6, "date": today, "advice": "lose_slowly" })
    );
    // It stays until the user knows, and then it is quiet.
    assert_eq!(away().await, up);
    tell(&json!({ "date": today - 1.day() })).await;
    assert_eq!(away().await, NOTHING);
    weigh(&admin, today, 62.4).await;
    assert_eq!(away().await, NOTHING);
    // What came late does not take it back.
    tell(&json!({ "date": today - 40.days() })).await;
    assert_eq!(away().await, NOTHING);
}

#[tokio::test]
async fn it_is_said_again_only_after_the_weight_came_back() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    change_profile(&admin, losing()).await.ok();
    weigh_for(&admin, today, 28, 0, 60.0).await;
    change_profile(&admin, json!({ "goal": "keep" })).await.ok();
    assert_eq!(keeping(&admin).await["kept"]["kg"], 60.0);
    let away = async || keeping(&admin).await["away"].clone();
    // Told 90 days ago, while it was up.
    weigh_for(&admin, today, 28, 90, 62.0).await;
    let told = json!({ "date": today - 90.days() });
    admin.post("/api/keeping/told", told).await;
    // Since then only down to 61.3, now away again.
    weigh_for(&admin, today, 28, 46, 61.3).await;
    weigh_for(&admin, today, 28, 0, 58.0).await;
    for ago in (28..46).step_by(2) {
        weigh(&admin, today - ago.days(), 61.3).await;
    }
    weigh_for(&admin, today, 28, 0, 61.8).await;
    assert_eq!(away().await, NOTHING);
    // This time it was back in between.
    weigh_for(&admin, today, 28, 40, 60.4).await;
    assert_eq!(away().await["by"], 1.8);
    // Under it there is another thing to do, and another one under what is healthy.
    weigh_for(&admin, today, 28, 0, 58.0).await;
    assert_eq!(away().await["advice"], "eat_more");
    // Not after a day over the limit of fat, there is nothing to do then.
    change_profile(&admin, json!({ "diet": { "enabled": true } }))
        .await
        .ok();
    assert_eq!(away().await["advice"], "eat_more");
    let item = json!({ "name": "smažený sýr", "grams": 300, "kcal": 900, "protein": 30, "carbs": 40,
                       "fat": 90, "fat_high": 90, "fiber": 1 });
    let dinner = json!({ "key": "fatty-dinner", "date": today - 1.day(), "time": "18:00",
                         "title": "Smažený sýr", "flags": [], "items": [item] });
    admin.post("/api/entries", dinner).await.ok();
    assert_eq!(
        (&away().await["advice"], &away().await["by"]),
        (&NOTHING, &json!(-2.0))
    );
    weigh_for(&admin, today, 28, 0, 53.0).await;
    assert_eq!(away().await["advice"], "doctor");
    // Weights of long ago say nothing.
    for ago in (0..28).step_by(2) {
        admin
            .delete(&format!("/api/weights/{}", today - ago.days()))
            .await;
    }
    assert_eq!(away().await, NOTHING);
}

#[tokio::test]
async fn losing_is_no_new_goal_at_the_healthy_limit() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let shown = change_profile(&admin, json!({ "height_cm": 170 }))
        .await
        .ok();
    assert_eq!(shown["may_lose"], true, "nobody knows the weight");
    weigh(&admin, today, 53.6).await;
    let shown = admin.get("/api/profile").await.ok();
    assert_eq!(shown["may_lose"], true);
    for kg in [53.5, 50.0] {
        weigh(&admin, today, kg).await;
        let shown = admin.get("/api/profile").await.ok();
        assert_eq!(shown["may_lose"], false, "{kg}");
        let refused = change_profile(&admin, json!({ "goal": "lose" })).await;
        assert_eq!(refused.status, 422);
        assert!(refused.message().contains("držet váhu nebo přibrat"));
        for goal in ["keep", "gain"] {
            change_profile(&admin, json!({ "goal": goal })).await.ok();
        }
    }
    // Who had it before keeps it, and nothing is taken off.
    weigh(&admin, today, 60.0).await;
    change_profile(&admin, losing()).await.ok();
    weigh(&admin, today, 53.0).await;
    let shown = change_profile(&admin, json!({ "hand_cm": 18 })).await.ok();
    assert_eq!(shown["target"]["bounds"]["kcal"], "under_healthy");
}

async fn waists(user: &User, today: Date) -> Value {
    let path = format!("/api/waists?from={}&to={today}", today - 365.days());
    user.get(&path).await.ok()
}

#[tokio::test]
async fn a_waist_is_kept_like_a_weight() {
    let (world, admin) = World::new().await;
    let today = today(&admin).await;
    let path = format!("/api/waists/{today}");
    let put = async |body: Value| admin.put(&path, body).await;
    assert_eq!(
        waists(&admin, today).await,
        json!({ "points": [], "ratio": null })
    );
    for cm in [39.9, 250.1, 820.0] {
        assert_eq!(put(json!({ "cm": cm })).await.status, 422, "{cm}");
    }
    let stored = async || waists(&admin, today).await["points"][0].clone();
    assert_eq!(put(json!({ "cm": 82.44, "known": null })).await.status, 204);
    let first = json!({ "date": today, "cm": 82.4, "revision": 1 });
    assert_eq!(stored().await, first);
    // The answer was lost and the same request comes again.
    assert_eq!(put(json!({ "cm": 82.44, "known": null })).await.status, 204);
    assert_eq!(stored().await, first);
    // One that another phone did not know about.
    let late = put(json!({ "cm": 90, "known": null })).await;
    assert_eq!(late.status, 409);
    let late: Value = serde_json::from_str(&late.text).expect("JSON");
    assert_eq!(
        late,
        json!({ "message": "Pro ten den je mezitím uložený jiný pas, 82,4 cm.",
                "code": "waist_changed", "stored": 82.4 })
    );
    assert_eq!(put(json!({ "cm": 81.5, "known": 82.4 })).await.status, 204);
    assert_eq!(stored().await["revision"], 2);

    let delete = async |known: Value| {
        let body = json!({ "known": known });
        admin.call("DELETE", &path, body).await.status
    };
    assert_eq!(delete(json!(82.4)).await, 409);
    assert_eq!(delete(json!(81.5)).await, 204);
    assert_eq!(delete(json!(81.5)).await, 204, "repeated");
    let gone = put(json!({ "cm": 80, "known": 81.5 })).await;
    assert!(gone.text.contains("\"stored\":null"), "{}", gone.text);
    // Without a word about what was there the last one holds.
    for cm in [80, 79] {
        assert_eq!(put(json!({ "cm": cm })).await.status, 204);
    }
    assert_eq!(stored().await["cm"], 79.0);
    let eva = world.user(&admin, "eva").await;
    assert_eq!(waists(&eva, today).await["points"], json!([]));
}

#[tokio::test]
async fn a_waist_far_from_the_last_one_asks_first() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    let put = async |ago: i32, body: Value| {
        let path = format!("/api/waists/{}", today - ago.days());
        admin.put(&path, body).await
    };
    // Nobody knows anything about the first one.
    assert_eq!(put(30, json!({ "cm": 98.5 })).await.status, 204);
    // A slip while it is corrected.
    assert_eq!(put(30, json!({ "cm": 189 })).await.status, 409);
    let odd = put(0, json!({ "cm": 189, "known": null })).await;
    assert_eq!(odd.status, 409);
    let odd: Value = serde_json::from_str(&odd.text).expect("JSON");
    assert_eq!(
        odd,
        json!({ "message": "189 cm je o 90,5 cm víc než naposledy. Je to správně?", "code": "unusual_waist" })
    );
    let points = async || waists(&admin, today).await["points"].clone();
    assert_eq!(points().await.as_array().map(Vec::len), Some(1));
    assert_eq!(put(0, json!({ "cm": 88.5 })).await.status, 204);
    assert_eq!(put(0, json!({ "cm": 88.4 })).await.status, 409);
    let sure = json!({ "cm": 88.4, "sure": true });
    assert_eq!(put(0, sure).await.status, 204);
    // One from the past is next to the one before it, or else the one after it.
    assert_eq!(put(10, json!({ "cm": 109 })).await.status, 409);
    assert_eq!(put(40, json!({ "cm": 85 })).await.status, 409);
    assert_eq!(put(40, json!({ "cm": 100 })).await.status, 204);
}

#[tokio::test]
async fn a_waist_is_compared_with_the_height_only_where_it_tells_something() {
    let (_world, admin) = World::new().await;
    let today = today(&admin).await;
    admin
        .put(&format!("/api/waists/{today}"), json!({ "cm": 81.6 }))
        .await;
    let ratio = async || waists(&admin, today).await["ratio"].clone();
    let tells = json!({ "share": 0.48, "half": 85.0 });
    assert_eq!(ratio().await, NOTHING, "nothing is known");
    change_profile(&admin, json!({ "height_cm": 170 }))
        .await
        .ok();
    assert_eq!(ratio().await, NOTHING, "neither the age nor the weight");
    change_profile(&admin, json!({ "birth_year": 1990 }))
        .await
        .ok();
    assert_eq!(ratio().await, NOTHING, "not the weight");
    // BMI 18.5 is 53.47 kg, BMI 35 is 101.15 kg.
    for (kg, expected) in [
        (53.4, &NOTHING),
        (53.5, &tells),
        (101.1, &tells),
        (101.2, &NOTHING),
    ] {
        weigh(&admin, today, kg).await;
        assert_eq!(&ratio().await, expected, "{kg}");
    }
    weigh(&admin, today, 65.0).await;
    // The year of the 18th birthday counts as before it.
    for (age, expected) in [(18, &NOTHING), (19, &tells)] {
        change_profile(&admin, json!({ "birth_year": today.year() - age }))
            .await
            .ok();
        assert_eq!(&ratio().await, expected, "{age}");
    }
    change_profile(
        &admin,
        json!({ "height_cm": null, "target_weight_kg": null }),
    )
    .await
    .ok();
    assert_eq!(ratio().await, NOTHING);
}

#[tokio::test]
async fn the_waist_is_in_the_exports_and_in_the_report() {
    let (_world, admin) = World::new().await;
    let report = async || admin.get("/api/report?from=2026-03-01&to=2026-03-31").await;
    assert_eq!(report().await.ok()["waist"], json!([]));
    for (day, cm) in [
        ("2026-02-28", 84.0),
        ("2026-03-01", 83.0),
        ("2026-03-29", 82.5),
    ] {
        let path = format!("/api/waists/{day}");
        admin.put(&path, json!({ "cm": cm })).await;
    }
    let period = "from=2026-03-01&to=2026-03-31";
    let json = admin.get(&format!("/api/export/json?{period}")).await.ok();
    assert_eq!(
        json["waists"],
        json!([{ "date": "2026-03-01", "cm": 83.0 }, { "date": "2026-03-29", "cm": 82.5 }])
    );
    let csv = admin.get(&format!("/api/export/csv?{period}")).await.text;
    let lines: Vec<_> = csv.lines().collect();
    assert!(
        lines[0].ends_with(";Čárový kód;Pas (cm);Nasycené tuky (g);Cukry (g);Sůl (g)"),
        "{}",
        lines[0]
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[2], "2026-03-29;;;;;;;;;;;;;;;;;;;82,5;;;");
    let cells = |line: &str| line.matches(';').count();
    assert_eq!(cells(lines[0]), cells(lines[2]));
    let waist = report().await.ok()["waist"].clone();
    assert_eq!(waist.as_array().map(Vec::len), Some(2));
    assert_eq!(
        (&waist[1]["date"], &waist[1]["cm"]),
        (&json!("2026-03-29"), &json!(82.5))
    );
}
