//! Barcodes: what is found, who is asked, and what gets to the diary.

use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::products::{Say, YOGURT, open_yogurt, product, yogurt};
use crate::world::{Answer, Reply, User, World, item, soup};

const DAY: &str = "2026-03-01";
const COLA: &str = "4006381333931";

pub async fn scan(user: &User, code: &str) -> Value {
    user.get(&format!("/api/barcodes/{code}")).await.ok()
}

pub async fn eat(user: &User, key: &str, code: &str, grams: f64) -> Answer {
    let items = json!([{ "code": code, "grams": grams }]);
    let entry = json!({ "key": key, "date": DAY, "time": "12:00", "items": items });
    user.post("/api/entries", entry).await
}

pub fn food(name: &str, fat: f64, codes: &[&str]) -> Value {
    json!({ "name": name, "flags": [], "codes": codes,
            "per_100": { "kcal": 70, "protein": 4, "carbs": 5, "fat": fat } })
}

#[tokio::test]
async fn a_product_is_found_judged_and_written() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, open_yogurt());
    let found = scan(&admin, "8590000-000015").await;
    assert_eq!(
        (&found["code"], &found["state"]),
        (&json!(YOGURT), &json!("found"))
    );
    assert_eq!(found["message"], Value::Null);
    let product = &found["product"];
    assert_eq!(product["name"], "Bílý jogurt krémový, Luční");
    assert_eq!(
        (&product["source"], &product["food"]),
        (&json!("open_food_facts"), &Value::Null)
    );
    assert_eq!(
        product["per_100"]["fiber"],
        Value::Null,
        "unknown is not zero"
    );
    assert_eq!(
        (&product["flags"], &product["doubts"]),
        (&Value::Null, &json!([]))
    );
    assert_eq!(product["credit"]["name"], "Open Food Facts");
    assert_eq!(
        found["amount"],
        json!({ "value": 150.0, "unit": "g", "from": "package" })
    );
    assert_eq!(found["item"]["fat"], 4.5);
    assert_eq!(found["verdict"]["causes"], json!(["unknown_flags"]));
    assert_eq!(found["after"]["fat"], 45.5);
    assert_eq!(found["most"], 501.0);
    assert_eq!(found["diet"]["eaten"], 0.0);

    // Another amount asks nobody, and nothing was written.
    let more = admin
        .get(&format!("/api/barcodes/{YOGURT}?amount=600"))
        .await
        .ok();
    assert_eq!(
        (&more["item"]["fat"], &more["verdict"]["level"]),
        (&json!(18.0), &json!("avoid"))
    );
    assert_eq!(more["amount"]["from"], "asked");
    assert_eq!(world.products.questions().len(), 1);
    let unknown = admin.get(&format!("/api/barcodes/{COLA}?amount=10")).await;
    assert_eq!(unknown.status, 404);
    for wrong in ["0", "5001", "NaN"] {
        let path = format!("/api/barcodes/{YOGURT}?amount={wrong}");
        assert_eq!(admin.get(&path).await.status, 422, "{wrong}");
    }

    // Only the digits and the name of the app go out.
    let (uri, headers) = world.products.questions().remove(0);
    assert_eq!(uri.path(), format!("/api/v3.6/product/{YOGURT}"));
    let agent = headers["user-agent"].to_str().expect("a text");
    assert!(
        agent.starts_with("food/") && !agent.contains('@'),
        "{agent}"
    );
    let sent: Vec<_> = headers.keys().map(|name| name.as_str()).collect();
    assert!(
        sent.iter()
            .all(|name| ["user-agent", "accept", "accept-encoding", "host"].contains(name)),
        "{sent:?}"
    );

    let entry = eat(&admin, "yogurt-01", YOGURT, 200.0).await.ok();
    assert_eq!(entry["title"], "Bílý jogurt krémový, Luční");
    let written = &entry["items"][0];
    assert_eq!(
        (&written["source"], &written["code"]),
        (&json!("open_food_facts"), &json!(YOGURT))
    );
    assert_eq!(
        (&written["fat"], &entry["flags"]),
        (&json!(6.0), &Value::Null)
    );
    assert_eq!(written.get("unit"), None);
    // Repeated, it is the same one, and the amount is remembered.
    let again = eat(&admin, "yogurt-01", YOGURT, 200.0).await.ok();
    assert_eq!(again["id"], entry["id"]);
    let next = scan(&admin, YOGURT).await;
    assert_eq!(
        next["amount"],
        json!({ "value": 200.0, "unit": "g", "from": "last" })
    );
}

#[tokio::test]
async fn the_meal_so_far_counts() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    let lunch = json!({ "key": "lunch-001", "date": DAY, "time": "12:00", "flags": [],
                        "items": [item("řízek", 200.0, 400.0, 12.0)] });
    admin.post("/api/entries", lunch).await.ok();
    let path = format!("/api/barcodes/{YOGURT}?date={DAY}&time=12:30&meal=lunch");
    let found = admin.get(&path).await.ok();
    assert_eq!(found["diet"]["meal_so_far"]["fat_high"], 12.0);
    assert_eq!(found["most"], 101.0);
    assert_eq!(found["verdict"]["level"], "avoid");
    let path = format!("/api/barcodes/{YOGURT}?date={DAY}&time=12:30&meal=lunch&amount=101");
    assert_eq!(
        admin.get(&path).await.ok()["verdict"]["portion"],
        Value::Null
    );
}

#[tokio::test]
async fn with_nothing_left_no_amount_is_offered() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    let lunch = json!({ "key": "lunch-001", "date": DAY, "time": "12:00", "flags": [],
                        "items": [item("řízek", 200.0, 400.0, 15.0)] });
    admin.post("/api/entries", lunch).await.ok();
    let most = async |meal: &str, more: &str| {
        let path = format!("/api/barcodes/{YOGURT}?date={DAY}&{meal}{more}");
        let found = admin.get(&path).await.ok();
        (found["most"].clone(), found["verdict"]["level"].clone())
    };
    // The meal has taken all of its limit, another one has not.
    let lunch = "time=12:30&meal=lunch";
    let (at_lunch, _) = most(lunch, "").await;
    assert_eq!(at_lunch, 0.0);
    // A spoon of it is still all right.
    let spoon = most(lunch, "&amount=20&flags=").await;
    assert_eq!(spoon, (json!(0.0), json!("ok")));
    let dinner = "time=18:30&meal=dinner";
    assert_eq!(most(dinner, "").await.0, 501.0);
    // Then the whole day is over.
    let feast = json!({ "key": "feast-001", "date": DAY, "time": "15:00", "flags": [],
                        "items": [item("dort", 200.0, 900.0, 40.0)] });
    admin.post("/api/entries", feast).await.ok();
    assert_eq!(most(dinner, "").await.0, 0.0);
}

