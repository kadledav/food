//! What only somebody who has just proved who they are may do: a phone left
//! open is not enough to take over an account.

use serde_json::{Value, json};

use crate::second_step::{code_of, time_passes, turn_on, wrong_code};
use crate::world::{PASSWORD, User, World};

/// Everything by which an administrator takes over an account or makes
/// another administrator; 2 is eva, 3 a blocked administrator.
fn dangerous() -> [(&'static str, &'static str, Value); 4] {
    [
        (
            "POST",
            "/api/users",
            json!({ "name": "cizi", "password": PASSWORD, "role": "admin" }),
        ),
        (
            "PUT",
            "/api/users/2",
            json!({ "revision": 1, "role": "admin", "blocked": false }),
        ),
        (
            "PUT",
            "/api/users/3",
            json!({ "revision": 2, "role": "admin", "blocked": false }),
        ),
        (
            "PUT",
            "/api/users/2/password",
            json!({ "password": "od spravce 1" }),
        ),
    ]
}

fn with(form: &Value, proof: Value) -> Value {
    let mut form = form.clone();
    form["proof"] = proof;
    form
}

#[tokio::test]
async fn a_phone_left_open_makes_no_administrator_and_no_password() {
    let (world, admin) = World::new().await;
    world.user(&admin, "eva").await;
    let own = json!({ "password": PASSWORD });
    let second = json!({ "name": "druha", "password": PASSWORD, "role": "admin" });
    admin
        .post("/api/users", with(&second, own.clone()))
        .await
        .ok();
    let block = json!({ "revision": 1, "role": "admin", "blocked": true });
    admin
        .put("/api/users/3", with(&block, own.clone()))
        .await
        .ok();
    let before = admin.get("/api/users").await.text;

    let send = async |method: &str, path: &str, form: Value| match method {
        "POST" => admin.post(path, form).await,
        _ => admin.put(path, form).await,
    };
    for (method, path, form) in dangerous() {
        // What a page of 0.6.0 sends: it shows the message.
        let bare = send(method, path, form.clone()).await;
        assert_eq!(
            (bare.status, &bare.json()["code"]),
            (422, &json!("proof_needed")),
            "{path}"
        );
        assert!(bare.message().contains("Načti stránku znovu"), "{path}");
        let wrong = with(&form, json!({ "password": "neni to ono" }));
        let wrong = send(method, path, wrong).await;
        assert_eq!(wrong.status, 422, "{path}");
        assert_eq!(wrong.message(), "Tvoje heslo nesouhlasí.", "{path}");
    }
    assert_eq!(admin.get("/api/users").await.text, before);
    assert_eq!(world.log_in("eva", PASSWORD).await.status, 204);

    // With the second step on a code as well.
    let (secret, _) = turn_on(&world, &admin).await;
    let before = admin.get("/api/users").await.text;
    for (method, path, form) in dangerous() {
        let half = send(method, path, with(&form, own.clone())).await;
        assert_eq!(half.json()["code"], "code_needed", "{path}");
    }
    let wrong = json!({ "password": PASSWORD, "code": wrong_code(&secret) });
    let (method, path, form) = &dangerous()[3];
    let guess = send(method, path, with(form, wrong)).await;
    assert_eq!(guess.json()["code"], "wrong_code");
    // Guesses wait, whatever they are for.
    let off = json!({ "password": PASSWORD, "code": code_of(&secret, 0) });
    let late = admin.post("/api/second-step/off", off).await;
    assert_eq!(late.status, 429, "{}", late.text);
    assert_eq!(admin.get("/api/users").await.text, before);
}

#[tokio::test]
async fn who_proves_it_may_and_what_fails_costs_no_code() {
    let (world, admin) = World::new().await;
    world.user(&admin, "eva").await;
    let (secret, _) = turn_on(&world, &admin).await;
    let both = json!({ "password": PASSWORD, "code": code_of(&secret, 0) });
    // Refused for something else, more often than anybody may guess.
    let taken = json!({ "name": "eva", "password": PASSWORD, "role": "admin" });
    for _ in 0..7 {
        let again = admin.post("/api/users", with(&taken, both.clone())).await;
        assert_eq!(again.status, 409, "{}", again.text);
    }
    let raise = json!({ "revision": 1, "role": "admin", "blocked": false });
    let raised = admin.put("/api/users/2", with(&raise, both.clone())).await;
    assert_eq!(raised.ok()["role"], "admin");
    // The code was good for one thing.
    let reset = json!({ "password": "od spravce 1" });
    let path = "/api/users/2/password";
    let used = admin.put(path, with(&reset, both.clone())).await;
    assert_eq!(used.json()["code"], "wrong_code");
    time_passes(&world);
    let done = admin.put(path, with(&reset, both)).await;
    assert_eq!(done.status, 204, "{}", done.text);
    assert_eq!(world.log_in("eva", "od spravce 1").await.status, 204);
    // What takes nobody's account over needs no proof.
    let user = json!({ "name": "petr", "password": PASSWORD, "role": "user" });
    admin.post("/api/users", user).await.ok();
}

#[tokio::test]
async fn the_own_password_changes_only_with_the_old_one() {
    let (world, admin) = World::new().await;
    let own = json!({ "password": "jine zkusebni heslo", "proof": { "password": PASSWORD } });
    let refused = admin.put("/api/users/1/password", own.clone()).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert!(refused.message().contains("Nastavení"), "{}", refused.text);
    assert_eq!(admin.put("/api/users/9/password", own).await.status, 404);
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 204);
}

