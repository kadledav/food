//! Recipes: cooked once, eaten several times.

use jiff::ToSpan;
use jiff::civil::Date;
use serde_json::{Value, json};

use crate::products::{YOGURT, yogurt};
use crate::world::{Reply, User, World, item, jpeg};

const NOON: &str = "date=2026-03-02&time=12:00";

/// With as many carbohydrates as its energy needs.
fn part(name: &str, grams: f64, kcal: f64, fat: f64, fat_high: f64) -> Value {
    let carbs = ((kcal - 9.0 * fat) / 4.0).max(0.0);
    json!({ "name": name, "grams": grams, "kcal": kcal, "protein": 0, "carbs": carbs, "fat": fat,
            "fat_high": fat_high, "fiber": 0 })
}

/// A pot with 31 g of fat at most.
fn pot() -> Value {
    json!([
        part("kuřecí prsa", 300.0, 330.0, 6.0, 8.0),
        part("olej", 20.0, 180.0, 20.0, 21.0),
        part("rýže", 200.0, 700.0, 1.0, 2.0),
    ])
}

/// How the model reads a recipe for that pot.
fn reading(unknown: Value, portions: Value) -> Value {
    json!({ "title": "Kuřecí rizoto", "items": pot(), "flags": [], "unknown": unknown,
            "portions": portions, "cooked_grams": null, "confidence": "medium" })
}

fn risotto(key: &str, cooked_grams: Value) -> Value {
    json!({ "key": key, "title": "Rizoto", "flags": [], "items": pot(), "portions": 4,
            "cooked_grams": cooked_grams })
}

fn with(mut body: Value, more: Value) -> Value {
    let more = more.as_object().expect("an object").clone();
    body.as_object_mut().expect("an object").extend(more);
    body
}

/// The body to change a meal by, as a page has it from an answer.
fn change_of(meal: &Value, more: Value) -> Value {
    let kept = ["revision", "title", "flags", "items"];
    let kept = kept.map(|name| (name.to_owned(), meal[name].clone()));
    with(Value::Object(kept.into_iter().collect()), more)
}

async fn read(user: &User, key: &str, text: &str) -> Value {
    let meta = json!({ "key": key, "note": text });
    let draft = user.upload("/api/drafts", &meta, None).await.ok();
    user.finished("drafts", &draft["id"]).await
}

#[tokio::test]
async fn a_pot_is_eaten_by_portions_and_by_grams() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let meal = admin.post("/api/meals", risotto("risotto-01", json!(1000)));
    let meal = meal.await.ok();
    assert_eq!(meal["totals"]["kcal"], 1210.0);
    assert_eq!(
        (&meal["portions"], &meal["cooked_grams"]),
        (&json!(4), &json!(1000.0))
    );
    let values = |of: &str| {
        (
            meal[of]["kcal"].clone(),
            meal[of]["fat"].clone(),
            meal[of]["fat_high"].clone(),
        )
    };
    assert_eq!(
        values("per_portion"),
        (json!(303.0), json!(6.8), json!(7.8))
    );
    assert_eq!(values("per_100"), (json!(121.0), json!(2.7), json!(3.1)));
    let repeated = admin.post("/api/meals", risotto("risotto-01", json!(1000)));
    assert_eq!(repeated.await.ok(), meal);

    let path = format!("/api/meals/{}", meal["id"]);
    let eat = format!("{path}/eat");
    let when = json!({ "date": "2026-03-02", "time": "12:00" });
    let ways = [
        ("eaten-0001", "", json!({}), 1.0),
        ("eaten-0002", "&portion=1.5", json!({ "portion": 1.5 }), 1.5),
        ("eaten-0003", "&grams=100", json!({ "grams": 100 }), 0.4),
        ("eaten-0004", "&grams=333", json!({ "grams": 333 }), 1.332),
        ("eaten-0005", "&portion=4", json!({ "portion": 4 }), 4.0),
    ];
    for (key, asked, body, portion) in ways {
        // What the page shows before is what is written, also with what else
        // was eaten by then.
        let shown = admin.get(&format!("{path}?{NOON}{asked}")).await.ok();
        assert_eq!(shown["amount"]["portion"], portion, "{key}");
        assert_eq!(shown["amount"]["grams"], portion * 250.0, "{key}");
        let body = with(
            with(when.clone(), body),
            json!({ "key": key, "revision": 1 }),
        );
        let eaten = admin.post(&eat, body.clone()).await.ok();
        for same in ["items", "totals", "verdict", "after"] {
            assert_eq!(eaten[same], shown[same], "{same} of {key}");
        }
        assert_eq!(
            (&eaten["portion"], &eaten["title"]),
            (&json!(portion), &json!("Rizoto"))
        );
        assert_eq!(admin.post(&eat, body).await.ok()["id"], eaten["id"], "once");
    }
    let day = admin.get("/api/days/2026-03-02").await.ok();
    let whole = &day["entries"][4];
    assert_eq!(
        (&whole["items"], &whole["totals"]),
        (&meal["items"], &meal["totals"])
    );
    assert_eq!(day["missing"], 0);

    // The recipe changes, and what was eaten does not, not even by a request
    // that comes once more.
    let leaner = json!([part("rýže", 200.0, 700.0, 1.0, 2.0)]);
    let changed = change_of(&meal, json!({ "items": leaner, "portions": 2 }));
    let changed = admin.put(&path, changed).await.ok();
    assert_eq!(
        (&changed["portions"], &changed["per_portion"]["kcal"]),
        (&json!(2), &json!(350.0))
    );
    let again = with(when.clone(), json!({ "key": "eaten-0001", "revision": 1 }));
    let again = admin.post(&eat, again).await.ok();
    assert_eq!(again["totals"], day["entries"][0]["totals"]);
    let late = with(when, json!({ "key": "eaten-0006", "revision": 1 }));
    assert_eq!(admin.post(&eat, late).await.status, 409);
    assert_eq!(admin.get("/api/days/2026-03-02").await.ok(), day);

    // Each of them can be taken back, and the recipe can go.
    admin.delete("/api/keys/eaten-0005").await;
    admin.delete("/api/keys/risotto-01").await;
    let day = admin.get("/api/days/2026-03-02").await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(4));
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));
}

