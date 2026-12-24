//! Large answers that nobody reads, over real sockets.

use std::net::SocketAddr;
use std::time::Duration;

use food::server::Limits;
use rusqlite::Connection;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};

use crate::world::{User, World, item};

const DAY: &str = "/api/days/2026-03-01";
const EXPORT: &str = "/api/export/json?from=2026-03-01&to=2026-03-01";
/// Without any data while somebody waits.
const STALL: Duration = Duration::from_millis(300);
/// Entries of an older version: more than the buffers of a socket hold.
const ENTRIES: usize = 500;
const LONG_NAME: usize = 20_000;

/// Somebody with a day of about 10 MB.
async fn with_a_large_day(world: &World, admin: &User, name: &str) -> User {
    let user = world.user(admin, name).await;
    let entry = json!({ "key": "large-day", "date": "2026-03-01", "time": "12:00",
                        "items": [item("rýže", 100.0, 130.0, 0.3)] });
    let written = user.post("/api/entries", entry).await.ok();
    let copies = format!(
        "WITH RECURSIVE n (n) AS (SELECT 2 UNION ALL SELECT n + 1 FROM n WHERE n < {ENTRIES})
         INSERT INTO entry (user_id, date, time, meal, title, flags)
         SELECT user_id, date, time, meal, printf('%.{LONG_NAME}c', 'x'), flags
         FROM entry, n WHERE id = {}",
        written["id"]
    );
    let database = Connection::open(world.database()).expect("the database");
    database.execute_batch(&copies).expect("a large day");
    user
}

async fn ask(address: SocketAddr, user: &User, path: &str) -> TcpStream {
    let mut stream = TcpStream::connect(address).await.expect("connected");
    let head = format!(
        "GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\nCookie: {}\r\n\r\n",
        user.cookies
    );
    stream.write_all(head.as_bytes()).await.expect("asked");
    stream
}

/// Waits until the answer begins; the rest of it is not read.
async fn begun(stream: &mut TcpStream) {
    let mut first = [0; 1];
    let read = timeout(Duration::from_secs(20), stream.read_exact(&mut first)).await;
    read.expect("in time").expect("an answer");
}

/// All that comes, also when the server cuts it off.
async fn read(mut stream: TcpStream) -> Vec<u8> {
    let mut answer = Vec::new();
    let end = timeout(Duration::from_secs(20), stream.read_to_end(&mut answer)).await;
    let _ = end.expect("an end");
    answer
}

fn has_all(answer: &[u8]) -> bool {
    answer.len() > ENTRIES * LONG_NAME
}

fn is_whole(answer: &[u8]) -> bool {
    answer.starts_with(b"HTTP/1.1 200") && has_all(answer)
}

#[tokio::test]
async fn unread_large_answers_give_way_to_those_who_read() {
    let (world, admin) = World::new().await;
    let eva = with_a_large_day(&world, &admin, "eva").await;
    let jan = with_a_large_day(&world, &admin, "jan").await;
    let limits = Limits {
        stall: STALL,
        ..Limits::default()
    };
    let address = world.listen(limits).await;
    for path in [DAY, EXPORT] {
        let mut unread = Vec::new();
        for _ in 0..3 {
            unread.push(ask(address, &eva, path).await);
            sleep(STALL / 10).await;
        }
        // Somebody else does not even wait.
        begun(&mut unread[0]).await;
        let asked = Instant::now();
        assert!(
            is_whole(&read(ask(address, &jan, DAY).await).await),
            "{path}"
        );
        assert!(asked.elapsed() < Duration::from_secs(5), "{path}");
        // The first one had its time when the others came.
        sleep(STALL * 8).await;
        let first = read(unread.remove(0)).await;
        assert!(!has_all(&first), "{path}");
        drop(unread);
        assert!(
            is_whole(&read(ask(address, &eva, path).await).await),
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_large_answer_does_not_wait_for_a_reader_forever() {
    let (world, admin) = World::new().await;
    let eva = with_a_large_day(&world, &admin, "eva").await;
    let limits = Limits {
        pause: STALL,
        ..Limits::default()
    };
    let address = world.listen(limits).await;
    for path in [DAY, EXPORT] {
        let mut unread = ask(address, &eva, path).await;
        begun(&mut unread).await;
        sleep(STALL * 4).await;
        assert!(!has_all(&read(unread).await), "{path}");
        // One who reads slowly is not cut off.
        let mut slow = ask(address, &eva, path).await;
        let (mut length, mut buffer) = (0, vec![0; 2_000_000]);
        loop {
            let part = slow.read(&mut buffer).await.expect("no cut");
            if part == 0 {
                break;
            }
            length += part;
            sleep(STALL / 30).await;
        }
        assert!(length > ENTRIES * LONG_NAME, "{path}");
    }
}

#[tokio::test]
async fn a_change_that_was_made_is_never_refused_for_its_answer() {
    let (world, admin) = World::new().await;
    let eva = with_a_large_day(&world, &admin, "eva").await;
    let database = Connection::open(world.database()).expect("the database");
    let longer = "UPDATE entry SET title = printf('%.100000c', 'x') WHERE id = 1";
    assert_eq!(database.execute(longer, []), Ok(1));
    let address = world.listen(Limits::default()).await;
    let mut unread = ask(address, &eva, DAY).await;
    begun(&mut unread).await;
    let copy = json!({ "key": "copy-001", "date": "2026-03-02", "time": "12:00" });
    let written = eva.post("/api/entries/1/copy", copy).await.ok();
    assert_eq!(written["title"].as_str().map(str::len), Some(100_000));
}