#[tokio::test]
async fn a_miss_leads_to_an_own_food() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let miss = scan(&admin, YOGURT).await;
    assert_eq!(
        (&miss["state"], &miss["product"]),
        (&json!("not_found"), &Value::Null)
    );
    assert!(
        miss["message"]
            .as_str()
            .is_some_and(|text| text.contains("Opiš"))
    );
    assert_eq!(eat(&admin, "unknown-1", YOGURT, 100.0).await.status, 422);

    let own = admin
        .post("/api/foods", food("Můj jogurt", 2.0, &[YOGURT]))
        .await
        .ok();
    assert_eq!(
        (&own["codes"], &own["unit"]),
        (&json!([YOGURT]), &json!("g"))
    );
    let asked = world.products.questions().len();
    let found = scan(&admin, YOGURT).await;
    assert_eq!(
        (&found["product"]["source"], &found["product"]["food"]["id"]),
        (&json!("own_food"), &own["id"])
    );
    assert_eq!(found["product"]["credit"], Value::Null);
    assert_eq!(
        world.products.questions().len(),
        asked,
        "own foods come first"
    );
    let entry = eat(&admin, "own-00001", YOGURT, 100.0).await.ok();
    assert_eq!(
        (&entry["items"][0]["source"], &entry["flags"]),
        (&json!("own_food"), &json!([]))
    );

    // Nothing of it is seen by anybody else.
    assert_eq!(scan(&eva, YOGURT).await["state"], "not_found");
    assert_eq!(eat(&eva, "eva-00001", YOGURT, 100.0).await.status, 422);
    eva.post("/api/foods", food("Evy jogurt", 9.0, &[YOGURT]))
        .await
        .ok();
    let found = scan(&eva, YOGURT).await;
    assert_eq!(
        (&found["product"]["name"], &found["amount"]["from"]),
        (&json!("Evy jogurt"), &json!("usual"))
    );
}

#[tokio::test]
async fn own_values_win_and_the_product_comes_back() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let before = eat(&admin, "before-01", YOGURT, 100.0).await.ok();
    let own = admin
        .post("/api/foods", food("Jogurt", 1.0, &[YOGURT]))
        .await
        .ok();
    let found = scan(&admin, YOGURT).await;
    assert_eq!(
        (
            &found["product"]["per_100"]["fat"],
            &found["product"]["package"]
        ),
        (&json!(1.0), &json!(150.0))
    );
    assert_eq!(
        eat(&admin, "after-001", YOGURT, 100.0).await.ok()["items"][0]["fat"],
        1.0
    );
    let path = format!("/api/entries/{}", before["id"]);
    assert_eq!(admin.get(&path).await.ok()["items"], before["items"]);

    // An older page knows no codes, so they stay.
    let path = format!("/api/foods/{}", own["id"]);
    let mut change = food("Jogurt", 1.5, &[]);
    change["revision"] = own["revision"].clone();
    change.as_object_mut().expect("an object").remove("codes");
    let changed = admin.put(&path, change).await.ok();
    assert_eq!(changed["codes"], json!([YOGURT]));
    let other = admin.post("/api/foods", food("Jiný", 1.0, &[YOGURT])).await;
    assert_eq!(other.status, 409);
    assert!(other.message().contains("Jogurt"), "{}", other.message());
    assert_eq!(
        admin.get("/api/foods").await.ok().as_array().map(Vec::len),
        Some(1)
    );
    // The code of a shop and a wrong one cannot be kept.
    for wrong in ["2012345012349", "8590000000016", "x"] {
        assert_eq!(
            admin
                .post("/api/foods", food("Jiný", 1.0, &[wrong]))
                .await
                .status,
            422
        );
    }

    admin.delete(&path).await;
    assert_eq!(
        scan(&admin, YOGURT).await["product"]["source"],
        "open_food_facts"
    );
    assert_eq!(world.products.questions().len(), 1);
}

#[tokio::test]
async fn a_label_remembers_the_code() {
    let (world, admin) = World::new().await;
    let mut package = soup();
    package["label"] = json!({ "name": "Sušenky", "per_100": { "kcal": 452, "protein": 7.5, "carbs": 62, "fat": 18, "fiber": 6 } });
    world.fake.set(Reply::Json(package));
    let save = async |key: &str, decision: Value| {
        let entry = admin.eat(key, "obal").await;
        let entry = admin.finished("entries", &entry["id"]).await;
        let mut decision = decision;
        decision["revision"] = entry["revision"].clone();
        decision["save"] = json!(true);
        admin
            .post(&format!("/api/entries/{}/label", entry["id"]), decision)
            .await
            .ok()
    };
    let saved = save("label-001", json!({ "code": YOGURT })).await;
    assert_eq!(saved["food"]["codes"], json!([YOGURT]));
    // Read again without a code, it keeps the one it has.
    let saved = save("label-002", json!({ "unit": "ml" })).await;
    assert_eq!(
        (&saved["food"]["codes"], &saved["food"]["unit"]),
        (&json!([YOGURT]), &json!("ml"))
    );
    let found = scan(&admin, YOGURT).await;
    assert_eq!(
        (&found["product"]["name"], &found["item"]["unit"]),
        (&json!("Sušenky"), &json!("ml"))
    );
    assert_eq!(world.products.questions().len(), 0);
}

#[tokio::test]
async fn every_failure_says_which_it_is() {
    let quick = |config: &mut food::config::Config| {
        let products = config.products.as_mut().expect("products");
        products.timeout = Duration::from_millis(300);
    };
    let (world, admin) = World::with(quick).await;
    let elsewhere = world.products.url.replace("127.0.0.1", "localhost");
    let elsewhere = format!("{elsewhere}/api/v3.6/product/{COLA}");
    world.products.set(COLA, yogurt());
    // Valid, but too large.
    let mut huge = product("Jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 3.0]);
    huge["generic_name"] = json!("x".repeat(200 * 1024));
    let eva = world.user(&admin, "eva").await;
    let users = [&admin, &eva];
    for (at, (say, state)) in [
        (Say::Silence, "unavailable"),
        (Say::Text("{\"product\": {".to_owned()), "unavailable"),
        (Say::Text("<html></html>".to_owned()), "unavailable"),
        (Say::Product(huge), "unavailable"),
        (Say::Status(500), "unavailable"),
        (Say::Status(404), "unavailable"),
        (Say::Redirect(elsewhere), "unavailable"),
        (Say::Status(429), "busy"),
    ]
    .into_iter()
    .enumerate()
    {
        world.products.set(YOGURT, say);
        // One of them alone may not ask so often.
        let answer = timeout(Duration::from_secs(5), scan(users[at % 2], YOGURT))
            .await
            .expect("in time");
        assert_eq!(answer["state"], state, "{at}");
        assert!(answer["message"].is_string());
    }
    // They wanted fewer questions, so they get none for a while.
    let asked = world.products.questions();
    assert_eq!(asked.len(), 8, "the redirect was not followed");
    world.products.set(YOGURT, yogurt());
    assert_eq!(scan(&admin, YOGURT).await["state"], "busy");
    assert_eq!(world.products.questions().len(), asked.len());
    // Own foods are found all the time.
    admin
        .post("/api/foods", food("Jogurt", 1.0, &[YOGURT]))
        .await
        .ok();
    assert_eq!(scan(&admin, YOGURT).await["state"], "found");
}

#[tokio::test]
async fn nobody_is_asked_too_often() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let jan = world.user(&admin, "jan").await;
    let codes = [
        "96385074",
        "20000011",
        COLA,
        YOGURT,
        "0036000291452",
        "0042100005264",
        "0012000003455",
        "0012300000451",
        "0012340000053",
        "0012345000065",
        "8590000000022",
    ];
    let state = async |user: &User, code: &str| scan(user, code).await["state"].clone();
    // What is not known is not asked about again.
    for _ in 0..20 {
        assert_eq!(state(&admin, codes[0]).await, "not_found");
        assert_eq!(state(&eva, codes[0]).await, "not_found");
    }
    assert_eq!(world.products.questions().len(), 1);
    for code in &codes[1..6] {
        assert_eq!(state(&admin, code).await, "not_found", "{code}");
    }
    // One user cannot use up everything.
    assert_eq!(state(&admin, codes[6]).await, "busy");
    for code in &codes[6..10] {
        assert_eq!(state(&eva, code).await, "not_found", "{code}");
    }
    assert_eq!(state(&jan, codes[10]).await, "busy");
    assert_eq!(world.products.questions().len(), 10);
}

