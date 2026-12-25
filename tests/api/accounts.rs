use axum::body::Body;
use axum::http::Request;
use rusqlite::Connection;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::world::{Answer, PASSWORD, World};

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

/// What a player asks first. There does not have to be a video, but the session
/// and the server have to agree about it.
#[tokio::test]
async fn a_running_server_sends_the_video_that_the_session_speaks_of() {
    let (world, admin) = World::new().await;
    let session = admin.get("/api/session").await.ok();
    let address = world.listen(food::server::Limits::default()).await;
    let mut stream = TcpStream::connect(address).await.expect("connected");
    let asked = "GET /video/napoveda.mp4 HTTP/1.1\r\nHost: test\r\nRange: bytes=0-1\r\nConnection: close\r\n\r\n";
    stream.write_all(asked.as_bytes()).await.expect("sent");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.expect("an answer");
    let text = String::from_utf8_lossy(&answer).to_lowercase();
    assert!(text.contains("media-src 'self'"), "{text}");
    match session["help_video"]["bytes"].as_u64() {
        None => assert!(text.starts_with("http/1.1 404"), "{text}"),
        Some(size) => {
            assert!(text.starts_with("http/1.1 206"), "{text}");
            assert!(text.contains("content-type: video/mp4"), "{text}");
            let piece = format!("content-range: bytes 0-1/{size}\r\n");
            assert!(text.contains(&piece), "{text}");
            assert!(answer.ends_with(b"\r\n\r\n\0\0"), "{text}");
        }
    }
}

#[tokio::test]
async fn logs_in_and_out() {
    let (world, admin) = World::new().await;
    let session = admin.get("/api/session").await.ok();
    assert_eq!(session["state"], "in");
    assert_eq!(session["user"]["role"], "admin");
    assert_eq!(
        session["analyses"],
        json!({
            "available": true, "limit": 30, "spent": 0,
            "thorough": { "meal": "model", "label": "model", "dishes": "model", "recipe": "model" },
            "costs": { "meal": 600, "label": 600, "dishes": 600, "recipe": 600, "precise": 11_000 }
        })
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
    let common = json!({ "name": "jan", "password": "Heslo1234567", "role": "user" });
    assert_eq!(admin.post("/api/users", common).await.status, 422);
    let same = json!({ "name": "Jan Novák", "password": "jan novak 1970", "role": "user" });
    assert_eq!(admin.post("/api/users", same).await.status, 422);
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
    let wrong = json!({ "old": "neni to ono", "new": "modra lampa 1" });
    assert_eq!(eva.put("/api/password", wrong).await.status, 422);
    let change = json!({ "old": PASSWORD, "new": "modra lampa 1" });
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
    let block = json!({ "revision": 1, "role": "admin", "blocked": true, "proof": proof });
    let demote = json!({ "revision": 1, "role": "user", "blocked": false, "proof": proof });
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
    assert!(food::reset_password(world.database(), "nikdo", false).is_err());
    assert!(food::reset_password(&world.database().with_extension("x"), "sprava", false).is_err());
    let (password, _) =
        food::reset_password(world.database(), "Sprava", false).expect("a password");
    assert_eq!(admin.get("/api/profile").await.status, 401);
    assert_eq!(world.log_in("sprava", &password).await.status, 204);
}

#[tokio::test]
async fn new_passwords_are_long_and_old_ones_go_on() {
    let (world, admin) = World::new().await;
    world.user(&admin, "eva").await;
    let short = "heslo123";
    let refused = |answer: Answer| {
        assert_eq!(answer.status, 422, "{}", answer.text);
        assert!(!answer.message().is_empty());
    };
    for bad in [short, "jen 11 znak", "heslo1234567", "eva123456789"] {
        let change = json!({ "password": bad });
        refused(admin.put("/api/users/2/password", change).await);
        let new = json!({ "name": "Eva 2", "password": bad, "role": "user" });
        refused(admin.post("/api/users", new).await);
    }
    let own = json!({ "old": PASSWORD, "new": "sprava123456" });
    refused(admin.put("/api/password", own).await);
    // One of an older version, made when 8 characters were enough.
    let database = Connection::open(world.database()).expect("the database");
    let hash = "$argon2id$v=19$m=19456,t=2,p=1$9mo5h1wgt63w1yX9AkOtVQ$dNsuZ0k1Wm3Ka/ajnyFA8jPMhQj5Sbt9HyWmCDqgkJM";
    let stored = "UPDATE user SET password = ?1 WHERE id = 2";
    assert_eq!(database.execute(stored, [hash]), Ok(1));
    let answer = world.log_in("eva", short).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
    let eva = world.visitor().logged_in(&answer);
    let change = json!({ "old": short, "new": "modrá lampa svítí" });
    assert_eq!(eva.put("/api/password", change).await.status, 204);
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
            .is_ok_and(|csp| csp.contains("'none'") && csp.contains("media-src 'self'"))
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
    // Somebody on the way could make a page of the same name without TLS.
    let plain = request("POST", "food.example.com", "http://food.example.com");
    assert_eq!(visitor.send(plain).await.status, 403);
}

#[tokio::test]
async fn a_home_without_a_public_host_works_over_plain_http() {
    let (_world, admin) = World::new().await;
    for (origin, status) in [
        ("http://192.168.1.5:8080", 204),
        ("https://192.168.1.5:8080", 204),
        ("http://192.168.1.6:8080", 403),
        ("null", 403),
    ] {
        let mut request = admin.bare("DELETE", "/api/keys/never-used-1");
        let headers = request.headers_mut();
        headers.insert("host", "192.168.1.5:8080".parse().expect("a host"));
        headers.insert("origin", origin.parse().expect("an origin"));
        assert_eq!(admin.send(request).await.status, status, "{origin}");
    }
}

#[tokio::test]
async fn no_cache_keeps_data() {
    let (world, admin) = World::new().await;
    let photo = crate::world::jpeg("", 100);
    let meta = json!({ "key": "photo-0001", "note": "" });
    let sent = admin.upload("/api/entries/analyse", &meta, Some((&photo, &photo)));
    let shown = sent.await.ok()["analysis"]["photo"].clone();
    let version = shown["version"].as_str().expect("a version");
    let small = format!("/api/photos/{}/small/{version}", shown["id"]);
    let day = "from=2026-03-01&to=2026-03-01";
    for (path, kept) in [
        ("/api/session", "private, no-store"),
        ("/api/profile", "private, no-store"),
        ("/api/days/2026-03-01", "private, no-store"),
        (&format!("/api/export/csv?{day}"), "private, no-store"),
        ("/api/entries/999", "private, no-store"),
        ("/api/nothing", "private, no-store"),
        // Its address changes with it, and logging out clears it.
        (&small, "private, max-age=2592000, immutable"),
        ("/", "no-cache"),
        ("/sw.js", "no-cache"),
    ] {
        let answer = admin.get(path).await;
        assert_eq!(answer.headers["cache-control"], kept, "{path}");
    }
    let stranger = world.visitor().get("/api/profile").await;
    assert_eq!(stranger.status, 401);
    assert_eq!(stranger.headers["cache-control"], "private, no-store");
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