#[tokio::test]
async fn nobody_guesses_what_a_pot_weighs() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let meal = admin
        .post("/api/meals", risotto("risotto-01", Value::Null))
        .await
        .ok();
    assert_eq!(
        (&meal["cooked_grams"], &meal["per_100"]),
        (&Value::Null, &Value::Null)
    );
    let path = format!("/api/meals/{}", meal["id"]);
    let shown = admin.get(&path).await.ok();
    assert_eq!(
        (&shown["amount"]["grams"], &shown["most"]),
        (&Value::Null, &Value::Null)
    );
    let refused = admin.get(&format!("{path}?grams=100")).await;
    assert_eq!(refused.status, 422);
    assert!(refused.message().contains("zvážené"), "{}", refused.text);
    let eat = json!({ "key": "eaten-0001", "grams": 100 });
    assert_eq!(admin.post(&format!("{path}/eat"), eat).await.status, 422);

    // Weighed later. Water changes what 100 g have, not the portions.
    let weigh = |meal: &Value, more: Value| {
        let (admin, path, change) = (admin.clone(), path.clone(), change_of(meal, more));
        async move { admin.put(&path, change).await }
    };
    let thick = weigh(&meal, json!({ "cooked_grams": 800 })).await.ok();
    let thin = weigh(&thick, json!({ "cooked_grams": 1600 })).await.ok();
    for one in [&thick, &thin] {
        assert_eq!(
            (&one["totals"], &one["per_portion"]),
            (&meal["totals"], &meal["per_portion"])
        );
    }
    assert_eq!(
        (&thick["per_100"]["fat_high"], &thin["per_100"]["fat_high"]),
        (&json!(3.9), &json!(1.9))
    );
    // A page that does not know the weight keeps it, unless the food is
    // another one.
    let renamed = weigh(&thin, json!({ "title": "Rizoto s rýží" })).await.ok();
    assert_eq!(
        (&renamed["cooked_grams"], &renamed["portions"]),
        (&json!(1600.0), &json!(4))
    );
    let other = weigh(
        &renamed,
        json!({ "items": [part("rýže", 200.0, 700.0, 1.0, 2.0)] }),
    );
    let other = other.await.ok();
    assert_eq!(
        (&other["cooked_grams"], &other["portions"]),
        (&Value::Null, &json!(4))
    );
    let known = weigh(&other, json!({ "cooked_grams": 500 })).await.ok();
    let forgotten = weigh(&known, json!({ "cooked_grams": null })).await.ok();
    assert_eq!(forgotten["cooked_grams"], Value::Null);
}