#[tokio::test]
async fn without_permission_nobody_is_asked() {
    let (world, admin) = World::with(|config| config.products = None).await;
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["product_search"], false);
    let answer = scan(&admin, YOGURT).await;
    assert_eq!(answer["state"], "disabled");
    admin
        .post("/api/foods", food("Jogurt", 1.0, &[YOGURT]))
        .await
        .ok();
    assert_eq!(scan(&admin, YOGURT).await["state"], "found");
    assert_eq!(world.products.questions().len(), 0);
}

#[tokio::test]
async fn bad_codes_are_not_looked_up() {
    let (world, admin) = World::new().await;
    for wrong in ["8590000000016", "123", "abc"] {
        let answer = admin.get(&format!("/api/barcodes/{wrong}")).await;
        assert_eq!(answer.status, 422, "{wrong}");
        assert!(!answer.message().is_empty());
    }
    assert_eq!(scan(&admin, "2012345012349").await["state"], "shop_code");
    assert_eq!(
        world
            .visitor()
            .get(&format!("/api/barcodes/{YOGURT}"))
            .await
            .status,
        401
    );
    assert_eq!(world.products.questions().len(), 0);
}

#[tokio::test]
async fn two_scans_at_once_ask_once() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    world.products.set(YOGURT, yogurt());
    world.products.close();
    let open = async {
        world.products.asked(1).await;
        // The other one waits by now, or it comes later and finds it.
        tokio::task::yield_now().await;
        world.products.open();
    };
    let (first, second, ()) = tokio::join!(scan(&admin, YOGURT), scan(&eva, YOGURT), open);
    assert_eq!(
        (&first["state"], &second["state"]),
        (&json!("found"), &json!("found"))
    );
    assert_eq!(world.products.questions().len(), 1);
}

#[tokio::test]
async fn wrong_values_are_marked_and_missing_ones_stay_missing() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut no_fat = product("Šunka", (100.0, "g"), [110.0, 20.0, 1.0, 3.0]);
    no_fat["nutrition"]["aggregated_set"]["nutrients"]["fat"] = Value::Null;
    world.products.set(YOGURT, Say::Product(no_fat));
    let found = scan(&admin, YOGURT).await;
    assert_eq!(
        (&found["state"], &found["product"]["missing"]),
        (&json!("found"), &json!(["fat"]))
    );
    assert_eq!(found["product"]["per_100"]["fat"], Value::Null);
    assert_eq!(
        found["message"],
        "V Open Food Facts chybí tuk. Doplň to podle obalu."
    );
    for nothing in ["item", "verdict", "after", "most"] {
        assert_eq!(found[nothing], Value::Null, "{nothing}");
    }
    let refused = eat(&admin, "no-fat-01", YOGURT, 100.0).await;
    assert_eq!(
        (refused.status, refused.message()),
        (
            422,
            "V Open Food Facts chybí tuk. Doplň to podle obalu.".to_owned()
        )
    );

    let joules = product("Müsli", (500.0, "g"), [1590.0, 10.0, 60.0, 10.0]);
    world.products.set(COLA, Say::Product(joules));
    let found = scan(&admin, COLA).await;
    assert_eq!(found["product"]["doubts"][0]["code"], "kj_as_kcal");
    assert_eq!(
        (
            &found["product"]["per_100"]["kcal"],
            &found["amount"]["from"]
        ),
        (&json!(380.0), &json!("usual"))
    );
}

#[tokio::test]
async fn flags_said_once_are_known_the_next_time() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let eva = world.user(&admin, "eva").await;
    eva.start_diet().await;
    world.products.set(YOGURT, open_yogurt());
    let write = async |key: &str, time: &str, flags: Value, more: Option<Value>| {
        let mut items = vec![json!({ "code": YOGURT, "grams": 100 })];
        items.extend(more);
        let entry =
            json!({ "key": key, "date": DAY, "time": time, "flags": flags, "items": items });
        admin.post("/api/entries", entry).await.ok()
    };
    let known = async |user: &User| {
        let found = scan(user, YOGURT).await;
        let product = &found["product"];
        assert_eq!(product["flags"].is_null(), product["flags_from"].is_null());
        json!([
            product["flags"],
            product["flags_from"],
            found["verdict"]["causes"]
        ])
    };
    let unknown = json!([null, null, ["unknown_flags"]]);
    assert_eq!(known(&admin).await, unknown);

    // Not said, and said about more than this.
    let silent = write("flags-001", "08:00", Value::Null, None).await;
    assert_eq!(silent["flags"], Value::Null);
    let salad = item("salát", 100.0, 20.0, 0.2);
    write("flags-002", "09:00", json!(["fried"]), Some(salad)).await;
    assert_eq!(known(&admin).await, unknown);

    // "None of these" is an answer.
    write("flags-003", "10:00", json!([]), None).await;
    assert_eq!(known(&admin).await, json!([[], "last", []]));
    assert_eq!(scan(&admin, YOGURT).await["verdict"]["level"], "ok");
    let path = format!("/api/barcodes/{YOGURT}?amount=50");
    assert_eq!(admin.get(&path).await.ok()["product"]["flags_from"], "last");
    let next = write("flags-004", "11:00", Value::Null, None).await;
    assert_eq!(next["flags"], json!([]));
    assert_eq!(known(&eva).await, unknown, "nobody else sees it");

    // The latest answer holds, until it is taken back.
    let spicy = write("flags-005", "12:00", json!(["spicy"]), None).await;
    write("flags-006", "07:00", json!(["cream"]), None).await;
    assert_eq!(known(&admin).await, json!([["spicy"], "last", ["flags"]]));
    admin.delete(&format!("/api/entries/{}", spicy["id"])).await;
    assert_eq!(known(&admin).await, json!([[], "last", []]));

    // An own food without flags does not forget them, its own ones win.
    let mut own = food("Jogurt", 3.0, &[YOGURT]);
    own["flags"] = Value::Null;
    let mut own = admin.post("/api/foods", own).await.ok();
    assert_eq!(known(&admin).await, json!([[], "last", []]));
    let path = format!("/api/foods/{}", own["id"]);
    own["flags"] = json!(["cream"]);
    admin.put(&path, own).await.ok();
    assert_eq!(
        known(&admin).await,
        json!([["cream"], "own_food", ["flags"]])
    );
    let entry = write("flags-007", "13:00", Value::Null, None).await;
    assert_eq!(entry["flags"], json!(["cream"]));
}

#[tokio::test]
async fn flags_that_the_categories_settle_are_not_asked_for() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let with = |tags: &[&str]| {
        let mut yogurt = product("Bílý jogurt krémový", (150.0, "g"), [66.0, 4.1, 5.2, 3.0]);
        yogurt["categories_tags"] = json!(tags);
        Say::Product(yogurt)
    };
    let plain = ["en:dairies", "en:yogurts", "en:plain-yogurts"];
    world.products.set(YOGURT, with(&plain));
    let known = async || {
        let found = scan(&admin, YOGURT).await;
        let product = &found["product"];
        json!([
            product["flags"],
            product["flags_from"],
            found["verdict"]["causes"]
        ])
    };
    assert_eq!(known().await, json!([[], "product", []]));
    assert_eq!(scan(&admin, YOGURT).await["verdict"]["level"], "ok");

    // The entry gets them, and yet the user said nothing.
    let entry = eat(&admin, "settled-1", YOGURT, 100.0).await.ok();
    assert_eq!(entry["flags"], json!([]));
    assert_eq!(known().await, json!([[], "product", []]));
    // What the user says wins, also over an own food without flags.
    let path = format!("/api/entries/{}", entry["id"]);
    let mut change = entry.clone();
    change["flags"] = json!(["cream"]);
    admin.put(&path, change).await.ok();
    assert_eq!(known().await, json!([["cream"], "last", ["flags"]]));
    admin.delete(&path).await;
    let mut own = food("Jogurt", 3.0, &[YOGURT]);
    own["flags"] = Value::Null;
    admin.post("/api/foods", own).await.ok();
    assert_eq!(known().await, json!([null, null, ["unknown_flags"]]));

    // A yogurt that is crisps as well may be anything.
    world
        .products
        .set(COLA, with(&[&plain[..], &["en:crisps"]].concat()));
    let found = scan(&admin, COLA).await;
    assert_eq!(found["product"]["flags_from"], Value::Null);
    assert_eq!(found["verdict"]["causes"], json!(["unknown_flags"]));
}

