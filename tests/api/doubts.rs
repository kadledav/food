//! Products whose fat cannot be believed: the doubt has to get to everything
//! that is made of them.

use serde_json::{Value, json};

use crate::barcodes::{eat, food, scan};
use crate::products::{Say, YOGURT, product, yogurt};
use crate::world::{User, World, item};

const DAY: &str = "2026-03-01";

async fn judged(user: &User, amount: f64) -> Value {
    let path = format!("/api/barcodes/{YOGURT}?flags=&amount={amount}");
    user.get(&path).await.ok()
}

/// The verdict of what is suggested after it was eaten on some days.
async fn suggested(user: &User, amount: f64) -> Value {
    for day in 1..=3 {
        let entry = json!({
            "key": format!("doubt-00{day}"), "date": format!("2026-02-0{day}"), "time": "12:00",
            "flags": [], "items": [{ "code": YOGURT, "grams": amount, "source": "open_food_facts" }],
        });
        user.post("/api/entries", entry).await.ok();
    }
    let suggestions = user.get("/api/suggestions?meal=lunch").await.ok();
    suggestions["suggestions"][0].clone()
}

#[tokio::test]
async fn energy_without_fat_is_told_and_counted() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    // 66 kcal are too much for what it has.
    let light = product("Jogurt", (500.0, "g"), [66.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    let found = scan(&admin, YOGURT).await;
    let per_100 = &found["product"]["per_100"];
    assert_eq!(
        (&per_100["fat"], &per_100["fat_high"]),
        (&json!(0.0), &json!(3.2))
    );
    assert_eq!(found["product"]["doubts"][0]["code"], "more_energy");

    let little = judged(&admin, 100.0).await;
    assert_eq!(little["verdict"]["level"], "careful");
    assert_eq!(little["verdict"]["causes"], json!(["doubt"]));
    // Why the values are doubted is said once, by the doubts.
    assert_eq!(little["verdict"]["reason"], "Nejvýš 3,2 g tuku.");
    let message = little["product"]["doubts"][0]["message"].as_str();
    assert!(message.is_some_and(|message| message.contains("tuku tedy může být víc")));
    assert_eq!(little["most"], 470.0);
    let most = judged(&admin, 470.0).await;
    assert_eq!(most["verdict"]["portion"], Value::Null);
    let more = judged(&admin, 471.0).await;
    assert_eq!(more["verdict"]["portion"], 0.75);

    let written = eat(&admin, "light-001", YOGURT, 500.0).await.ok();
    assert_eq!(written["items"][0]["fat_high"], 16.0);
    let day = admin.get("/api/days/2026-03-01").await.ok();
    assert_eq!(day["totals"]["fat_high"], 16.0);
    let copy = json!({ "key": "light-002", "date": "2026-03-02" });
    let path = format!("/api/entries/{}/copy", written["id"]);
    let copy = admin.post(&path, copy).await.ok();
    assert_eq!(copy["totals"]["fat_high"], 16.0);
    let csv = admin
        .get("/api/export/csv?from=2026-03-01&to=2026-03-01")
        .await;
    assert!(csv.text.contains(";0;16;"), "{}", csv.text);
}

#[tokio::test]
async fn a_report_says_what_is_from_packages_and_what_is_doubted() {
    let (world, admin) = World::new().await;
    let light = product("Jogurt", (500.0, "g"), [66.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    let path = format!("/api/report?from={DAY}&to={DAY}");
    let roast = json!({ "key": "roast-001", "date": DAY, "time": "12:00", "flags": [],
                        "items": [item("pečeně", 200.0, 600.0, 30.0)] });
    admin.post("/api/entries", roast).await.ok();
    let estimated = admin.get(&path).await.ok();
    assert_eq!(estimated["diary"]["from_packages"], false);
    assert_eq!(estimated["fattiest"][0]["doubted"], false);

    scan(&admin, YOGURT).await;
    eat(&admin, "light-001", YOGURT, 500.0).await.ok();
    let report = admin.get(&path).await.ok();
    assert_eq!(report["diary"]["from_packages"], true);
    let trouble = json!({ "key": "trouble-01", "date": DAY, "time": "17:00", "strength": 1 });
    admin.post("/api/troubles", trouble).await.ok();
    let report = admin.get(&path).await.ok();
    let meals = report["troubles"][0]["meals"].as_array().expect("meals");
    let doubted: Vec<_> = meals
        .iter()
        .filter(|meal| meal["doubted"] == true)
        .collect();
    assert_eq!(doubted.len(), 1, "{meals:?}");
    assert_eq!(
        (&doubted[0]["fat"], &doubted[0]["fat_high"]),
        (&json!(0.0), &json!(16.0))
    );
}

#[tokio::test]
async fn doubted_fat_is_never_suggested_as_fine() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let light = product("Jogurt", (500.0, "g"), [66.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    scan(&admin, YOGURT).await;
    let offered = suggested(&admin, 400.0).await;
    assert_eq!(offered["verdict"]["level"], "careful");
    assert_eq!(offered["totals"]["fat_high"], 12.8);
}

#[tokio::test]
async fn fat_that_cannot_be_right_is_missing() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut biscuits = product("Sušenky", (100.0, "g"), [300.0, 5.0, 20.0, 0.0]);
    biscuits["nutrition"]["aggregated_set"]["nutrients"]["saturated-fat"]["value"] = json!(15);
    let mut zeros = product("Nic", (100.0, "g"), [0.0; 4]);
    zeros["nutrition"]["aggregated_set"]["nutrients"]["salt"] = Value::Null;
    let mut serving = product("Porce", (100.0, "g"), [120.0, 2.0, 15.0, 6.0]);
    serving["nutrition"]["aggregated_set"]["per"] = json!("serving");
    let codes = [YOGURT, "4006381333931", "8590000000022"];
    for (code, (product, doubt)) in codes.into_iter().zip([
        (biscuits, "saturated_fat"),
        (zeros, "empty"),
        (serving, "not_per_100"),
    ]) {
        world.products.set(code, Say::Product(product));
        let found = scan(&admin, code).await;
        assert_eq!(found["product"]["doubts"][0]["code"], doubt);
        let per_100 = &found["product"]["per_100"];
        assert_eq!(
            (&per_100["fat"], &per_100["fat_high"]),
            (&Value::Null, &Value::Null)
        );
        assert_eq!(
            (&found["verdict"], &found["most"]),
            (&Value::Null, &Value::Null)
        );
        assert!(
            found["message"]
                .as_str()
                .is_some_and(|text| text.contains("tuk"))
        );
        assert_eq!(eat(&admin, "missing-1", code, 100.0).await.status, 422);
    }
}

/// As if it was found so many days earlier.
fn grow_old(world: &World, days: u32) {
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let sql = "UPDATE product SET fetched = fetched - ?1, checked = checked - ?1";
    database.execute(sql, [days * 24 * 3600]).expect("older");
}

#[tokio::test]
async fn prepared_food_counts_as_it_is_eaten() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let soup = |serving: f64, preparation: &str, values: [f64; 4]| {
        let mut soup = product("Polévka", (60.0, "g"), values);
        soup["nutrition"]["aggregated_set"]["preparation"] = json!(preparation);
        soup["serving_quantity"] = json!(serving);
        soup["serving_quantity_unit"] = json!("g");
        Say::Product(soup)
    };
    let bowl = [40.0, 1.0, 6.0, 1.4];
    world.products.set(YOGURT, soup(250.0, "prepared", bowl));
    let found = scan(&admin, YOGURT).await;
    let name = "Polévka, Luční, po přípravě";
    let shown = &found["product"];
    assert_eq!(
        (&shown["name"], &shown["package"], &shown["serving"]),
        (&json!(name), &Value::Null, &json!(250.0))
    );
    assert_eq!(shown["per_100"]["fat_high"], 1.4);
    assert_eq!(shown["doubts"][0]["code"], "prepared");
    let message = shown["doubts"][0]["message"].as_str().expect("a sentence");
    assert!(message.contains("kolik hotového jídla"), "{message}");
    assert_eq!(
        (&found["amount"]["value"], &found["amount"]["from"]),
        (&json!(250.0), &json!("serving"))
    );
    let judged = judged(&admin, 250.0).await;
    assert_eq!(judged["verdict"]["causes"], json!(["doubt"]));
    assert_eq!(judged["verdict"]["level"], "careful");
    assert_eq!(judged["most"], 1074.0);
    // Written, it is an entry like others.
    let offered = suggested(&admin, 250.0).await;
    assert_eq!(offered["verdict"]["level"], "ok");
    assert_eq!(offered["title"], name);
    assert_eq!(offered["totals"]["fat_high"], 3.5);
    let last = scan(&admin, YOGURT).await;
    assert_eq!(last["amount"]["from"], "last");

    // Somebody typed in the values of the powder: a bowl is no amount of it,
    // and more fat than before is no mistake, nor is less.
    let powder = [410.0, 10.0, 60.0, 14.0];
    for (values, preparation, from) in [(powder, "as_sold", "serving"), (bowl, "prepared", "last")]
    {
        grow_old(&world, 40);
        world.products.set(YOGURT, soup(15.0, preparation, values));
        let found = scan(&admin, YOGURT).await;
        assert_eq!(found["amount"]["from"], from, "{preparation}");
        let per_100 = &found["product"]["per_100"];
        assert_eq!(per_100["fat"], per_100["fat_high"]);
        assert_eq!(per_100["fat"], values[3]);
    }

    // The serving may be of the powder, so nobody knows how much a bowl is.
    let code = "4006381333931";
    world.products.set(code, soup(15.0, "prepared", bowl));
    let found = scan(&admin, code).await;
    assert_eq!(
        (&found["amount"]["value"], &found["amount"]["from"]),
        (&json!(100.0), &json!("usual"))
    );
    // An own food for the powder does not get the bowl either.
    let own = |name: &str| food(name, 14.0, &["8590000000022"]);
    world
        .products
        .set("8590000000022", soup(250.0, "prepared", bowl));
    scan(&admin, "8590000000022").await;
    let made = admin.post("/api/foods", own("Polévka v prášku")).await.ok();
    let found = scan(&admin, "8590000000022").await;
    assert_eq!(found["amount"]["from"], "usual");
    let mut renamed = own("Polévka hotová");
    renamed["revision"] = made["revision"].clone();
    let path = format!("/api/foods/{}", made["id"]);
    admin.put(&path, renamed).await.ok();
    let found = scan(&admin, "8590000000022").await;
    assert_eq!(found["amount"]["from"], "serving");
}

#[tokio::test]
async fn fat_that_vanished_from_a_known_product_is_doubted() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    world.products.set(YOGURT, yogurt());
    scan(&admin, YOGURT).await;
    grow_old(&world, 40);
    let light = product("Bílý jogurt", (150.0, "g"), [38.0, 4.1, 5.2, 0.0]);
    world.products.set(YOGURT, Say::Product(light));
    let found = scan(&admin, YOGURT).await;
    assert_eq!(found["product"]["doubts"][0]["code"], "fat_fell");
    let per_100 = &found["product"]["per_100"];
    assert_eq!(
        (&per_100["fat"], &per_100["fat_high"]),
        (&json!(0.0), &json!(3.0))
    );
    assert_eq!(judged(&admin, 100.0).await["verdict"]["level"], "careful");
    // Asked again a day later, not a month.
    let asked = world.products.questions().len();
    scan(&admin, YOGURT).await;
    assert_eq!(world.products.questions().len(), asked);
    grow_old(&world, 1);
    let found = scan(&admin, YOGURT).await;
    assert_eq!(world.products.questions().len(), asked + 1);
    assert_eq!(found["product"]["doubts"], json!([]));
    assert_eq!(found["product"]["per_100"]["fat_high"], 0.0);
    grow_old(&world, 1);
    scan(&admin, YOGURT).await;
    assert_eq!(world.products.questions().len(), asked + 1);
}

#[tokio::test]
async fn nonsense_does_not_stay_when_better_values_come() {
    let (world, admin) = World::new().await;
    // More fat than its energy allows, then somebody deletes it.
    let wrong = product("Bílý jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 62.5]);
    world.products.set(YOGURT, Say::Product(wrong));
    let found = scan(&admin, YOGURT).await;
    assert_eq!(found["product"]["doubts"][0]["code"], "energy");
    let mut without = product("Bílý jogurt", (150.0, "g"), [66.0, 4.1, 5.2, 3.0]);
    without["nutrition"]["aggregated_set"]["nutrients"]["fat"] = Value::Null;
    for (say, fat) in [(Say::Product(without), Value::Null), (yogurt(), json!(3.0))] {
        grow_old(&world, 40);
        world.products.set(YOGURT, say);
        let found = scan(&admin, YOGURT).await;
        assert_eq!(found["product"]["per_100"]["fat_high"], fat);
    }
}

#[tokio::test]
async fn the_category_explains_acid_and_fibre() {
    let (world, admin) = World::new().await;
    let vinegar = [21.0, 0.0, 0.6, 0.0];
    let beans = [96.0, 6.5, 13.0, 0.6];
    let many = |count: usize, last: &str| {
        let mut tags = vec!["en:groceries"; count];
        tags.push(last);
        json!(tags)
    };
    for (at, (values, tags, doubts)) in [
        (
            vinegar,
            json!(["en:condiments", "en:vinegars", "en:cider-vinegars"]),
            0,
        ),
        (vinegar, json!(["en:condiments"]), 1),
        (
            beans,
            json!(["en:legumes-and-their-products", "en:legumes", "en:pulses"]),
            0,
        ),
        (beans, json!(["en:canned-foods"]), 1),
        // Only so many are read.
        (beans, many(199, "en:legumes"), 0),
        (beans, many(200, "en:legumes"), 1),
    ]
    .into_iter()
    .enumerate()
    {
        let codes = [
            YOGURT,
            "8590000000022",
            "4006381333931",
            "96385074",
            "20000011",
            "0036000291452",
        ];
        let mut food = product("Jídlo", (400.0, "g"), values);
        food["categories_tags"] = tags;
        world.products.set(codes[at], Say::Product(food));
        let found = scan(&admin, codes[at]).await;
        let shown = found["product"]["doubts"].as_array().map(Vec::len);
        assert_eq!(shown, Some(doubts), "{at}: {found}");
    }
}

#[tokio::test]
async fn energy_in_kj_is_no_fat() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let label = |values: [f64; 4], kj: Value| {
        let mut milk = product("Mléko", (1000.0, "ml"), values);
        milk["nutrition"]["aggregated_set"]["nutrients"]["energy-kj"] = kj;
        Say::Product(milk)
    };
    let milk = [197.0, 3.4, 4.8, 1.5];
    let typed = json!({ "value": 197, "unit": "kJ", "source": "packaging" });
    world.products.set(YOGURT, label(milk, typed));
    scan(&admin, YOGURT).await;
    let found = judged(&admin, 200.0).await;
    assert_eq!(
        (&found["item"]["kcal"], &found["item"]["fat_high"]),
        (&json!(94.0), &json!(3.0))
    );
    assert_eq!(found["product"]["doubts"][0]["code"], "kj_as_kcal");
    assert_eq!(found["verdict"]["level"], "careful");
    // They computed it from the nutrients, so it proves nothing.
    let computed = json!({ "value": 197.1, "unit": "kJ", "source": "packaging", "modifier": "~" });
    let puree = [293.0, 0.5, 17.0, 0.0];
    for (code, values, missing) in [
        ("8590000000022", milk, json!(["kcal"])),
        ("4006381333931", puree, json!(["kcal", "fat"])),
    ] {
        world.products.set(code, label(values, computed.clone()));
        let found = scan(&admin, code).await;
        assert_eq!(found["product"]["missing"], missing);
        assert_eq!(found["product"]["doubts"][0]["code"], "unclear_energy");
        assert_eq!(
            (&found["item"], &found["verdict"]),
            (&Value::Null, &Value::Null)
        );
    }
}

#[tokio::test]
async fn beer_has_no_fat() {
    let (world, admin) = World::new().await;
    admin.start_diet().await;
    let mut beer = product("Světlý ležák", (500.0, "ml"), [43.0, 0.5, 3.6, 0.0]);
    beer["categories_tags"] = json!(["en:beverages", "en:alcoholic-beverages"]);
    world.products.set(YOGURT, Say::Product(beer));
    scan(&admin, YOGURT).await;
    let (asked, _) = &world.products.questions()[0];
    assert!(
        asked
            .query()
            .is_some_and(|query| query.contains("categories_tags"))
    );
    let found = judged(&admin, 500.0).await;
    assert_eq!(found["product"]["doubts"], json!([]));
    assert_eq!(
        (&found["item"]["fat_high"], &found["verdict"]["level"]),
        (&json!(0.0), &json!("ok"))
    );
    // As much as a liqueur: beer cannot have so much alcohol, so it is in kJ.
    // Nor can wine, but a liqueur may.
    for (code, tag, kcal, shown) in [
        ("8590000000022", "en:beers", 180.0, 43.0),
        ("4006381333931", "en:wines", 340.0, 81.0),
        ("96385074", "en:liqueurs", 340.0, 340.0),
    ] {
        let mut drink = product("Pití", (500.0, "ml"), [kcal, 0.5, 3.6, 0.0]);
        drink["categories_tags"] = json!(["en:alcoholic-beverages", tag]);
        world.products.set(code, Say::Product(drink));
        let found = scan(&admin, code).await;
        let per_100 = &found["product"]["per_100"];
        assert_eq!(
            (&per_100["kcal"], &per_100["fat_high"]),
            (&json!(shown), &json!(0.0)),
            "{tag}"
        );
    }
}

#[tokio::test]
async fn an_own_food_is_judged_by_its_upper_estimate() {
    let (_world, admin) = World::new().await;
    admin.start_diet().await;
    let mut own = food("Domácí sýr", 5.0, &[YOGURT]);
    own["per_100"]["fat_high"] = json!(20.0);
    own["per_100"]["kcal"] = json!(200);
    admin.post("/api/foods", own).await.ok();
    let found = judged(&admin, 100.0).await;
    assert_eq!(found["product"]["per_100"]["fat_high"], 20.0);
    assert_eq!(
        (&found["most"], &found["item"]["fat_high"]),
        (&json!(75.0), &json!(20.0))
    );
    assert_eq!(found["verdict"]["causes"], json!(["meal"]));
}
