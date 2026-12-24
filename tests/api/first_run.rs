//! Other programs that open the database while the app runs, such as a backup
//! or `food reset-password`. The first run differs from the others: the app
//! makes the file.

use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{User, World, item};

const DATABASE: &str = "FOOD_TEST_DATABASE";

/// Older versions of SQLite delete the write-ahead log when they close the
/// database and nobody else has it locked. The present one looks also
/// elsewhere, so this takes the lock itself, which deletes the log as well.
#[test]
#[ignore = "runs as another process, from the test below"]
fn takes_the_database_over() {
    let path = std::env::var(DATABASE).expect("only from the other test");
    let database = Connection::open(path).expect("the database");
    database
        .busy_timeout(std::time::Duration::ZERO)
        .expect("no waiting");
    database
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; SELECT * FROM user;")
        .expect("no lock of the app");
}

/// Returns whether another process could have the database for itself.
fn is_taken_over(path: &Path) -> bool {
    let run = Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "--ignored", "first_run::takes_the_database_over"])
        .env(DATABASE, path)
        .output()
        .expect("another process");
    let text = String::from_utf8_lossy(&run.stdout);
    assert!(text.contains("running 1 test"), "{text}");
    assert!(
        run.status.success() || text.contains("database is locked"),
        "{text}"
    );
    run.status.success()
}

/// Opens, writes and closes the database in another process. Returns whether
/// it found the account.
fn reset_password(path: &Path, name: &str) -> bool {
    let run = Command::new(env!("CARGO_BIN_EXE_food"))
        .args(["reset-password", name])
        .env("FOOD_DB", path)
        .output();
    run.expect("the command").status.success()
}

async fn write(user: &User, title: &str) {
    let entry = json!({
        "key": title, "date": "2026-03-01", "time": "12:00",
        "items": [item(title, 100.0, 100.0, 1.0)],
    });
    user.post("/api/entries", entry).await.ok();
}

#[tokio::test]
async fn other_processes_do_not_take_the_log_away_on_the_first_run() {
    let (mut world, admin) = World::new().await;
    let database: PathBuf = world.database().to_owned();
    let log = database.with_extension("sqlite-wal");
    world.user(&admin, "eva").await;
    write(&admin, "before-001").await;

    assert!(reset_password(&database, "eva"));
    assert!(log.exists());
    assert!(!is_taken_over(&database), "the app has no lock");
    assert!(log.exists(), "the write-ahead log was deleted");

    // What is written now is seen by others and survives the end of the app.
    write(&admin, "after-0001").await;
    world.user(&admin, "jan").await;
    assert!(reset_password(&database, "jan"));
    world.restart().await;
    let day = world.again(&admin).get("/api/days/2026-03-01").await.ok();
    let titles: Vec<&Value> = day["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| &entry["title"])
        .collect();
    assert_eq!(titles, ["before-001", "after-0001"]);
    assert!(!is_taken_over(&database), "nor in the second run");
}