#[tokio::test]
async fn nobody_is_asked_about_what_the_fat_and_the_name_make_clear() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let known = async |code: &str| {
        let found = scan(&admin, code).await;
        let product = &found["product"];
        json!([
            product["flags"],
            product["flags_from"],
            found["verdict"]["causes"]
        ])
    };
    let set = |code: &str, name: &str, values: [f64; 4]| {
        let product = product(name, (30.0, "g"), values);
        world.products.set(code, Say::Product(product));
    };
    set(YOGURT, "Meruňkový džem", [240.0, 0.5, 58.0, 0.1]);
    assert_eq!(known(YOGURT).await, json!([[], "product", []]));
    set(COLA, "Solené brambůrky", [536.0, 6.0, 52.0, 33.0]);
    assert_eq!(known(COLA).await, json!([["fried"], "product", ["flags"]]));
    // Nothing fried, but it bites.
    set("96385074", "Chilli omáčka", [120.0, 1.0, 28.0, 0.1]);
    let unknown = json!([null, null, ["unknown_flags"]]);
    assert_eq!(known("96385074").await, unknown);

    // From a package, without a word about them.
    let own = |name: &str, fat: f64, code: &str| {
        let mut own = food(name, fat, &[code]);
        own["flags"] = Value::Null;
        own["per_100"]["carbs"] = json!(12);
        own
    };
    // Energy that nothing explains may be alcohol, whatever it is called.
    let mut spirit = own("Bylinná z hor", 0.0, "8590000000039");
    spirit["per_100"] = json!({ "kcal": 220, "protein": 0, "carbs": 0, "fat": 0 });
    spirit["unit"] = json!("ml");
    for (food, code, flags) in [
        (
            own("Rýžové chlebíčky", 0.4, "8590000000084"),
            "8590000000084",
            json!([[], "product", []]),
        ),
        (
            own("Tvarohový dezert", 4.0, "8590000000022"),
            "8590000000022",
            unknown.clone(),
        ),
        (spirit, "8590000000039", unknown.clone()),
    ] {
        admin.post("/api/foods", food).await.ok();
        assert_eq!(known(code).await, flags, "{code}");
    }
    let entry = eat(&admin, "evident-1", "8590000000084", 20.0).await.ok();
    assert_eq!(entry["flags"], json!([]));

    // The product of the same code is known by a name that says more.
    let code = "8590000000114";
    let chilli = product("Čili džem", (30.0, "g"), [240.0, 0.5, 58.0, 0.1]);
    world.products.set(code, Say::Product(chilli));
    assert_eq!(known(code).await, unknown);
    assert_eq!(scan(&admin, code).await["product"]["is_open"], true);
    let mut jam = own("Džem", 0.1, code);
    jam["per_100"]["kcal"] = json!(66);
    admin.post("/api/foods", jam).await.ok();
    assert_eq!(known(code).await, unknown);
}

#[tokio::test]
async fn plain_yogurt_is_not_asked_about_and_its_fat_still_counts() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    let settled = async || {
        let found = scan(&admin, YOGURT).await;
        let product = &found["product"];
        assert_eq!(product["flags_from"], "product");
        assert_eq!(
            (&product["flags"], &product["is_open"]),
            (&json!([]), &json!(false))
        );
        assert_eq!(found["verdict"]["level"], "ok");
    };
    settled().await;
    let much = format!("/api/barcodes/{YOGURT}?amount=600");
    let much = admin.get(&much).await.ok();
    assert_eq!(much["verdict"]["level"], "avoid");

    // An own food of the same is told in the same way.
    let mut own = food("Selský jogurt", 3.0, &[YOGURT]);
    own["per_100"] = json!({ "kcal": 66, "protein": 4.1, "carbs": 5.2, "fat": 3 });
    own["flags"] = Value::Null;
    admin.post("/api/foods", own).await.ok();
    settled().await;
}

#[tokio::test]
async fn a_name_that_nobody_judged_yet_is_asked_about_until_the_next_answer() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let database = Connection::open(world.database()).expect("the database");
    let older = || {
        let sql = "UPDATE product SET data = json_remove(json_set(data, '$.flags', NULL), '$.is_name_judged'),
                       fetched = fetched - 100, checked = fetched - 100";
        assert_eq!(database.execute(sql, []).expect("older"), 1);
    };
    let flags = async || {
        let product = scan(&admin, YOGURT).await["product"].take();
        json!([product["flags"], product["is_open"]])
    };
    let asked = || world.products.questions().len();

    // Why there were none is not known: it may have been soya.
    older();
    let mut soya = product("Bílý jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 3.0]);
    soya["categories_tags"] = json!(["en:soy-yogurts"]);
    world.products.set(YOGURT, Say::Status(500));
    assert_eq!(flags().await, json!([null, true]));
    assert_eq!(asked(), 2);
    assert_eq!(flags().await, json!([null, true]));
    assert_eq!(asked(), 2, "in vain, so not again at once");

    older();
    world.products.set(YOGURT, Say::Product(soya));
    assert_eq!(flags().await, json!([null, true]));
    assert_eq!(asked(), 3, "its values are fresh, yet it is asked for");
    assert_eq!(flags().await, json!([null, true]));
    assert_eq!(asked(), 3, "now it is known");

    older();
    world.products.set(YOGURT, yogurt());
    assert_eq!(flags().await, json!([[], false]));
    assert_eq!(asked(), 4);
}

#[tokio::test]
async fn what_speaks_against_a_product_is_not_lost_with_an_own_food() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let jam = [66.0, 0.5, 15.0, 0.1];
    let yogurt = [66.0, 4.1, 5.2, 3.0];
    let alcohol = json!({ "value": 0.8, "unit": "% vol", "source": "packaging" });
    let none = Value::Null;
    for (code, name, brands, tag, alcohol, values) in [
        (YOGURT, "Kefír", "Luční", "en:kefirs", &alcohol, yogurt),
        (
            "8590000000022",
            "Džem",
            "Luční",
            "en:chili-jams",
            &none,
            jam,
        ),
        (
            "8590000000039",
            "Bílý jogurt",
            "Luční, Chilli Farm",
            "en:yogurts",
            &none,
            yogurt,
        ),
        (
            "8590000000114",
            "Jogurt natural",
            "Alpro",
            "en:soy-yogurts",
            &none,
            yogurt,
        ),
        // Known flags that the name does not tell are no less lost.
        (
            "8590000000084",
            "Mléko",
            "Luční",
            "en:creams",
            &none,
            [130.0, 3.0, 4.0, 10.0],
        ),
    ] {
        let mut outside = product(name, (150.0, "g"), values);
        outside["brands"] = json!(brands);
        outside["categories_tags"] = json!([tag]);
        if !alcohol.is_null() {
            outside["nutrition"]["aggregated_set"]["nutrients"]["alcohol"] = alcohol.clone();
        }
        world.products.set(code, Say::Product(outside));
        let found = scan(&admin, code).await;
        assert_eq!(found["product"]["is_open"], true, "{name}");
        assert_ne!(found["product"]["flags"], json!([]), "{name}");

        let mut own = food(name, values[3], &[code]);
        own["per_100"] = json!({ "kcal": values[0], "protein": values[1], "carbs": values[2],
                                 "fat": values[3] });
        own["flags"] = Value::Null;
        admin.post("/api/foods", own).await.ok();
        let found = scan(&admin, code).await;
        assert_eq!(found["product"]["source"], "own_food", "{name}");
        assert_eq!(found["product"]["is_open"], true, "{name}");
        assert_eq!(found["product"]["flags"], Value::Null, "{name}");
        assert_eq!(found["verdict"]["level"], "careful", "{name}");
    }
}