#[tokio::test]
async fn the_verdict_counts_what_was_eaten_and_the_most_is_the_last_that_fits() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let meal = admin
        .post("/api/meals", risotto("risotto-01", json!(1000)))
        .await
        .ok();
    let path = format!("/api/meals/{}", meal["id"]);
    let first = admin.get(&format!("{path}?{NOON}")).await.ok();
    assert_eq!(first["verdict"]["level"], "ok");
    let fits = |shown: &Value| shown["verdict"]["portion"].is_null();
    for eaten in [0.0, 9.0] {
        if eaten > 0.0 {
            let soup = json!({ "key": "soup-0001", "date": "2026-03-02", "time": "11:50", "flags": [],
                               "meal": "lunch", "items": [item("polévka", 300.0, 200.0, eaten)] });
            admin.post("/api/entries", soup).await.ok();
        }
        let shown = admin.get(&format!("{path}?{NOON}&meal=lunch")).await.ok();
        assert_eq!(shown["diet"]["meal_so_far"]["fat"], eaten);
        let most = shown["most"].as_f64().expect("an amount");
        let of = |grams: f64| format!("{path}?{NOON}&meal=lunch&grams={grams}");
        assert!(fits(&admin.get(&of(most)).await.ok()), "{most} g");
        assert!(
            !fits(&admin.get(&of(most + 1.0)).await.ok()),
            "{most} g and one more"
        );
    }
    let shown = admin.get(&format!("{path}?{NOON}&meal=lunch")).await.ok();
    assert_eq!(shown["verdict"]["causes"], json!(["meal_so_far"]));

    // A quarter of 21 g of fat in the oil.
    let lighter = &shown["lighter"];
    assert_eq!(
        (&lighter["name"], &lighter["positions"]),
        (&json!("olej"), &json!([1]))
    );
    assert_eq!(
        (&lighter["fat"], &lighter["fat_high"]),
        (&json!(5.0), &json!(5.3))
    );
    assert_eq!(lighter["incomplete"], false);
    assert_eq!(lighter["half"]["totals"]["fat_high"], 5.1);
    assert_eq!(lighter["without"]["totals"]["fat_high"], 2.5);
    assert_eq!(
        (&shown["verdict"]["portion"], &lighter["without"]["portion"]),
        (&json!(0.75), &Value::Null)
    );
    // Nothing was written.
    let day = admin.get("/api/days/2026-03-02").await.ok();
    assert_eq!(day["entries"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn a_text_becomes_a_recipe_when_it_is_confirmed() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.fake.set(Reply::Json(reading(json!([]), json!(4))));
    let text = "300 g kuřecích prsou\r\n\n  2 lžíce   oleje\n200 g rýže, pro 4";
    let draft = read(&admin, "draft-0001", text).await;
    let note = "300 g kuřecích prsou\n2 lžíce oleje\n200 g rýže, pro 4";
    assert_eq!(draft["analysis"]["note"], note);
    let (_, sent) = &world.fake.requests()[0];
    let sent = sent["messages"][0]["content"][0]["text"]
        .as_str()
        .expect("data");
    let sent: Value = serde_json::from_str(sent).expect("JSON");
    assert_eq!(sent, json!({ "note": note }));
    assert_eq!(
        (&draft["title"], &draft["portions"]),
        (&json!("Kuřecí rizoto"), &json!(4))
    );
    assert_eq!(draft["per_portion"]["kcal"], 303.0);
    assert_eq!(
        (&draft["per_100"], &draft["meal_id"]),
        (&Value::Null, &Value::Null)
    );
    // Sent again, it is the same one; and it is no recipe yet.
    let meta = json!({ "key": "draft-0001", "note": "něco jiného" });
    assert_eq!(
        admin.upload("/api/drafts", &meta, None).await.ok()["id"],
        draft["id"]
    );
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));
    assert_eq!(admin.get("/api/drafts").await.ok(), json!([draft]));

    // Confirmed with what the user corrected, and only by its owner.
    let save = |key: &str| {
        with(
            risotto(key, json!(900)),
            json!({ "draft_id": draft["id"], "unknown": [] }),
        )
    };
    let eva = world.user(&admin, "eva").await;
    let path = format!("/api/drafts/{}", draft["id"]);
    assert_eq!(eva.post("/api/meals", save("stolen-001")).await.status, 404);
    assert_eq!(eva.get(&path).await.status, 404);
    assert_eq!(eva.delete(&path).await.status, 404);
    let mut unsaid = save("saved-0000");
    unsaid.as_object_mut().expect("a body").remove("portions");
    let refused = admin.post("/api/meals", unsaid).await;
    assert_eq!(
        (refused.status, refused.message().contains("porcí")),
        (422, true)
    );
    let meal = admin.post("/api/meals", save("saved-0001")).await.ok();
    assert_eq!(
        (&meal["title"], &meal["cooked_grams"]),
        (&json!("Rizoto"), &json!(900.0))
    );
    assert_eq!(
        admin.post("/api/meals", save("saved-0001")).await.ok(),
        meal
    );
    let other_phone = with(save("saved-0002"), json!({ "title": "Jiné rizoto" }));
    assert_eq!(admin.post("/api/meals", other_phone).await.status, 409);
    assert_eq!(admin.get("/api/drafts").await.ok(), json!([]));
    let saved = admin.get(&path).await.ok();
    assert_eq!(saved["meal_id"], meal["id"]);
    let again = json!({ "revision": saved["revision"] });
    assert_eq!(
        admin.post(&format!("{path}/analyse"), again).await.status,
        422
    );

    // Taken back, it can be saved again. Without the draft the recipe stays.
    admin.delete("/api/keys/saved-0001").await;
    assert_eq!(admin.get(&path).await.ok()["meal_id"], Value::Null);
    admin.post("/api/meals", save("saved-0003")).await.ok();
    assert_eq!(admin.delete(&path).await.status, 204);
    assert_eq!(admin.get(&path).await.status, 404);
    let meals = admin.get("/api/meals").await.ok();
    assert_eq!(meals.as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn a_draft_fails_and_is_read_again_like_a_meal() {
    let (world, admin) = World::with(|config| config.daily_analyses = 3).await;
    world.fake.set(Reply::Status(529));
    let photo = jpeg("", 100);
    let meta = json!({ "key": "draft-0001" });
    let draft = admin
        .upload("/api/drafts", &meta, Some((&photo, &photo)))
        .await
        .ok();
    let failed = admin.finished("drafts", &draft["id"]).await;
    assert_eq!(failed["analysis"]["failure"]["code"], "busy");
    assert_eq!(
        (&failed["items"], &failed["totals"]),
        (&json!([]), &Value::Null)
    );
    let shown = &failed["analysis"]["photo"];
    let shown = format!("/api/photos/{}/large/{}", shown["id"], shown["version"]);
    assert_eq!(admin.get(&shown.replace('"', "")).await.status, 200);

    // With nothing said about the portions they are not made up.
    world.fake.set(Reply::Json(reading(json!([]), Value::Null)));
    let path = format!("/api/drafts/{}/analyse", draft["id"]);
    let again = |draft: &Value, more: Value| with(json!({ "revision": draft["revision"] }), more);
    let refused = again(&failed, json!({ "correction": "bez oleje" }));
    assert_eq!(admin.post(&path, refused).await.status, 422);
    let text = "rýže\nolej";
    admin
        .post(&path, again(&failed, json!({ "note": text })))
        .await
        .ok();
    assert_eq!(
        admin.post(&path, again(&failed, json!({}))).await.status,
        409,
        "stale"
    );
    let done = admin.finished("drafts", &draft["id"]).await;
    assert_eq!(done["analysis"]["note"], text);
    assert_eq!(
        (&done["portions"], &done["per_portion"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(done["totals"]["kcal"], 1210.0);

    // A failure later loses nothing.
    world.fake.set(Reply::Json(
        json!({ "title": "", "items": [], "unknown": [] }),
    ));
    admin.post(&path, again(&done, json!({}))).await.ok();
    let failed = admin.finished("drafts", &draft["id"]).await;
    assert_eq!(failed["analysis"]["failure"]["code"], "no_food");
    assert_eq!(failed["items"], done["items"]);
    // The daily limit is the same one. The text is kept for tomorrow.
    let over = read(&admin, "draft-0002", "rýže").await;
    assert_eq!(over["analysis"]["failure"]["code"], "daily_limit");
    assert_eq!(world.fake.requests().len(), 3);
}

#[tokio::test]
async fn what_is_unknown_never_looks_complete() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut answer = reading(json!(["chilli olej"]), json!(4));
    // Impossible values are as good as none.
    answer["items"][0]["kcal"] = json!(99_999);
    world.fake.set(Reply::Json(answer));
    let draft = read(&admin, "draft-0001", "rizoto s chilli olejem").await;
    assert_eq!(draft["unknown"], json!(["chilli olej", "kuřecí prsa"]));
    assert_eq!(draft["confidence"], "low");
    assert_eq!(draft["items"].as_array().map(Vec::len), Some(2));

    // Nothing is guessed about them: not even that they are those of the
    // draft, which may have been read again on another phone.
    let save = with(
        risotto("saved-0001", json!(1000)),
        json!({ "draft_id": draft["id"] }),
    );
    let refused = admin.post("/api/meals", save.clone()).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));
    let save = with(save, json!({ "unknown": ["chilli olej"] }));
    let meal = admin.post("/api/meals", save).await.ok();
    assert_eq!(meal["unknown"], json!(["chilli olej"]));
    let path = format!("/api/meals/{}", meal["id"]);
    let shown = admin.get(&format!("{path}?{NOON}")).await.ok();
    let verdict = &shown["verdict"];
    assert_eq!(
        (&verdict["level"], &verdict["causes"]),
        (&json!("careful"), &json!(["incomplete"]))
    );
    assert_eq!(
        verdict["reason"],
        "Hodnoty nejsou úplné, tuku může být víc."
    );
    assert_eq!(
        (&shown["most"], &shown["lighter"]["incomplete"]),
        (&Value::Null, &json!(true))
    );

    let eat = json!({ "key": "eaten-0001", "date": "2026-03-02", "time": "12:00" });
    let entry = admin.post(&format!("{path}/eat"), eat).await.ok();
    assert_eq!(
        (&entry["unknown"], &entry["verdict"]),
        (&meal["unknown"], verdict)
    );
    let day = admin.get("/api/days/2026-03-02").await.ok();
    assert_eq!(
        (&day["missing"], &day["totals"]["kcal"]),
        (&json!(1), &json!(303.0))
    );
    assert_eq!(
        (&day["diet"]["missing"], &day["meals"][0]["missing"]),
        (&json!(1), &json!(1))
    );
    let judged = &day["meals"][0]["verdict"];
    assert_eq!(
        (&judged["level"], &judged["causes"]),
        (&json!("careful"), &json!(["incomplete"]))
    );
    let period = "from=2026-03-01&to=2026-03-31";
    let sums = admin.get(&format!("/api/statistics?{period}")).await.ok();
    assert_eq!(
        (&sums["missing"], &sums["days"][0]["missing"]),
        (&json!(1), &json!(1))
    );
    // Eaten once more with all of it known, and that has more fat.
    let whole = json!({ "key": "whole-0001", "date": "2026-03-04", "time": "12:00",
        "title": "Rizoto", "flags": [], "items": [part("olej", 20.0, 180.0, 20.0, 21.0)] });
    let whole = admin.post("/api/entries", whole).await.ok();
    let sums = admin.get(&format!("/api/statistics?{period}")).await.ok();
    let source = &sums["fat_sources"][0];
    assert_eq!(
        (&source["count"], &source["incomplete"]),
        (&json!(2), &json!(true))
    );
    assert_eq!(source["entry"]["id"], whole["id"], "the fattest one");
    admin.delete(&format!("/api/entries/{}", whole["id"])).await;
    let report = admin.get(&format!("/api/report?{period}")).await.ok();
    assert_eq!(
        (&report["diary"]["missing"], &report["diary"]["complete"]),
        (&json!(1), &json!(0))
    );
    let recent = admin.get("/api/recent").await.ok();
    assert_eq!(recent["meals"][0]["incomplete"], true);
    let after = format!("{path}?date=2026-03-02&time=12:30&meal=lunch");
    let after = admin.get(&after).await.ok();
    assert_eq!(after["verdict"]["meal_so_far"]["missing"], 1);
    let suggested = admin.get("/api/suggestions?meal=lunch").await.ok();
    assert_eq!(
        (&suggested["suggestions"], &suggested["left_out"]["unknown"]),
        (&json!([]), &json!(1))
    );

    // Copies have it too, and so do both exports.
    let own = format!("/api/entries/{}", entry["id"]);
    let copy = json!({ "key": "copied-001", "date": "2026-03-03", "time": "12:00" });
    let copy = admin.post(&format!("{own}/copy"), copy).await.ok();
    assert_eq!(copy["unknown"], json!(["chilli olej"]));
    let kept = json!({ "key": "kept-00001", "entry_id": copy["id"], "title": "Zbytek" });
    assert_eq!(
        admin.post("/api/meals", kept).await.ok()["unknown"],
        json!(["chilli olej"])
    );
    let export = |format: &str| format!("/api/export/{format}?{period}");
    let json = admin.get(&export("json")).await.ok();
    assert_eq!(json["entries"][0]["unknown"], json!(["chilli olej"]));
    let own_meals = json["own_meals"].as_array().expect("own meals");
    assert_eq!(own_meals.len(), 2);
    assert_eq!(
        (&own_meals[0]["title"], &own_meals[0]["portions"]),
        (&json!("Rizoto"), &json!(4))
    );
    assert_eq!(own_meals[0]["per_100"], meal["per_100"]);
    let csv = admin.get(&export("csv")).await.text;
    let row = csv
        .lines()
        .find(|line| line.contains("chilli olej"))
        .expect("a row");
    assert_eq!(
        row,
        "2026-03-02;12:00;Oběd;\"Rizoto\";\"chilli olej\";;;;;;;;;;;;;;;;;;"
    );
    assert_eq!(
        row.matches(';').count(),
        csv.lines().next().expect("a header").matches(';').count()
    );

    // An older page says nothing about it, so it stays; filled in, it goes.
    let change = |entry: &Value, more: Value| {
        with(
            change_of(
                entry,
                json!({ "date": entry["date"], "time": entry["time"] }),
            ),
            more,
        )
    };
    let renamed = admin
        .put(&own, change(&entry, json!({ "title": "Oběd" })))
        .await
        .ok();
    assert_eq!(renamed["unknown"], json!(["chilli olej"]));
    let mut items = entry["items"].clone();
    let oil = part("Chilli olej", 5.0, 45.0, 5.0, 5.0);
    items.as_array_mut().expect("items").push(oil);
    let filled = admin
        .put(&own, change(&renamed, json!({ "items": items })))
        .await
        .ok();
    assert_eq!(
        (&filled["unknown"], &filled["verdict"]["level"]),
        (&json!([]), &json!("careful"))
    );
    assert_eq!(filled["verdict"]["causes"], json!(["meal"]));
    let own = format!("/api/entries/{}", copy["id"]);
    let cleared = admin
        .put(&own, change(&copy, json!({ "unknown": [] })))
        .await
        .ok();
    assert_eq!(
        (&cleared["unknown"], &cleared["verdict"]["level"]),
        (&json!([]), &json!("ok"))
    );
}

#[tokio::test]
async fn the_hand_is_not_sent_with_a_recipe() {
    let (world, admin) = World::new().await;
    let profile = json!({ "revision": 0, "profile": { "hand_cm": 18.5 } });
    admin.put("/api/profile", profile).await.ok();
    admin.eat("a-meal-001", "polévka").await;
    admin.finished("entries", &json!(1)).await;
    world.fake.set(Reply::Json(reading(json!([]), json!(4))));
    read(&admin, "draft-0001", "rizoto").await;
    let requests = world.fake.requests();
    let has_hand = |(_, request): &(_, Value)| request["messages"].to_string().contains("18.5");
    let sent: Vec<_> = requests.iter().map(has_hand).collect();
    assert_eq!(sent, [true, false], "only a photo of a meal is measured");
}

/// One item of the name could be read, the other one could not.
#[tokio::test]
async fn an_item_of_the_same_name_makes_nothing_known() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world
        .fake
        .set(Reply::Json(reading(json!(["Olej"]), json!(4))));
    let draft = read(&admin, "draft-0001", "rizoto, olej a olej").await;
    assert_eq!(draft["unknown"], json!(["Olej"]));
    let save = with(
        risotto("saved-0001", json!(1000)),
        json!({ "draft_id": draft["id"], "unknown": draft["unknown"] }),
    );
    let meal = admin.post("/api/meals", save).await.ok();
    assert_eq!(meal["unknown"], json!(["Olej"]));
    let path = format!("/api/meals/{}?{NOON}", meal["id"]);
    let verdict = &admin.get(&path).await.ok()["verdict"];
    assert_eq!(verdict["causes"], json!(["incomplete"]));
}