#[tokio::test]
async fn a_phone_left_open_does_not_shut_an_administrator_out() {
    let (world, admin) = World::new().await;
    let own = json!({ "password": PASSWORD });
    let second = json!({ "name": "druha", "password": PASSWORD, "role": "admin" });
    let second = with(&second, own.clone());
    admin.post("/api/users", second).await.ok();
    let block = json!({ "revision": 1, "role": "admin", "blocked": true });
    let demote = json!({ "revision": 1, "role": "user", "blocked": false });
    // Oneself and the other one.
    for path in ["/api/users/1", "/api/users/2"] {
        for change in [&block, &demote] {
            let bare = admin.put(path, change.clone()).await;
            assert_eq!(bare.json()["code"], "proof_needed", "{path} {}", bare.text);
        }
    }
    let (secret, _) = turn_on(&world, &admin).await;
    let half = admin.put("/api/users/2", with(&demote, own.clone())).await;
    assert_eq!(half.json()["code"], "code_needed", "{}", half.text);
    let both = || json!({ "password": PASSWORD, "code": code_of(&secret, 0) });
    let done = admin.put("/api/users/1", with(&block, both())).await;
    assert_eq!(done.ok()["blocked"], true);
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 422);
}

#[tokio::test]
async fn an_ordinary_account_is_blocked_at_once() {
    let (world, admin) = World::new().await;
    world.user(&admin, "eva").await;
    for (revision, blocked) in [(1, true), (2, false)] {
        let change = json!({ "revision": revision, "role": "user", "blocked": blocked });
        let done = admin.put("/api/users/2", change).await;
        assert_eq!(done.ok()["blocked"], blocked);
    }
}

/// The administrator 1 loses the role, as when another one takes it away.
const NO_ROLE: &str = "UPDATE user SET role = 'user', revision = revision + 1 WHERE id = 1";
/// Every session of a blocked account is over.
const NO_SESSION: &str = "UPDATE user SET blocked = 1 WHERE id = 1";
const ALL_AGAIN: &str = "UPDATE user SET role = 'admin', blocked = 0, revision = 1 WHERE id = 1";

/// Sends each of `requests` as the administrator 1, who stops being one just
/// before it is done: nothing may change. `other` is an administrator too.
pub async fn come_too_late(
    world: &World,
    admin: &User,
    other: &User,
    requests: &[(&str, &str, Value)],
) {
    let database = || rusqlite::Connection::open(world.database()).expect("the database");
    let all = async || {
        let mut all = Vec::new();
        for path in ["/api/users", "/api/users/2/models", "/api/activity"] {
            all.push(other.get(path).await.text);
        }
        all
    };
    let before = all().await;
    for (method, path, form) in requests {
        for (end, status) in [(NO_ROLE, 403), (NO_SESSION, 401)] {
            let late = admin.overtaken((method, path), form, database(), end);
            let late = late.await;
            assert_eq!(late.status, status, "{method} {path} {form}: {}", late.text);
            database().execute_batch(ALL_AGAIN).expect("as before");
            assert_eq!(all().await, before, "{method} {path} {form}");
            // A proof that holds, so that the tries do not have to wait.
            let stale = json!({ "revision": 99, "role": "user", "blocked": false,
                "proof": { "password": PASSWORD } });
            assert_eq!(admin.put("/api/users/2", stale).await.status, 409);
        }
    }
}

#[tokio::test]
async fn who_is_no_administrator_any_more_changes_nothing() {
    let (world, admin) = World::new().await;
    world.user(&admin, "eva").await;
    let own = json!({ "password": PASSWORD });
    let second = json!({ "name": "druha", "password": PASSWORD, "role": "admin" });
    let second = admin.post("/api/users", with(&second, own.clone())).await;
    second.ok();
    let other = world.visitor();
    let other = world
        .visitor()
        .logged_in(&other.log_in("druha", PASSWORD).await);

    let change = |role: &str, blocked: bool, revision: i64| json!({ "revision": revision, "role": role, "blocked": blocked });
    let user = json!({ "name": "petr", "password": PASSWORD, "role": "user" });
    let admin_too = json!({ "name": "petr", "password": PASSWORD, "role": "admin" });
    let models = json!({ "revision": 1, "setting": { "preset": "cheapest" } });
    let requests = [
        ("POST", "/api/users", user.clone()),
        ("POST", "/api/users", with(&user, own.clone())),
        ("POST", "/api/users", with(&admin_too, own.clone())),
        // Itself again, and the revision is the one after the loss.
        (
            "PUT",
            "/api/users/1",
            with(&change("admin", false, 2), own.clone()),
        ),
        (
            "PUT",
            "/api/users/2",
            with(&change("admin", false, 1), own.clone()),
        ),
        ("PUT", "/api/users/2", change("user", true, 1)),
        (
            "PUT",
            "/api/users/2",
            with(&change("user", true, 1), own.clone()),
        ),
        (
            "PUT",
            "/api/users/3",
            with(&change("admin", true, 1), own.clone()),
        ),
        (
            "PUT",
            "/api/users/2/password",
            with(&json!({ "password": "od spravce 1" }), own.clone()),
        ),
        (
            "PUT",
            "/api/users/2/daily-analyses",
            json!({ "revision": 1, "limit": 3 }),
        ),
        ("PUT", "/api/users/2/models", models),
    ];
    come_too_late(&world, &admin, &other, &requests).await;
    assert_eq!(world.log_in("eva", PASSWORD).await.status, 204);

    // For their own account they need no role.
    let database = rusqlite::Connection::open(world.database()).expect("the database");
    let new = json!({ "old": PASSWORD, "new": "jine zkusebni heslo" });
    let changed = admin.overtaken(("PUT", "/api/password"), &new, database, NO_ROLE);
    let changed = changed.await;
    assert_eq!(changed.status, 204, "{}", changed.text);
}