#[tokio::test]
async fn a_drink_with_declared_alcohol_is_not_fine() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let drink = |tag: &str, values: [f64; 4], alcohol: Value| {
        let mut drink = product("Nápoj", (150.0, "ml"), values);
        drink["categories_tags"] = json!(["en:beverages", tag]);
        drink["nutrition"]["aggregated_set"]["nutrients"]["alcohol"] = alcohol;
        Say::Product(drink)
    };
    let percent = |value: f64| json!({ "value": value, "unit": "% vol", "source": "packaging" });
    let more_than = json!({ "value": 0.1, "unit": "% vol", "modifier": ">" });
    let (settled, open) = (json!([["alcohol"], "product"]), json!([null, null]));
    for (code, tag, values, alcohol, flags, cause) in [
        (
            YOGURT,
            "en:lemonades",
            [60.0, 0.0, 8.0, 0.0],
            percent(4.5),
            &settled,
            "flags",
        ),
        (
            COLA,
            "en:fruit-juices",
            [80.0, 0.0, 2.0, 0.0],
            percent(11.0),
            &settled,
            "flags",
        ),
        (
            "96385074",
            "en:sodas",
            [40.0, 0.0, 8.0, 0.0],
            percent(1.0),
            &open,
            "unknown_flags",
        ),
        (
            "8590000000022",
            "en:sodas",
            [32.0, 0.0, 8.0, 0.0],
            more_than,
            &open,
            "unknown_flags",
        ),
    ] {
        world.products.set(code, drink(tag, values, alcohol));
        let found = scan(&admin, code).await;
        let product = &found["product"];
        assert_eq!(
            &json!([product["flags"], product["flags_from"]]),
            flags,
            "{tag}"
        );
        assert_eq!(found["verdict"]["level"], "careful", "{tag}");
        assert_eq!(found["verdict"]["causes"], json!([cause]), "{tag}");
        let entry = eat(&admin, &format!("drink-{code}"), code, 150.0)
            .await
            .ok();
        assert_eq!(entry["verdict"]["causes"], json!([cause]), "{tag}");
    }
}

#[tokio::test]
async fn doubted_values_settle_no_flags() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let yogurt = ["en:dairies", "en:yogurts", "en:plain-yogurts"];
    let milk = ["en:dairies", "en:milks"];
    for (code, tags, values, saturated, doubt, high) in [
        (
            YOGURT,
            &yogurt[..],
            [66.0, 4.1, 5.2, 3.0],
            6.0,
            "saturated_fat",
            None,
        ),
        (
            COLA,
            &yogurt,
            [130.0, 4.1, 5.2, 0.0],
            0.0,
            "unclear_energy",
            None,
        ),
        (
            "96385074",
            &yogurt,
            [130.0, 4.1, 5.2, 3.0],
            1.5,
            "more_energy",
            Some(5.2),
        ),
        (
            "8590000000022",
            &milk,
            [200.0, 3.4, 4.8, 0.0],
            0.0,
            "more_energy",
            Some(9.3),
        ),
    ] {
        let mut doubted = product("Výrobek", (150.0, "g"), values);
        doubted["categories_tags"] = json!(tags);
        doubted["nutrition"]["aggregated_set"]["nutrients"]["saturated-fat"]["value"] =
            json!(saturated);
        world.products.set(code, Say::Product(doubted));
        let found = scan(&admin, code).await;
        let product = &found["product"];
        assert_eq!(product["doubts"][0]["code"], doubt);
        assert_eq!(
            (&product["flags"], &product["flags_from"]),
            (&Value::Null, &Value::Null),
            "{code}"
        );
        let entry = eat(&admin, &format!("doubt-{code}"), code, 50.0).await;
        let Some(high) = high else {
            assert_eq!(entry.status, 422, "{}", entry.text);
            continue;
        };
        // The entry knows no doubts, but it does not say that all is fine.
        let entry = entry.ok();
        assert_eq!(entry["totals"]["fat_high"], high);
        assert_eq!(entry["flags"], Value::Null);
        assert_eq!(entry["verdict"]["level"], "careful");
        let causes = entry["verdict"]["causes"].as_array().expect("causes");
        assert!(causes.contains(&json!("unknown_flags")), "{causes:?}");
    }
}

#[tokio::test]
async fn flags_of_a_question_are_for_its_answer_only() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let ask = async |rest: &str| {
        let path = format!("/api/barcodes/{YOGURT}?{rest}");
        admin.get(&path).await
    };
    assert_eq!(ask("flags=").await.status, 404, "nobody is asked");
    world.products.set(YOGURT, open_yogurt());
    scan(&admin, YOGURT).await;
    for (rest, flags, level, amount) in [
        ("flags=", json!([]), "ok", 150.0),
        ("flags=&amount=40", json!([]), "ok", 40.0),
        (
            "flags=spicy,fried",
            json!(["fried", "spicy"]),
            "careful",
            150.0,
        ),
        ("flags=&amount=600", json!([]), "avoid", 600.0),
    ] {
        let found = ask(rest).await.ok();
        let product = &found["product"];
        assert_eq!(
            (&product["flags"], &product["flags_from"]),
            (&flags, &json!("asked"))
        );
        assert_eq!(found["verdict"]["level"], level, "{rest}");
        assert_eq!(
            (&found["amount"]["value"], &found["most"]),
            (&json!(amount), &json!(501.0))
        );
    }
    for wrong in ["flags=salty", "flags=fried,", "flags=,", "flags=Fried"] {
        assert_eq!(ask(wrong).await.status, 422, "{wrong}");
    }
    assert_eq!(
        scan(&admin, YOGURT).await["product"]["flags_from"],
        Value::Null
    );
    assert_eq!(world.products.questions().len(), 1);

    // They go before those of an own food too.
    let mut own = food("Jogurt", 3.0, &[YOGURT]);
    own["flags"] = json!(["cream"]);
    admin.post("/api/foods", own).await.ok();
    assert_eq!(ask("flags=").await.ok()["verdict"]["level"], "ok");
    assert_eq!(
        scan(&admin, YOGURT).await["product"]["flags"],
        json!(["cream"])
    );
}