#[tokio::test]
async fn a_correction_by_a_sentence_keeps_what_is_unknown() {
    let (world, admin) = World::new().await;
    let entry = json!({ "key": "entry-0001", "items": [part("rýže", 200.0, 260.0, 1.0, 2.0)],
                        "unknown": ["chilli olej", "pasta"] });
    let entry = admin.post("/api/entries", entry).await.ok();
    let corrected = json!({
        "title": "Rýže", "confidence": "medium", "flags": [],
        "items": [part("rýže", 200.0, 260.0, 1.0, 2.0), part("chilli olej", 5.0, 45.0, 5.0, 5.0)],
    });
    world.fake.set(Reply::Json(corrected));
    let path = format!("/api/entries/{}", entry["id"]);
    let sentence =
        json!({ "revision": entry["revision"], "correction": "bylo tam 5 g chilli oleje" });
    admin.post(&format!("{path}/analyse"), sentence).await.ok();
    let after = admin.finished("entries", &entry["id"]).await;
    assert_eq!(after["unknown"], json!(["pasta"]));
    let undo = json!({ "revision": after["revision"] });
    let before = admin
        .post(&format!("{path}/undo-correction"), undo)
        .await
        .ok();
    assert_eq!(before["unknown"], json!(["chilli olej", "pasta"]));
}

