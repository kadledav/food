//! Which model works for an account, and who may choose it.

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{User, World, jpeg};

const HAIKU: (&str, &str) = ("claude-haiku-5-5", "medium");
const SONNET: (&str, &str) = ("claude-sonnet-5-6", "low");

fn worker(model: &str, effort: &str) -> Value {
    json!({ "model": model, "effort": effort })
}

/// Another one for each kind of work.
fn own() -> Value {
    json!({
        "preset": "own",
        "meal": worker("claude-haiku-5-5", "high"),
        "label": worker("claude-haiku-5-5", "low"),
        "dishes": worker("claude-sonnet-5-6", "medium"),
        "recipe": worker("claude-opus-5-6", "low"),
        "precise": worker("claude-opus-5-6", "high"),
    })
}

async fn revision(admin: &User, id: i64) -> Value {
    let users = admin.get("/api/users").await.ok();
    let mut accounts = users.as_array().expect("accounts").iter();
    let account = accounts.find(|account| account["id"] == id);
    account.expect("the account")["revision"].clone()
}

async fn choose(admin: &User, id: i64, setting: Value) -> crate::world::Answer {
    let change = json!({ "revision": revision(admin, id).await, "setting": setting });
    admin.put(&format!("/api/users/{id}/models"), change).await
}

/// One request of each kind, and what was sent for them.
async fn sent(world: &World, user: &User, key: &str) -> Vec<Value> {
    let before = world.fake.requests().len();
    let entry = user.eat(&format!("{key}-meal"), "polévka").await;
    let entry = user.finished("entries", &entry["id"]).await;
    let query = user.ask(&format!("{key}-menu"), "menu").await;
    user.finished("queries", &query["id"]).await;
    let photo = jpeg("", 100);
    let label = json!({ "key": format!("{key}-label"), "reads": "label" });
    let label = user.upload("/api/queries", &label, Some((&photo, &photo)));
    let label = label.await.ok();
    user.finished("queries", &label["id"]).await;
    let recipe = json!({ "key": format!("{key}-recipe"), "note": "300 g rýže" });
    let draft = user.upload("/api/drafts", &recipe, None).await.ok();
    user.finished("drafts", &draft["id"]).await;
    let again = json!({ "revision": entry["revision"], "precise": true });
    let path = format!("/api/entries/{}/analyse", entry["id"]);
    user.post(&path, again).await.ok();
    user.finished("entries", &entry["id"]).await;
    let requests = world.fake.requests().into_iter().skip(before);
    requests.map(|(_, request)| request).collect()
}

fn workers(requests: &[Value]) -> Vec<(&str, &str)> {
    requests
        .iter()
        .map(|request| {
            let model = request["model"].as_str().expect("a model");
            let effort = request["output_config"]["effort"].as_str();
            (model, effort.expect("an effort"))
        })
        .collect()
}

#[tokio::test]
async fn each_preset_sends_its_models() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    // The default is what always was, and the others change nothing for it.
    choose(&admin, 1, json!({ "preset": "cheapest" }))
        .await
        .ok();
    let requests = sent(&world, &eva, "preset-default").await;
    assert_eq!(workers(&requests), [HAIKU, HAIKU, HAIKU, HAIKU, SONNET]);

    choose(&admin, 2, json!({ "preset": "cheapest" }))
        .await
        .ok();
    let requests = sent(&world, &eva, "preset-cheapest").await;
    assert_eq!(workers(&requests), [HAIKU; 5]);

    choose(&admin, 2, own()).await.ok();
    let requests = sent(&world, &eva, "preset-own").await;
    assert_eq!(
        workers(&requests),
        [
            ("claude-haiku-5-5", "high"),
            ("claude-sonnet-5-6", "medium"),
            ("claude-haiku-5-5", "low"),
            ("claude-opus-5-6", "low"),
            ("claude-opus-5-6", "high"),
        ]
    );
    // There is room for the thinking, and only a Haiku goes without a fallback.
    let limits: Vec<_> = requests.iter().map(|one| &one["max_tokens"]).collect();
    assert_eq!(limits, [16_000, 16_000, 8_000, 16_000, 16_000]);
    let falls: Vec<_> = requests
        .iter()
        .map(|one| one.get("fallbacks").is_some())
        .collect();
    assert_eq!(falls, [false, true, false, true, true]);

    choose(&admin, 2, json!({ "preset": "cheap" })).await.ok();
    let requests = sent(&world, &eva, "preset-again").await;
    assert_eq!(workers(&requests), [HAIKU, HAIKU, HAIKU, HAIKU, SONNET]);
    assert_eq!(requests[0]["max_tokens"], 8_000);
}

#[tokio::test]
async fn a_change_holds_for_the_next_request() {
    let (world, admin) = World::new().await;
    world.fake.close();
    // Two are with the model, the third one waits.
    for n in 0..3 {
        admin.eat(&format!("next-meal-{n}"), "polévka").await;
    }
    world.fake.received(2).await;
    let mut setting = own();
    setting["meal"] = worker("claude-opus-5-6", "low");
    choose(&admin, 1, setting).await.ok();
    world.fake.open();
    world.fake.received(3).await;
    let requests: Vec<_> = world.fake.requests().into_iter().map(|one| one.1).collect();
    assert_eq!(
        workers(&requests),
        [HAIKU, HAIKU, ("claude-opus-5-6", "low")]
    );
}