#[tokio::test]
async fn flags_that_the_model_guessed_are_no_answer() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, open_yogurt());
    scan(&admin, YOGURT).await;
    let correct = async |entry: &Value, flags: Value| {
        world.fake.set(Reply::Json(json!({
            "title": "Jogurt", "confidence": "medium", "flags": flags,
            "items": [{ "name": "Bílý jogurt krémový, Luční", "grams": 50, "kcal": 33, "protein": 2.1,
                        "carbs": 2.6, "fat": 1.5, "fat_high": 1.5, "fiber": 0 }],
        })));
        let path = format!("/api/entries/{}/analyse", entry["id"]);
        let sentence = json!({ "revision": entry["revision"], "correction": "jen půlka" });
        admin.post(&path, sentence).await.ok();
        admin.finished("entries", &entry["id"]).await
    };
    let last = async || {
        let found = scan(&admin, YOGURT).await;
        json!([found["product"]["flags"], found["product"]["flags_from"]])
    };
    let entry = eat(&admin, "guess-001", YOGURT, 100.0).await.ok();
    let entry = correct(&entry, json!([])).await;
    assert_eq!(
        (&entry["flags"], &entry["items"][0]["code"]),
        (&json!([]), &json!(YOGURT))
    );
    assert_eq!(last().await, json!([null, null]));
    // A copy, or a page that sends back what it showed, does not make it one.
    let id = &entry["id"];
    let copy = json!({ "key": "guess-002", "date": DAY });
    admin
        .post(&format!("/api/entries/{id}/copy"), copy)
        .await
        .ok();
    let mut change = entry.clone();
    change["time"] = json!("13:00");
    change["title"] = json!("Jogurt k obědu");
    let path = format!("/api/entries/{id}");
    let mut entry = admin.put(&path, change).await.ok();
    assert_eq!(last().await, json!([null, null]));
    // Now the user says it.
    entry["flags"] = json!(["cream"]);
    let entry = admin.put(&path, entry).await.ok();
    assert_eq!(last().await, json!([["cream"], "last"]));
    // A guess in its place is no answer, taken back it is one again.
    let entry = correct(&entry, json!(["spicy"])).await;
    assert_eq!(entry["flags"], json!(["spicy"]));
    assert_eq!(last().await, json!([null, null]));
    let undo = json!({ "revision": entry["revision"] });
    admin
        .post(&format!("{path}/undo-correction"), undo)
        .await
        .ok();
    assert_eq!(last().await, json!([["cream"], "last"]));
}

#[tokio::test]
async fn an_own_food_made_meanwhile_wins() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    let own = food("Můj jogurt", 25.0, &[YOGURT]);
    let mut own = own;
    own["per_100"]["kcal"] = json!(270);
    world.products.close();
    let meanwhile = async {
        world.products.asked(1).await;
        let own = admin.post("/api/foods", own).await.ok();
        world.products.open();
        own
    };
    let (found, own) = tokio::join!(scan(&admin, YOGURT), meanwhile);
    assert_eq!(
        (&found["product"]["source"], &found["item"]["fat"]),
        (&json!("own_food"), &json!(37.5))
    );

    // It is deleted before it is written.
    admin.delete(&format!("/api/foods/{}", own["id"])).await;
    let write = async |source: Option<&str>| {
        let mut item = json!({ "code": YOGURT, "grams": 100 });
        if let Some(source) = source {
            item["source"] = json!(source);
        }
        let entry = json!({ "key": "gone-0001", "date": DAY, "items": [item] });
        admin.post("/api/entries", entry).await
    };
    let refused = write(Some("own_food")).await;
    assert_eq!(refused.status, 409);
    let body = refused.json();
    assert_eq!(body["code"], "other_product");
    assert_eq!(
        (&body["item"]["source"], &body["item"]["fat"]),
        (&json!("open_food_facts"), &json!(3.0))
    );
    let day = admin.get(&format!("/api/days/{DAY}")).await.ok();
    assert_eq!(day["entries"], json!([]));
    let written = write(body["item"]["source"].as_str()).await.ok();
    assert_eq!(written["items"][0], body["item"]);
    // Repeated, it is the same whatever the code stands for.
    assert_eq!(write(Some("own_food")).await.ok()["id"], written["id"]);
    assert_eq!(write(None).await.ok()["id"], written["id"]);
}

#[tokio::test]
async fn a_known_product_does_not_wait_for_a_silent_server() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let database = Connection::open(world.database()).expect("the database");
    let sql = "UPDATE product SET fetched = fetched - ?1, checked = checked - ?1";
    database.execute(sql, [40 * 24 * 3600]).expect("older");
    world.products.set(YOGURT, Say::Silence);
    let found = timeout(Duration::from_secs(4), scan(&admin, YOGURT)).await;
    assert_eq!(found.expect("in time")["product"]["per_100"]["fat"], 3.0);
    assert_eq!(world.products.questions().len(), 2);
    // Another time, not at once.
    let found = timeout(Duration::from_secs(1), scan(&admin, YOGURT)).await;
    assert_eq!(found.expect("at once")["state"], "found");
    assert_eq!(world.products.questions().len(), 2);
}

#[tokio::test]
async fn a_renamed_drink_is_still_in_millilitres() {
    let (world, admin) = World::new().await;
    let cream = product("Smetana", (200.0, "ml"), [206.0, 2.5, 4.0, 20.0]);
    world.products.set(COLA, Say::Product(cream));
    scan(&admin, COLA).await;
    let entry = eat(&admin, "cream-001", COLA, 50.0).await.ok();
    let path = format!("/api/entries/{}", entry["id"]);
    let plain = |name: &str| {
        let mut item = entry["items"][0].clone();
        let fields = item.as_object_mut().expect("an item");
        for field in ["unit", "source", "code"] {
            fields.remove(field);
        }
        item["name"] = json!(name);
        item
    };
    let put = async |revision: &Value, items: Value| {
        let change = json!({ "revision": revision, "date": DAY, "time": "12:00", "title": "Káva",
                             "flags": null, "items": items });
        admin.put(&path, change).await.ok()
    };
    let changed = put(&entry["revision"], json!([plain("Smetana do kávy")])).await;
    assert_eq!(changed["items"][0]["unit"], "ml");
    assert_eq!(changed["items"][0].get("source"), None);
    // Two of one name, one of them weighed.
    let mut weighed = plain("Smetana do kávy");
    weighed["unit"] = json!("g");
    let both = json!([plain("Smetana do kávy"), weighed]);
    let changed = put(&changed["revision"], both).await;
    let both = json!([plain("Smetana do kávy"), plain("Smetana do kávy")]);
    let changed = put(&changed["revision"], both).await;
    let units = [0, 1].map(|at| changed["items"][at].get("unit").cloned());
    assert_eq!(units, [Some(json!("ml")), None]);

    // The model may rename it too.
    world.fake.set(Reply::Json(json!({
        "title": "Káva", "confidence": "medium", "flags": [],
        "items": [{ "name": "smetana ke šlehání", "grams": 50, "kcal": 165, "protein": 1, "carbs": 1.5,
                    "fat": 17, "fat_high": 17, "fiber": 0 }],
    })));
    let sentence = json!({ "revision": changed["revision"], "correction": "byla ke šlehání" });
    admin.post(&format!("{path}/analyse"), sentence).await.ok();
    let corrected = admin.finished("entries", &entry["id"]).await;
    assert_eq!(corrected["items"][0]["unit"], "ml");
}

#[tokio::test]
async fn a_crumb_vouches_for_nothing() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let crumb = eat(&admin, "crumb-001", YOGURT, 0.5).await.ok();
    assert_eq!(crumb["items"][0]["source"], "open_food_facts");
    let mut claimed = item("Bílý jogurt, Luční", 200.0, 500.0, 41.0);
    claimed["source"] = json!("open_food_facts");
    claimed["code"] = json!(YOGURT);
    let entry = json!({ "key": "crumb-002", "date": DAY, "items": [claimed] });
    let entry = admin.post("/api/entries", entry).await.ok();
    assert_eq!(entry["items"][0].get("source"), None);
}