#[tokio::test]
async fn an_entry_becomes_a_recipe() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    admin.get(&format!("/api/barcodes/{YOGURT}")).await.ok();
    let food = json!({ "name": "Mouka", "flags": [],
                       "per_100": { "kcal": 350, "protein": 10, "carbs": 70, "fat": 1, "fiber": 3 } });
    let food = admin.post("/api/foods", food).await.ok();
    let entry = json!({ "key": "entry-0001", "title": "Bábovka", "flags": [], "items": [
        { "food_id": food["id"], "grams": 300 }, { "code": YOGURT, "grams": 150 },
        item("olej", 100.0, 900.0, 100.0) ] });
    let entry = admin.post("/api/entries", entry).await.ok();
    let save = |key: &str, more: Value| with(json!({ "key": key, "entry_id": entry["id"] }), more);
    let plate = admin
        .post("/api/meals", save("saved-0001", json!({ "title": "Kus" })))
        .await
        .ok();
    assert_eq!(
        (&plate["portions"], &plate["per_portion"]),
        (&json!(1), &entry["totals"])
    );
    let whole = save("saved-0002", json!({ "portions": 12, "cooked_grams": 620 }));
    let cake = admin.post("/api/meals", whole).await.ok();
    assert_eq!(
        (&cake["title"], &cake["items"]),
        (&entry["title"], &entry["items"])
    );
    // Where the values come from goes along.
    let eat = json!({ "key": "eaten-0001", "grams": 50 });
    let piece = admin
        .post(&format!("/api/meals/{}/eat", cake["id"]), eat)
        .await
        .ok();
    assert_eq!(piece["portion"], 0.9677);
    let sources: Vec<_> = (0..3)
        .map(|n| piece["items"][n]["source"].clone())
        .collect();
    assert_eq!(
        sources,
        [json!("own_food"), json!("open_food_facts"), Value::Null]
    );
    assert_eq!(piece["items"][1]["code"], YOGURT);
    // The list and the suggestions are about a portion.
    let suggested = admin.get("/api/suggestions?meal=lunch").await.ok();
    assert!(suggested["left_out"].is_object());
    let listed = admin.get("/api/meals").await.ok();
    assert_eq!(listed[0]["per_portion"], cake["per_portion"]);
}