#[tokio::test]
async fn only_what_is_offered_can_be_chosen() {
    let (_world, admin) = World::new().await;
    let with = |part: &str, worker: Value| {
        let mut setting = own();
        setting[part] = worker;
        setting
    };
    let mut half = own();
    half.as_object_mut().expect("a setting").remove("recipe");
    for wrong in [
        with("meal", worker("claude-new-9", "low")),
        with("precise", worker("claude-haiku-4-5", "low")),
        // It has a price, but is not meant for this.
        with("precise", worker("claude-fable-5-2", "low")),
        with("label", worker("", "low")),
        with("dishes", worker("claude-haiku-5-5", "max")),
        half,
        json!({ "preset": "dear" }),
        json!({}),
        Value::Null,
    ] {
        let refused = choose(&admin, 1, wrong.clone()).await;
        assert!((400..500).contains(&refused.status), "{wrong}");
    }
    let choice = admin.get("/api/users/1/models").await.ok();
    assert_eq!(choice["setting"], json!({ "preset": "cheap" }));
    assert_eq!(choice["revision"], revision(&admin, 1).await);
    // Everything that is offered can be.
    for offered in choice["models"].as_array().expect("models") {
        for effort in choice["efforts"].as_array().expect("efforts") {
            let cost = &offered["costs"][effort.as_str().expect("a name")];
            assert!(cost.as_i64().expect("a price") > 0);
            let worker = json!({ "model": offered["model"], "effort": effort });
            choose(&admin, 1, with("meal", worker)).await.ok();
        }
    }
    let old = json!({ "revision": 1, "setting": own() });
    assert_eq!(admin.put("/api/users/1/models", old).await.status, 409);
    let nobody = json!({ "revision": 1, "setting": own() });
    assert_eq!(admin.put("/api/users/9/models", nobody).await.status, 404);
    assert_eq!(admin.get("/api/users/9/models").await.status, 404);
}

#[tokio::test]
async fn an_ordinary_user_sees_only_the_name_of_it() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    assert_eq!(eva.get("/api/usage").await.ok()["preset"], "cheap");
    let change = json!({ "revision": revision(&admin, 2).await, "setting": own() });
    for path in ["/api/users/1/models", "/api/users/2/models"] {
        assert_eq!(eva.get(path).await.status, 403);
        assert_eq!(eva.put(path, change.clone()).await.status, 403);
        assert_eq!(world.visitor().get(path).await.status, 401);
    }
    admin.put("/api/users/2/models", change).await.ok();
    assert_eq!(eva.get("/api/usage").await.ok()["preset"], "own");
    assert_eq!(admin.get("/api/usage").await.ok()["preset"], "cheap");
    for path in ["/api/usage", "/api/session"] {
        let told = eva.get(path).await.ok().to_string();
        assert!(!told.contains("claude"), "{told}");
    }
}

/// The page may promise a more thorough analysis only where there is one.
#[tokio::test]
async fn it_is_told_where_another_try_is_more_thorough() {
    let (mut world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let told =
        async |user: &User| user.get("/api/session").await.ok()["analyses"]["thorough"].clone();
    let all = json!({ "meal": "model", "label": "model", "dishes": "model", "recipe": "model" });
    assert_eq!(told(&eva).await, all);
    choose(&admin, 2, json!({ "preset": "cheapest" }))
        .await
        .ok();
    assert_eq!(told(&eva).await, json!({}));
    let mut setting = own();
    setting["precise"] = setting["dishes"].clone();
    choose(&admin, 2, setting).await.ok();
    assert_eq!(
        told(&eva).await,
        json!({ "meal": "model", "label": "model" })
    );
    // What it costs is that of the models of this account.
    let analyses = eva.get("/api/session").await.ok()["analyses"].clone();
    let known = admin.get("/api/users/2/models").await.ok();
    for work in ["meal", "label", "dishes", "recipe", "precise"] {
        let Value::Object(worker) = &known["setting"][work] else {
            panic!("{work}")
        };
        let mut models = known["models"].as_array().expect("models").iter();
        let offered = models.find(|one| one["model"] == worker["model"]);
        let costs = &offered.expect("the model")["costs"];
        let cost = &costs[worker["effort"].as_str().expect("a name")];
        assert_eq!(&analyses["costs"][work], cost, "{work}");
    }

    // The same model for both, and the precise one has less effort.
    let same = |config: &mut food::config::Config| {
        let analysis = config.analysis.as_mut().expect("a key");
        analysis.model.clone_from(&analysis.precise_model);
    };
    world.restart_with(same).await;
    assert_eq!(told(&world.again(&admin)).await, json!({}));
}

#[tokio::test]
async fn a_model_that_is_gone_leaves_the_default() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    choose(&admin, 2, own()).await.ok();
    assert_eq!(
        admin.get("/api/users/2/models").await.ok()["setting"],
        own()
    );
    let database = Connection::open(world.database()).expect("the database");
    let change = "UPDATE user SET models = replace(models, 'claude-opus-5-6', 'claude-opus-0')";
    database.execute(change, []).expect("an old setting");

    let requests = sent(&world, &eva, "gone-model").await;
    assert_eq!(workers(&requests), [HAIKU, HAIKU, HAIKU, HAIKU, SONNET]);
    let choice = admin.get("/api/users/2/models").await.ok();
    assert_eq!(
        (&choice["setting"], &choice["lost"]),
        (&json!({ "preset": "cheap" }), &json!(true))
    );
    let all = admin.get("/api/activity").await.ok();
    let accounts = all["accounts"].as_array().expect("accounts").iter();
    let lost: Vec<_> = accounts.map(|one| &one["lost_models"]).collect();
    assert_eq!(lost, [&json!(true), &json!(false)]);
    // Chosen anew it is all right again.
    choose(&admin, 2, json!({ "preset": "cheap" })).await.ok();
    assert_eq!(
        admin.get("/api/users/2/models").await.ok()["lost"],
        json!(false)
    );
}
