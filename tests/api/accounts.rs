use axum::body::Body;
use axum::http::Request;
use serde_json::{Value, json};

use crate::world::{PASSWORD, World};

fn code_form(code: &str, name: &str) -> Value {
    json!({ "code": code, "name": name, "password": PASSWORD })
}

#[tokio::test]
async fn the_code_from_the_log_makes_one_administrator() {
    let mut world = World::empty(|_| {}).await;
    let old = world.setup_code.clone().expect("a code");
    world.restart().await;
    let code = world.setup_code.clone().expect("a code");
    assert_ne!(old, code, "every start has its own code");
    let visitor = world.visitor();
    assert_eq!(visitor.get("/api/session").await.ok()["state"], "setup");
    assert_eq!(
        visitor
            .post("/api/setup", code_form(&old, "eva"))
            .await
            .status,
        422
    );
    // Two at once with the right code: exactly one account comes of it.
    let (one, two) = tokio::join!(
        visitor.post("/api/setup", code_form(&code, "eva")),
        visitor.post("/api/setup", code_form(&code, "jan")),
    );
    let mut statuses = [one.status, two.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [204, 409]);
    let admin = visitor.logged_in(if one.status == 204 { &one } else { &two });
    assert_eq!(
        admin.get("/api/users").await.ok().as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(
        admin
            .post("/api/setup", code_form(&code, "petr"))
            .await
            .status,
        409
    );
    world.restart().await;
    assert_eq!(world.setup_code, None);
}

#[tokio::test]
async fn guessing_the_code_is_slowed_down() {
    let world = World::empty(|_| {}).await;
    let visitor = world.visitor();
    for _ in 0..5 {
        assert_eq!(
            visitor
                .post("/api/setup", code_form("x", "eva"))
                .await
                .status,
            422
        );
    }
    assert_eq!(
        visitor
            .post("/api/setup", code_form("x", "eva"))
            .await
            .status,
        429
    );
}

#[tokio::test]
async fn logs_in_and_out() {
    let (world, admin) = World::new().await;
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["state"], "in");
    assert_eq!(session["user"]["role"], "admin");
    assert_eq!(
        session["analyses"],
        json!({ "available": true, "limit": 30, "spent": 0 })
    );
    // Neither names nor their case tell which accounts exist.
    let unknown = world.log_in("nikdo", PASSWORD).await;
    let wrong = world.log_in("SPRAVA", "jine heslo").await;
    assert_eq!((unknown.status, &unknown.text), (422, &wrong.text));
    assert_eq!(world.log_in(" Sprava ", PASSWORD).await.status, 204);

    let answer = admin.post("/api/logout", Value::Null).await;
    assert_eq!(answer.headers["clear-site-data"], "\"cache\"");
    assert_eq!(admin.get("/api/profile").await.status, 401);
    assert_eq!(
        admin.get("/api/session").await.ok(),
        json!({ "state": "login" })
    );
}

#[tokio::test]
async fn guessing_stops_strangers_but_not_a_known_device() {
    let (world, admin) = World::new().await;
    // At once, so that nothing is saved by not waiting for an answer.
    let guesses = (0..8).map(|_| {
        let visitor = world.visitor();
        tokio::spawn(async move { visitor.log_in("sprava", "hadam heslo").await.status })
    });
    let mut statuses = Vec::new();
    for guess in guesses.collect::<Vec<_>>() {
        statuses.push(guess.await.expect("an answer"));
    }
    assert_eq!(statuses.iter().filter(|status| **status == 422).count(), 5);
    assert_eq!(world.log_in("sprava", PASSWORD).await.status, 429);
    assert_eq!(admin.log_in("sprava", PASSWORD).await.status, 204);
}

#[tokio::test]
async fn only_an_administrator_manages_accounts() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "Eva").await;
    for answer in [
        eva.get("/api/users").await,
        eva.post(
            "/api/users",
            json!({ "name": "x", "password": PASSWORD, "role": "admin" }),
        )
        .await,
        eva.put(
            "/api/users/1",
            json!({ "revision": 1, "role": "user", "blocked": true }),
        )
        .await,
        eva.put("/api/users/1/password", json!({ "password": PASSWORD }))
            .await,
    ] {
        assert_eq!(answer.status, 403, "{}", answer.text);
    }
    let again = json!({ "name": "EVA", "password": PASSWORD, "role": "user" });
    assert_eq!(admin.post("/api/users", again).await.status, 409);
    let short = json!({ "name": "jan", "password": "kratke1", "role": "user" });
    assert_eq!(admin.post("/api/users", short).await.status, 422);
    let list = admin.get("/api/users").await.text;
    assert!(!list.contains("argon2"), "{list}");
}