#[tokio::test]
async fn a_portion_is_suggested_and_not_the_whole_pot() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let meal = admin
        .post("/api/meals", risotto("risotto-01", Value::Null))
        .await
        .ok();
    let suggested = admin.get("/api/suggestions?meal=lunch").await.ok();
    let first = &suggested["suggestions"][0];
    assert_eq!(
        (&first["meal_id"], &first["totals"]),
        (&meal["id"], &meal["per_portion"])
    );
    assert_eq!(
        first["verdict"]["portion"],
        Value::Null,
        "31 g would not fit"
    );
}

#[tokio::test]
async fn what_a_recipe_may_have_is_limited() {
    let (_world, admin) = World::new().await;
    let refused = |more: Value| with(risotto("refused-01", Value::Null), more);
    let many = |count: usize| -> Vec<Value> {
        let one = |n| part(&format!("surovina {n}"), 10.0, 10.0, 0.0, 0.0);
        (0..count).map(one).collect()
    };
    let names = |count: usize| {
        (0..count)
            .map(|n| format!("pasta číslo {n}"))
            .collect::<Vec<_>>()
    };
    for (what, body) in [
        ("no items", refused(json!({ "items": [] }))),
        ("items", refused(json!({ "items": many(31) }))),
        ("names", refused(json!({ "unknown": names(31) }))),
        ("an empty name", refused(json!({ "unknown": [" "] }))),
        (
            "a long name",
            refused(json!({ "unknown": ["a".repeat(101)] })),
        ),
        ("a long title", refused(json!({ "title": "a".repeat(101) }))),
        ("no portions", refused(json!({ "portions": 0 }))),
        ("a part of one", refused(json!({ "portions": 2.5 }))),
        ("many portions", refused(json!({ "portions": 101 }))),
        ("no weight", refused(json!({ "cooked_grams": 0 }))),
        ("less than its fat", refused(json!({ "cooked_grams": 20 }))),
        ("too heavy", refused(json!({ "cooked_grams": 20_001 }))),
        (
            "a heavy ingredient",
            refused(json!({ "items": [part("voda", 5001.0, 0.0, 0.0, 0.0)] })),
        ),
        ("two sources", refused(json!({ "entry_id": 1 }))),
        ("no source", json!({ "key": "refused-01", "title": "Nic" })),
        (
            "a draft and an entry",
            json!({ "key": "refused-01", "entry_id": 1, "draft_id": 1 }),
        ),
    ] {
        let answer = admin.post("/api/meals", body).await;
        assert_eq!(answer.status, 422, "{what}: {}", answer.text);
        assert!(!answer.message().is_empty(), "{what}");
    }
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));

    let most = json!({ "items": many(30), "unknown": names(30), "portions": 100,
                       "cooked_grams": 20_000 });
    let meal = admin.post("/api/meals", refused(most)).await.ok();
    let path = format!("/api/meals/{}", meal["id"]);
    let eat = format!("{path}/eat");
    for (asked, status) in [
        ("portion=0.0001", 200),
        ("portion=20", 200),
        ("grams=1", 200),
        ("grams=4000", 200),
        ("portion=0", 422),
        ("portion=20.1", 422),
        ("portion=-1", 422),
        ("grams=0", 422),
        ("grams=4100", 422),
        ("portion=1&grams=100", 422),
        ("portion=NaN", 422),
    ] {
        assert_eq!(
            admin.get(&format!("{path}?{asked}")).await.status,
            status,
            "{asked}"
        );
        let (name, value) = asked.split_once('=').expect("a pair");
        let Ok(value) = value.parse::<f64>() else {
            continue;
        };
        let body = json!({ "key": format!("eat-{}", asked.replace(['=', '.'], "-")), name: value });
        if value.is_finite() {
            assert_eq!(admin.post(&eat, body).await.status, status, "{asked}");
        }
    }

    // Lines of a recipe are longer than a note about a meal.
    let long = |chars: usize, key: &str| json!({ "key": key, "note": "ž".repeat(chars) });
    let send = |path: &'static str, meta: Value| {
        let admin = admin.clone();
        async move { admin.upload(path, &meta, None).await.status }
    };
    assert_eq!(send("/api/drafts", long(3000, "draft-0001")).await, 200);
    assert_eq!(send("/api/drafts", long(3001, "draft-0002")).await, 422);
    assert_eq!(send("/api/drafts", long(0, "draft-0003")).await, 422);
    assert_eq!(
        send("/api/entries/analyse", long(501, "entry-0001")).await,
        422
    );
    assert_eq!(send("/api/drafts", long(20_000, "draft-0004")).await, 422);
}

