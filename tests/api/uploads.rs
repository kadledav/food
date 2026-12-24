//! Photos that come slowly or not at all, over real sockets.

use std::net::SocketAddr;
use std::time::Duration;

use food::server::Limits;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};

use crate::world::{PASSWORD, User, World, jpeg};

/// The same proportions as in the app, only shorter.
const UPLOAD: Duration = Duration::from_millis(3600);
const PAUSE: Duration = Duration::from_millis(1200);
const REQUEST: Duration = Duration::from_millis(1000);
const STALL: Duration = Duration::from_millis(300);

async fn start() -> (World, User, SocketAddr) {
    let (world, admin) = World::new().await;
    let limits = Limits {
        upload: UPLOAD,
        pause: PAUSE,
        request: REQUEST,
        stall: STALL,
        ..Limits::default()
    };
    let address = world.listen(limits).await;
    (world, admin, address)
}

/// An upload on its way.
struct Upload {
    stream: TcpStream,
    rest: Vec<u8>,
}

impl Upload {
    async fn start(address: SocketAddr, user: &User, key: &str) -> Self {
        Self::start_at(address, user, "/api/entries/analyse", key).await
    }

    async fn start_at(address: SocketAddr, user: &User, path: &str, key: &str) -> Self {
        let meta = json!({ "key": key }).to_string();
        let photo = jpeg("", 100);
        let request = format!(
            "POST {path}?meta={}&thumb={} HTTP/1.1\r\nHost: test\r\n\
             Connection: close\r\nCookie: {}\r\nContent-Length: {}\r\n\r\n",
            meta.len(),
            photo.len(),
            user.cookies,
            meta.len() + 2 * photo.len(),
        );
        let mut stream = TcpStream::connect(address).await.expect("connected");
        stream.write_all(request.as_bytes()).await.expect("sent");
        Self {
            stream,
            rest: [meta.as_bytes(), &photo, &photo].concat(),
        }
    }

    /// Sends the rest in this many parts with a pause before each.
    async fn send(&mut self, parts: usize, pause: Duration) {
        let rest = std::mem::take(&mut self.rest);
        for part in rest.chunks(rest.len().div_ceil(parts)) {
            sleep(pause).await;
            // An error shows as a missing answer.
            if self.stream.write_all(part).await.is_err() {
                return;
            }
        }
    }

    /// Was it received? A connection that ran out of time has no answer.
    async fn succeeded(self) -> bool {
        self.answer().await.starts_with("HTTP/1.1 200")
    }

    async fn answer(mut self) -> String {
        let mut answer = Vec::new();
        let end = timeout(UPLOAD * 3, self.stream.read_to_end(&mut answer)).await;
        assert!(end.is_ok(), "the connection stayed open");
        String::from_utf8_lossy(&answer).into_owned()
    }
}

#[tokio::test]
async fn a_slow_upload_has_time_when_nobody_waits() {
    let (_world, admin, address) = start().await;
    // Pauses longer than a stall, and longer in all than a request.
    let mut slow = Upload::start(address, &admin, "slow-00001").await;
    let begun = Instant::now();
    slow.send(3, STALL * 3).await;
    assert!(slow.succeeded().await);
    assert!(begun.elapsed() > REQUEST * 2);

    let silent = Upload::start(address, &admin, "slow-00002").await;
    let begun = Instant::now();
    assert!(!silent.succeeded().await);
    assert!((PAUSE..UPLOAD).contains(&begun.elapsed()));

    let mut endless = Upload::start(address, &admin, "slow-00003").await;
    let begun = Instant::now();
    endless.send(100, UPLOAD / 40).await;
    assert!(!endless.succeeded().await);
    assert!(begun.elapsed() >= UPLOAD);
}

#[tokio::test]
async fn one_user_cannot_fill_the_queue() {
    let (world, admin, address) = start().await;
    let eva = world.user(&admin, "eva").await;
    let mut held = Vec::new();
    for key in ["many-00001", "many-00002", "many-00003"] {
        held.push(Upload::start(address, &admin, key).await);
    }
    sleep(STALL / 3).await;
    let meta = json!({ "key": "many-00004", "note": "polévka" });
    let refused = admin.upload("/api/entries/analyse", &meta, None).await;
    assert_eq!(refused.status, 429);
    assert!(refused.message().contains("nejvýš 3 fotky"));
    // Somebody else waits for a place and gets it.
    let mut hers = Upload::start(address, &eva, "hers-00001").await;
    hers.send(1, Duration::ZERO).await;
    assert!(hers.succeeded().await);
    // Those that ran out of time count no more.
    for upload in held {
        assert!(!upload.succeeded().await);
    }
    admin.upload("/api/entries/analyse", &meta, None).await.ok();
}

#[tokio::test]
async fn silent_uploads_make_way_for_a_waiting_one() {
    let (_world, admin, address) = start().await;
    let silent = [
        Upload::start(address, &admin, "silent-001").await,
        Upload::start(address, &admin, "silent-002").await,
    ];
    sleep(STALL).await;
    let begun = Instant::now();
    let mut waiting = Upload::start(address, &admin, "waiting-01").await;
    waiting.send(1, Duration::ZERO).await;
    assert!(waiting.succeeded().await);
    assert!((STALL..PAUSE).contains(&begun.elapsed()));
    for upload in silent {
        assert!(!upload.succeeded().await);
    }
}

#[tokio::test]
async fn slow_uploads_have_a_limited_time_while_others_wait() {
    let (_world, admin, address) = start().await;
    let slow = ["slow-00011", "slow-00012"].map(|key| {
        let admin = admin.clone();
        tokio::spawn(async move {
            let mut slow = Upload::start(address, &admin, key).await;
            slow.send(100, UPLOAD / 50).await;
            slow.succeeded().await
        })
    });
    sleep(STALL).await;
    let begun = Instant::now();
    let mut waiting = Upload::start(address, &admin, "waiting-02").await;
    waiting.send(1, Duration::ZERO).await;
    // It waits longer than a request may take, and it is not its fault.
    assert!(waiting.succeeded().await);
    assert!((REQUEST..UPLOAD).contains(&begun.elapsed()));
    for upload in slow {
        assert!(!upload.await.expect("an end"));
    }
}

#[tokio::test]
async fn an_upload_does_not_outlive_its_session() {
    let (world, admin, address) = start().await;
    let eva = world.user(&admin, "eva").await;
    let mut uploads = Vec::new();
    for (path, key) in [
        ("/api/entries/analyse", "late-0001"),
        ("/api/queries", "late-0002"),
        ("/api/drafts", "late-0003"),
    ] {
        uploads.push(Upload::start_at(address, &eva, path, key).await);
    }
    sleep(STALL / 3).await;
    let proof = json!({ "password": PASSWORD });
    let reset = json!({ "password": "jine zkusebni heslo", "proof": proof });
    let reset = admin.put("/api/users/2/password", reset).await;
    assert_eq!(reset.status, 204, "{}", reset.text);
    for mut upload in uploads {
        upload.send(1, Duration::ZERO).await;
        let answer = upload.answer().await;
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    }
    let stored = rusqlite::Connection::open(world.database())
        .expect("the database")
        .query_row("SELECT count(*) FROM analysis", [], |row| row.get(0));
    assert_eq!(stored, Ok(0));
    // The next one is the first that the model gets.
    admin.eat("after-0001", "polévka").await;
    admin.finished("entries", &json!(1)).await;
    assert_eq!(world.fake.requests().len(), 1);
}