#[tokio::test]
async fn blocking_and_new_passwords_log_out() {
    let (world, admin) = World::new().await;
    let eva = world.user(&admin, "eva").await;
    let phone = world
        .visitor()
        .logged_in(&world.log_in("eva", PASSWORD).await);
    // The own change keeps this device only.
    let wrong = json!({ "old": "neni to ono", "new": "nove heslo 1" });
    assert_eq!(eva.put("/api/password", wrong).await.status, 422);
    let change = json!({ "old": PASSWORD, "new": "nove heslo 1" });
    assert_eq!(eva.put("/api/password", change).await.status, 204);
    assert_eq!(eva.get("/api/profile").await.status, 200);
    assert_eq!(phone.get("/api/profile").await.status, 401);
    // A reset by the administrator keeps none.
    let proof = json!({ "password": PASSWORD });
    let reset = json!({ "password": "od spravce 1", "proof": proof });
    assert_eq!(admin.put("/api/users/2/password", reset).await.status, 204);
    assert_eq!(eva.get("/api/profile").await.status, 401);
    let eva = eva.logged_in(&world.log_in("eva", "od spravce 1").await);
    assert_eq!(eva.get("/api/profile").await.status, 200);

    let block = json!({ "revision": 1, "role": "user", "blocked": true });
    admin.put("/api/users/2", block.clone()).await.ok();
    assert_eq!(eva.get("/api/profile").await.status, 401);
    let refused = world.log_in("eva", "od spravce 1").await;
    assert!(
        refused.message().contains("zablokovaný"),
        "{}",
        refused.text
    );
    assert_eq!(admin.put("/api/users/2", block).await.status, 409);
    let unblock = json!({ "revision": 2, "role": "user", "blocked": false });
    admin.put("/api/users/2", unblock).await.ok();
    assert_eq!(world.log_in("eva", "od spravce 1").await.status, 204);
}

#[tokio::test]
async fn an_active_administrator_always_remains() {
    let (_world, admin) = World::new().await;
    let last = json!({ "revision": 1, "role": "user", "blocked": false });
    assert_eq!(admin.put("/api/users/1", last).await.status, 422);
    let proof = json!({ "password": PASSWORD });
    let second = json!({ "name": "druha", "password": PASSWORD, "role": "admin", "proof": proof });
    admin.post("/api/users", second).await.ok();
    // Both go at the same time, each while the other one is still there.
    let block = json!({ "revision": 1, "role": "admin", "blocked": true });
    let demote = json!({ "revision": 1, "role": "user", "blocked": false });
    let (one, two) = tokio::join!(
        admin.put("/api/users/2", block),
        admin.put("/api/users/1", demote),
    );
    let mut statuses = [one.status, two.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 422]);
}

#[tokio::test]
async fn a_forgotten_password_is_reset_on_the_server() {
    let (world, admin) = World::new().await;
    assert!(food::reset_password(world.database(), "nikdo").is_err());
    assert!(food::reset_password(&world.database().with_extension("x"), "sprava").is_err());
    let password = food::reset_password(world.database(), "Sprava").expect("a password");
    assert_eq!(admin.get("/api/profile").await.status, 401);
    assert_eq!(world.log_in("sprava", &password).await.status, 204);
}

#[tokio::test]
async fn foreign_hosts_and_pages_are_refused() {
    let world = World::empty(|config| {
        config.public_hosts = vec!["food.example.com".to_owned()];
    })
    .await;
    let request = |method: &str, host: &str, origin: &str| {
        Request::builder()
            .method(method)
            .uri("/api/session")
            .header("host", host)
            .header("origin", origin)
            .body(Body::empty())
            .expect("a request")
    };
    let visitor = world.visitor();
    let good = visitor
        .send(request(
            "GET",
            "food.example.com",
            "https://food.example.com",
        ))
        .await;
    assert_eq!(good.status, 200);
    assert!(
        good.headers["content-security-policy"]
            .to_str()
            .is_ok_and(|csp| csp.contains("'none'"))
    );
    let host = visitor
        .send(request(
            "GET",
            "evil.example.com",
            "https://food.example.com",
        ))
        .await;
    assert_eq!(host.status, 421);
    let origin = visitor
        .send(request(
            "POST",
            "food.example.com",
            "https://evil.example.com",
        ))
        .await;
    assert_eq!(origin.status, 403);
}