#[tokio::test]
async fn millilitres_stay_millilitres() {
    let (world, admin) = World::new().await;
    world.products.set(
        COLA,
        Say::Product(product("Limonáda", (330.0, "ml"), [42.0, 0.0, 10.5, 0.0])),
    );
    let found = scan(&admin, COLA).await;
    assert_eq!(
        found["amount"],
        json!({ "value": 330.0, "unit": "ml", "from": "package" })
    );
    let entry = eat(&admin, "drink-001", COLA, 330.0).await.ok();
    assert_eq!(entry["items"][0]["unit"], "ml");
    // Copies, own meals and half a portion too.
    let id = &entry["id"];
    let copy = admin
        .post(
            &format!("/api/entries/{id}/copy"),
            json!({ "key": "copy-0001", "date": DAY }),
        )
        .await
        .ok();
    assert_eq!(copy["items"], entry["items"]);
    let meal = admin
        .post("/api/meals", json!({ "key": "meal-0001", "entry_id": id }))
        .await
        .ok();
    let half = json!({ "key": "half-0001", "portion": 0.5 });
    let half = admin
        .post(&format!("/api/meals/{}/eat", meal["id"]), half)
        .await
        .ok();
    let half = &half["items"][0];
    assert_eq!(
        (&half["grams"], &half["unit"], &half["source"]),
        (&json!(165.0), &json!("ml"), &json!("open_food_facts"))
    );
}

#[tokio::test]
async fn the_source_holds_only_for_its_own_values() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let entry = eat(&admin, "source-01", YOGURT, 100.0).await.ok();
    let path = format!("/api/entries/{}", entry["id"]);
    let put = async |revision: &Value, item: Value| {
        let change = json!({ "revision": revision, "date": DAY, "time": "12:00", "title": "Jogurt",
                             "flags": null, "items": [item] });
        admin.put(&path, change).await.ok()
    };
    // Another amount from a page that knows nothing of sources.
    let old = &entry["items"][0];
    let half = json!({ "name": old["name"], "grams": 50, "kcal": 33, "protein": 2.1, "carbs": 2.6, "fat": 1.5 });
    let changed = put(&entry["revision"], half).await;
    assert_eq!(changed["items"][0]["source"], "open_food_facts");
    // Other values that still claim to be theirs.
    let mut claimed = changed["items"][0].clone();
    claimed["fat"] = json!(0.1);
    claimed["fat_high"] = json!(0.1);
    let changed = put(&changed["revision"], claimed).await;
    assert_eq!(
        (
            changed["items"][0].get("source"),
            changed["items"][0].get("code")
        ),
        (None, None)
    );

    // An item of `/recent` is put in a new entry as it is.
    eat(&admin, "source-02", YOGURT, 80.0).await.ok();
    let recent = admin.get("/api/recent").await.ok();
    let same = &recent["items"][0];
    assert_eq!(same["code"], YOGURT);
    let again = json!({ "key": "source-03", "date": DAY, "items": [same] });
    assert_eq!(
        admin.post("/api/entries", again).await.ok()["items"][0]["source"],
        "open_food_facts"
    );
    // A mistake in a whole item does not make it the product.
    let broken =
        json!({ "key": "source-04", "items": [{ "code": YOGURT, "grams": 50, "name": "x" }] });
    assert_eq!(admin.post("/api/entries", broken).await.status, 422);
}

#[tokio::test]
async fn a_sentence_keeps_the_source_of_what_it_leaves() {
    let (world, admin) = World::new().await;
    world.products.set(
        COLA,
        Say::Product(product("Limonáda", (330.0, "ml"), [42.0, 0.0, 10.5, 0.0])),
    );
    scan(&admin, COLA).await;
    let entry = eat(&admin, "drink-001", COLA, 200.0).await.ok();
    world.fake.set(Reply::Json(json!({
        "title": "Limonáda a rohlík", "confidence": "medium", "flags": [],
        "items": [
            { "name": "Limonáda, Luční", "grams": 100, "kcal": 42, "protein": 0, "carbs": 10.5, "fat": 0, "fat_high": 0, "fiber": 0 },
            { "name": "rohlík", "grams": 43, "kcal": 125, "protein": 4, "carbs": 25, "fat": 1, "fat_high": 1, "fiber": 1 },
        ],
    })));
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    let sentence =
        json!({ "revision": entry["revision"], "correction": "jen půlka a k tomu rohlík" });
    admin.post(&path, sentence).await.ok();
    let corrected = admin.finished("entries", &entry["id"]).await;
    let items = &corrected["items"];
    assert_eq!(
        (&items[0]["unit"], &items[0]["code"]),
        (&json!("ml"), &json!(COLA))
    );
    assert_eq!((items[1].get("unit"), items[1].get("source")), (None, None));
    let (_, request) = world.fake.requests().pop().expect("a request");
    let request = request.to_string();
    assert!(!request.contains(COLA) && !request.contains("open_food_facts"));
}

#[tokio::test]
async fn a_late_request_after_undo_writes_nothing() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    assert_eq!(admin.delete("/api/keys/late-0001").await.status, 204);
    let late = eat(&admin, "late-0001", YOGURT, 100.0).await;
    assert_eq!(
        (late.status, late.message()),
        (409, "Tohle už bylo smazané.".to_owned())
    );
    eat(&admin, "early-001", YOGURT, 100.0).await.ok();
    assert_eq!(admin.delete("/api/keys/early-001").await.status, 204);
    let day = admin.get(&format!("/api/days/{DAY}")).await.ok();
    assert_eq!(day["entries"], json!([]));
    assert_eq!(scan(&admin, YOGURT).await["amount"]["from"], "package");
}

#[tokio::test]
async fn old_products_are_refreshed_and_never_lost() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let older = |days: i64| {
        let database = Connection::open(world.database()).expect("the database");
        let sql = "UPDATE product SET fetched = fetched - ?1, checked = checked - ?1";
        database.execute(sql, [days * 24 * 3600]).expect("older");
    };
    let fat = async || {
        let found = scan(&admin, YOGURT).await;
        found["product"]["per_100"]["fat"].as_f64()
    };
    let asked = || world.products.questions().len();
    let new = |fat: Value| {
        let mut product = product("Bílý jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 2.5]);
        product["nutrition"]["aggregated_set"]["nutrients"]["fat"] = fat;
        Say::Product(product)
    };
    world.products.set(YOGURT, new(json!({ "value": 2.5 })));
    older(29);
    assert_eq!((fat().await, asked()), (Some(3.0), 1));
    older(2);
    assert_eq!((fat().await, asked()), (Some(2.5), 2));
    // An outage, a product that is gone and one that lost its fat.
    for (count, say) in [
        (3, Say::Status(500)),
        (
            4,
            Say::Text("{\"result\":{\"id\":\"product_not_found\"}}".to_owned()),
        ),
        (5, new(Value::Null)),
    ] {
        world.products.set(YOGURT, say);
        older(31);
        assert_eq!((fat().await, asked()), (Some(2.5), count));
        // Not again at once.
        assert_eq!((fat().await, asked()), (Some(2.5), count));
    }
}

#[tokio::test]
async fn a_refresh_asks_once_and_sees_a_new_own_food() {
    let (world, admin) = World::new().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    let database = Connection::open(world.database()).expect("the database");
    let sql = "UPDATE product SET fetched = fetched - ?1, checked = checked - ?1";
    database.execute(sql, [40 * 24 * 3600]).expect("older");
    world.products.close();
    let meanwhile = async {
        world.products.asked(2).await;
        world.products.open();
    };
    let one = || scan(&admin, YOGURT);
    let (a, b, c, d, ()) = tokio::join!(one(), one(), one(), one(), meanwhile);
    for found in [a, b, c, d] {
        assert_eq!(found["product"]["per_100"]["fat"], 3.0);
    }
    assert_eq!(world.products.questions().len(), 2);

    database.execute(sql, [40 * 24 * 3600]).expect("older");
    world.products.close();
    let mut own = food("Můj jogurt", 25.0, &[YOGURT]);
    own["per_100"]["kcal"] = json!(270);
    let meanwhile = async {
        world.products.asked(3).await;
        admin.post("/api/foods", own).await.ok();
        world.products.open();
    };
    let (found, ()) = tokio::join!(one(), meanwhile);
    assert_eq!(found["product"]["source"], "own_food");
}