#[tokio::test]
async fn two_phones_do_not_make_two_of_it() {
    let (world, admin) = World::new().await;
    world.fake.set(Reply::Json(reading(json!([]), json!(4))));
    let draft = read(&admin, "draft-0001", "rizoto").await;
    let id = &draft["id"];
    let save = |key: &str, title: &str| {
        with(
            risotto(key, json!(1000)),
            json!({ "draft_id": id, "unknown": [], "title": title }),
        )
    };
    let (one, other) = tokio::join!(
        admin.post("/api/meals", save("saved-0001", "Rizoto")),
        admin.post("/api/meals", save("saved-0002", "Kuřecí rizoto")),
    );
    let mut states = [one.status, other.status];
    states.sort_unstable();
    assert_eq!(states, [200, 409]);
    let meals = admin.get("/api/meals").await.ok();
    assert_eq!(meals.as_array().map(Vec::len), Some(1));

    // The same tap twice, while the recipe is changed on another phone.
    let path = format!("/api/meals/{}", meals[0]["id"]);
    let eat = format!("{path}/eat");
    let tap = json!({ "key": "eaten-0001", "revision": 1, "portion": 2, "date": "2026-03-02" });
    let change = change_of(&meals[0], json!({ "portions": 2 }));
    let (first, changed, second) = tokio::join!(
        admin.post(&eat, tap.clone()),
        admin.put(&path, change),
        admin.post(&eat, tap.clone()),
    );
    assert_eq!(changed.status, 200);
    let day = admin.get("/api/days/2026-03-02").await.ok();
    let entries = day["entries"].as_array().expect("entries");
    match first.status {
        200 => {
            assert_eq!(second.ok()["id"], first.json()["id"]);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0]["totals"], first.json()["totals"]);
        }
        _ => assert_eq!((first.status, entries.len()), (409, 0)),
    }

    // Nothing is saved from under an analysis, and a draft that was deleted
    // meanwhile stays deleted.
    let draft = read(&admin, "draft-0002", "guláš").await;
    let path = format!("/api/drafts/{}", draft["id"]);
    world.fake.close();
    let again = json!({ "revision": draft["revision"] });
    admin
        .post(&format!("{path}/analyse"), again.clone())
        .await
        .ok();
    world.fake.received(3).await;
    let early = with(
        risotto("saved-0003", Value::Null),
        json!({ "draft_id": draft["id"], "unknown": [], "title": "Guláš" }),
    );
    assert_eq!(admin.post("/api/meals", early.clone()).await.status, 409);
    let running = admin.get(&path).await.ok();
    let twice = json!({ "revision": running["revision"] });
    assert_eq!(
        admin.post(&format!("{path}/analyse"), twice).await.status,
        409
    );
    admin.delete("/api/keys/draft-0002").await;
    world.fake.open();
    assert_eq!(admin.get(&path).await.status, 404);
    assert_eq!(admin.post("/api/meals", early).await.status, 404);
    let meta = json!({ "key": "draft-0002", "note": "guláš" });
    assert_eq!(admin.upload("/api/drafts", &meta, None).await.status, 409);
}