#[tokio::test]
async fn only_this_host_can_set_the_cookie_of_a_session() {
    let host = "food.example.com";
    let world = World::empty(|config| config.public_hosts = vec![host.to_owned()]).await;
    let request = |method: &str, path: &str, cookies: &str, body: String| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("host", host)
            .header("cookie", cookies)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("a request")
    };
    let visitor = world.visitor();
    let form = json!({ "code": world.setup_code, "name": "sprava", "password": PASSWORD });
    let made = visitor
        .send(request("POST", "/api/setup", "", form.to_string()))
        .await;
    assert_eq!(made.status, 204, "{}", made.text);
    let set: Vec<_> = made.headers.get_all("set-cookie").iter().collect();
    let set: Vec<_> = set.iter().filter_map(|value| value.to_str().ok()).collect();
    let session = set[0];
    assert!(session.starts_with("__Host-food_session="), "{session}");
    assert!(session.contains("; Path=/; "), "{session}");
    assert!(session.ends_with("; Secure"), "{session}");
    assert!(!session.contains("Domain"), "{session}");
    // The one of an older version is cleared.
    let old = set
        .iter()
        .find(|cookie| cookie.starts_with("food_session=;"));
    assert!(
        old.is_some_and(|cookie| cookie.contains("; Path=/; ") && cookie.contains("Max-Age=0"))
    );

    let state = async |cookies: String| {
        let asked = request("GET", "/api/session", &cookies, String::new());
        visitor.send(asked).await.ok()["state"].clone()
    };
    let pair = session.split(';').next().expect("a cookie");
    let token = pair.split_once('=').expect("a value").1;
    // What a neighbouring subdomain could set comes first and changes nothing.
    assert_eq!(state(format!("food_session=theirs; {pair}")).await, "in");
    assert_eq!(state(format!("food_session={token}")).await, "login");

    let left = visitor
        .send(request("POST", "/api/logout", pair, String::new()))
        .await;
    let gone = left.headers["set-cookie"].to_str().expect("a cookie");
    assert!(gone.starts_with("__Host-food_session=;"), "{gone}");
    assert_eq!(state(pair.to_owned()).await, "login");
}

#[tokio::test]
async fn one_app_is_served_under_several_hosts() {
    const HOSTS: [&str; 2] = ["food.example.com", "food.example.com:8444"];
    let world = World::empty(|config| {
        config.public_hosts = HOSTS.map(str::to_owned).to_vec();
    })
    .await;
    let visitor = world.visitor();
    let send = async |method: &str, host: &str, origin: &str| {
        let request = Request::builder()
            .method(method)
            .uri(if method == "GET" {
                "/api/session"
            } else {
                "/api/login"
            })
            .header("host", host)
            .header("origin", origin)
            .header("content-type", "application/json")
            .body(Body::from(r#"{"name":"nikdo","password":"nejake heslo"}"#))
            .expect("a request");
        visitor.send(request).await.status
    };
    for host in HOSTS {
        let own = format!("https://{host}");
        assert_eq!(send("GET", host, &own).await, 200, "{host}");
        // Past the checks: only the name and the password are wrong.
        assert_eq!(send("POST", host, &own).await, 422, "{host}");
    }
    for host in ["evil.example.com", "food.example.com:8443", ""] {
        let own = format!("https://{host}");
        assert_eq!(send("GET", host, &own).await, 421, "{host}");
        assert_eq!(send("POST", host, &own).await, 421, "{host}");
    }
    // Known to the app, but not where the request goes.
    let [first, second] = HOSTS;
    for (host, other) in [(first, second), (second, first)] {
        let origin = format!("https://{other}");
        assert_eq!(send("POST", host, &origin).await, 403, "{host}");
    }
}

#[tokio::test]
async fn a_device_that_changed_its_password_stays_known() {
    let (world, admin) = World::new().await;
    let new = "jine zkusebni heslo";
    let own = json!({ "old": PASSWORD, "new": new });
    let changed = admin.put("/api/password", own).await;
    assert_eq!(changed.status, 204, "{}", changed.text);
    let device = world.visitor().logged_in(&changed);
    let again = json!({ "old": new, "new": new });
    let newer = admin.put("/api/password", again).await;
    let newer = world.visitor().logged_in(&newer);
    assert_eq!(admin.get("/api/session").await.ok()["state"], "in");
    for _ in 0..6 {
        world.log_in("sprava", "hadam heslo").await;
    }
    assert_eq!(world.log_in("sprava", new).await.status, 429);
    assert_eq!(newer.log_in("sprava", new).await.status, 204);
    // Every change makes other devices unknown.
    assert_eq!(device.log_in("sprava", new).await.status, 429);

    let eva = json!({ "name": "eva", "password": PASSWORD, "role": "user" });
    admin.post("/api/users", eva).await.ok();
    let reset = json!({ "password": new, "proof": { "password": new } });
    let other = admin.put("/api/users/2/password", reset).await;
    assert_eq!(other.status, 204, "{}", other.text);
    assert_eq!(other.headers.get("set-cookie"), None);
}