#[tokio::test]
async fn the_export_names_the_source() {
    let (world, admin) = World::new().await;
    world.products.set(
        COLA,
        Say::Product(product("Limonáda", (330.0, "ml"), [42.0, 0.0, 10.5, 0.0])),
    );
    scan(&admin, COLA).await;
    eat(&admin, "drink-001", COLA, 330.0).await.ok();
    let own = admin
        .post("/api/foods", food("Tvaroh", 1.0, &[]))
        .await
        .ok();
    let entry = json!({ "key": "own-00001", "date": DAY, "time": "13:00",
                        "items": [{ "food_id": own["id"], "grams": 100 }, item("rohlík", 43.0, 125.0, 1.0)] });
    admin.post("/api/entries", entry).await.ok();
    let period = format!("from={DAY}&to={DAY}");
    let csv = admin.get(&format!("/api/export/csv?{period}")).await.text;
    let rows: Vec<_> = csv.lines().collect();
    let columns = rows[0].split(';').count();
    assert!(
        rows.iter().all(|row| row.split(';').count() == columns),
        "{csv}"
    );
    assert!(
        rows[1].ends_with(&format!(";ml;Open Food Facts (ODbL);{COLA};")),
        "{csv}"
    );
    assert!(rows[2].ends_with(";g;vlastní potravina;;"), "{csv}");
    assert!(rows[3].ends_with(";g;;;"), "{csv}");
    let json = admin.get(&format!("/api/export/json?{period}")).await.ok();
    assert!(
        json["open_food_facts"]
            .as_str()
            .is_some_and(|text| text.contains("ODbL"))
    );
    assert_eq!(json["entries"][0]["items"][0]["source"], "open_food_facts");
}

#[tokio::test]
async fn twice_as_much_is_counted_from_the_package() {
    let (world, admin) = World::new().await;
    let milk = Say::Product(product("Mléko", (1000.0, "g"), [47.0, 3.4, 4.8, 1.5]));
    world.products.set(YOGURT, milk);
    scan(&admin, YOGURT).await;
    let curd = json!({ "name": "Tvaroh", "flags": [], "per_100": { "kcal": 47, "protein": 3.4, "carbs": 4.8, "fat": 1.5 } });
    let curd = admin.post("/api/foods", curd).await.ok();
    let items = json!([{ "code": YOGURT, "grams": 150 }, { "food_id": curd["id"], "grams": 150 },
                       item("kaše", 150.0, 71.0, 2.3)]);
    let new = json!({ "key": "exact-001", "date": DAY, "time": "12:00", "title": "Snídaně", "items": items });
    let entry = admin.post("/api/entries", new).await.ok();
    let fat = |entry: &Value| [0, 1, 2].map(|n| entry["items"][n]["fat"].as_f64().expect("fat"));
    assert_eq!(fat(&entry), [2.3; 3]);
    // As the page counts it: from the rounded values.
    let times = async |entry: &Value, times: f64| {
        let mut items = entry["items"].clone();
        for item in items.as_array_mut().expect("items") {
            for name in [
                "grams", "kcal", "protein", "carbs", "fat", "fat_high", "fiber",
            ] {
                item[name] = json!(item[name].as_f64().expect("a number") * times);
            }
        }
        let change = json!({ "revision": entry["revision"], "date": DAY, "time": "12:00", "title": "Snídaně",
                             "portion": times, "flags": [], "items": items });
        let path = format!("/api/entries/{}", entry["id"]);
        admin.put(&path, change).await.ok()
    };
    let double = times(&entry, 2.0).await;
    assert_eq!(
        fat(&double),
        [4.5, 4.5, 4.6],
        "of an estimate nothing better is known"
    );
    assert_eq!(double["items"][0]["source"], "open_food_facts");
    assert_eq!(fat(&times(&double, 0.5).await)[..2], [2.3, 2.3]);
}

#[tokio::test]
async fn more_of_a_crumb_is_counted_from_the_package() {
    let (world, admin) = World::new().await;
    // Fat in 100 g, the crumb, the amount after it, its fat, the one that rounded values would give.
    for (n, (fat, crumb, grams, exact, rough)) in
        [(3.5, 10.0, 250.0, 8.8, 10.0), (0.9, 5.0, 150.0, 1.4, 0.0)]
            .into_iter()
            .enumerate()
    {
        let milk = product("Mléko", (1000.0, "g"), [50.0, 3.4, 4.8, fat]);
        let code = [YOGURT, COLA][n];
        world.products.set(code, Say::Product(milk));
        scan(&admin, code).await;
        let entry = eat(&admin, &format!("crumb-more-{n}"), code, crumb)
            .await
            .ok();
        let path = format!("/api/entries/{}", entry["id"]);
        let times = grams / crumb;
        let mut more = entry["items"][0].clone();
        for name in [
            "grams", "kcal", "protein", "carbs", "fat", "fat_high", "fiber",
        ] {
            more[name] = json!(more[name].as_f64().expect("a number") * times);
        }
        assert!((more["fat"].as_f64().expect("fat") - rough).abs() < 1e-9);
        let put = async |revision: &Value, item: &Value| {
            let change = json!({ "revision": revision, "date": DAY, "time": "12:00", "title": "Mléko", "flags": [], "items": [item] });
            admin.put(&path, change).await.ok()
        };
        // Nobody asks where it is from by its rounded values.
        let changed = put(&entry["revision"], &more).await;
        let item = &changed["items"][0];
        assert_eq!(
            (&item["fat"], &item["source"]),
            (&json!(exact), &json!("open_food_facts"))
        );
        // What is written by hand holds, with another amount and with the same one.
        let mut by_hand = item.clone();
        by_hand["fat"] = json!(exact + 0.1);
        by_hand["fat_high"] = by_hand["fat"].clone();
        let changed = put(&changed["revision"], &by_hand).await;
        assert_eq!(changed["items"][0]["fat"], by_hand["fat"]);
        by_hand["grams"] = json!(grams * 2.0);
        by_hand["fat"] = json!(exact * 2.0 + 1.0);
        by_hand["fat_high"] = by_hand["fat"].clone();
        let changed = put(&changed["revision"], &by_hand).await;
        assert_eq!(changed["items"][0]["fat"], by_hand["fat"]);
    }
}

#[tokio::test]
async fn a_new_entry_of_more_portions_is_counted_from_the_package() {
    let (world, admin) = World::new().await;
    let milk = product("Mléko", (1000.0, "g"), [47.0, 3.4, 4.8, 1.5]);
    world.products.set(YOGURT, Say::Product(milk));
    scan(&admin, YOGURT).await;
    let one = eat(&admin, "portions-1", YOGURT, 150.0).await.ok()["items"][0].clone();
    let double = |fat: f64| {
        let mut item = one.clone();
        for name in ["grams", "kcal", "protein", "carbs", "fiber"] {
            item[name] = json!(item[name].as_f64().expect("a number") * 2.0);
        }
        (item["fat"], item["fat_high"]) = (json!(fat), json!(fat));
        item
    };
    for (key, fat, stored) in [("portions-2", 4.6, 4.5), ("portions-3", 5.2, 5.2)] {
        let new = json!({ "key": key, "date": DAY, "time": "12:00", "title": "Mléko", "portion": 2, "items": [double(fat)] });
        let entry = admin.post("/api/entries", new).await.ok();
        assert_eq!(entry["items"][0]["fat"], stored, "{key}");
    }
}