#[tokio::test]
async fn a_recipe_a_label_and_dishes_do_not_mix() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let photo = jpeg("", 1000);
    let photo = Some((&photo[..], &photo[..]));
    let table = json!({ "label": { "name": "Rýže", "amount": 100, "unit": "g", "prepared": false,
        "kj": 1460, "kcal": 349, "fat": 1, "saturated_fat": null, "carbs": 77, "sugars": 0,
        "fiber": null, "protein": 7, "salt": 0 } });
    let dish = json!({ "dishes": [{ "title": "Rizoto", "items": [part("rizoto", 300.0, 400.0, 6.0, 9.0)],
        "flags": [], "tip": null, "typical": false }] });
    world.fake.set(Reply::Json(reading(json!([]), json!(4))));
    let draft = read(&admin, "mixed-recipe", "300 g rýže\n2 lžíce oleje").await;
    let asked = async |key: &str, reads: &str, answer: &Value| {
        world.fake.set(Reply::Json(answer.clone()));
        let meta = json!({ "key": key, "reads": reads });
        let query = admin.upload("/api/queries", &meta, photo).await.ok();
        admin.finished("queries", &query["id"]).await
    };
    let label = asked("mixed-label", "label", &table).await;
    let dishes = asked("mixed-dishes", "dishes", &dish).await;
    assert_eq!(draft["items"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        (&label["label"]["name"], &label["dishes"]),
        (&json!("Rýže"), &json!([]))
    );
    assert_eq!(
        (&dishes["label"], &dishes["dishes"][0]["title"]),
        (&Value::Null, &json!("Rizoto"))
    );

    // Each is asked for in its own way, also the second time.
    let again = async |kind: &str, thing: &Value, answer: Value| {
        world.fake.set(Reply::Json(answer));
        let path = format!("/api/{kind}/{}/analyse", thing["id"]);
        let change = json!({ "revision": thing["revision"], "precise": true });
        admin.post(&path, change).await.ok();
        admin.finished(kind, &thing["id"]).await
    };
    let label = again("queries", &label, table).await;
    let dishes = again("queries", &dishes, dish).await;
    let draft = again("drafts", &draft, reading(json!(["pasta"]), json!(4))).await;
    for thing in [&label, &dishes, &draft] {
        assert_eq!(thing["analysis"]["state"], "done", "{thing}");
    }
    let requests = world.fake.requests();
    let wanted: Vec<_> = requests
        .iter()
        .map(|(_, request)| {
            let schema = &request["output_config"]["format"]["schema"]["properties"];
            ["portions", "label", "dishes"].map(|name| schema[name].is_object())
        })
        .collect();
    let (recipe, label, menu) = (
        [true, false, false],
        [false, true, false],
        [false, false, true],
    );
    assert_eq!(wanted, [recipe, label, menu, label, menu, recipe]);

    // The label is in no list, the recipe is not eaten before it is saved.
    let queries = admin.get("/api/queries").await.ok();
    assert_eq!(queries.as_array().map(Vec::len), Some(1));
    assert_eq!(queries[0]["id"], dishes["id"]);
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["analyses"]["spent"], 6);
    assert_eq!(admin.get("/api/meals").await.ok(), json!([]));
}

#[tokio::test]
async fn a_begun_pot_says_how_much_is_left() {
    let (_world, admin) = World::new().await;
    let today: Date = admin.get("/api/session").await.ok()["today"]
        .as_str()
        .expect("a date")
        .parse()
        .expect("a date");
    let meal = admin
        .post("/api/meals", risotto("pot-left-1", json!(1200)))
        .await;
    let id = meal.ok()["id"].clone();
    let left = async || admin.get("/api/meals").await.ok()[0]["pot_left"].clone();
    let eat = async |ago: i32, portion: f64| {
        let date = today.saturating_sub(ago.days());
        let key = format!("pot-eaten-{ago}-{}", portion * 10.0);
        let eaten = json!({ "key": key, "date": date, "time": "12:00", "portion": portion });
        admin
            .post(&format!("/api/meals/{id}/eat"), eaten)
            .await
            .ok()
    };
    assert_eq!(left().await, Value::Null, "nobody has begun it");
    eat(9, 1.0).await;
    assert_eq!(left().await, Value::Null, "that was another pot");
    eat(1, 1.0).await;
    assert_eq!(left().await, 3.0);
    eat(0, 1.5).await;
    assert_eq!(left().await, 1.5);
    let more = eat(0, 2.5).await;
    assert_eq!(left().await, Value::Null, "it must have been cooked again");
    let path = format!("/api/entries/{}", more["id"]);
    assert_eq!(admin.call("DELETE", &path, Value::Null).await.status, 204);
    assert_eq!(left().await, 1.5);
}

#[tokio::test]
async fn a_finished_pot_stays_finished_and_what_is_put_aside_is_not_in_it() {
    for after in 1..=5 {
        let (_world, admin) = World::new().await;
        let session = admin.get("/api/session").await.ok();
        let today: Date = session["today"]
            .as_str()
            .expect("a date")
            .parse()
            .expect("a date");
        let meal = admin
            .post("/api/meals", risotto("pot-left-2", json!(1200)))
            .await;
        let id = meal.ok()["id"].clone();
        let left = async || admin.get("/api/meals").await.ok()[0]["pot_left"].clone();
        let eat = async |ago: i32, portion: f64| {
            let date = today.saturating_sub(ago.days());
            let eaten = json!({ "key": format!("pot-eaten-{ago}"), "date": date, "time": "12:00", "portion": portion });
            admin
                .post(&format!("/api/meals/{id}/eat"), eaten)
                .await
                .ok()
        };
        eat(after + 1, 2.0).await;
        assert_eq!(left().await == 2.0, after < 3, "{after} days after");
        eat(after, 2.0).await;
        assert_eq!(left().await, Value::Null, "{after} days after the end");
        if after < 5 {
            continue;
        }
        eat(0, 1.0).await;
        assert_eq!(left().await, 3.0, "a new one");
        eat(-1, 1.5).await;
        assert_eq!(left().await, 1.5, "some of it is for tomorrow");
    }
}
