//! `tools/download-diary.py` over a running server.

use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use food::server::Limits;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::world::{PASSWORD, User, World, jpeg};

struct Place {
    world: World,
    admin: User,
    address: SocketAddr,
    secret: String,
    folder: PathBuf,
}

impl Place {
    /// With two meals from a photo and a lot without one.
    async fn new() -> Self {
        let (world, admin) = World::new().await;
        for (key, date) in [("photo-0001", "2025-01-10"), ("photo-0002", "2026-03-10")] {
            let meta = json!({ "key": key, "note": "polévka", "date": date, "time": "12:00" });
            let (small, large) = (jpeg("", 60), jpeg("", 40_000 + key.len()));
            let photo = Some((small.as_slice(), large.as_slice()));
            let sent = admin.upload("/api/entries/analyse", &meta, photo).await;
            admin.finished("entries", &sent.ok()["id"]).await;
        }
        let many = "WITH RECURSIVE n (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM n WHERE n < 50)
             INSERT INTO entry (user_id, date, time, meal, title, flags)
             SELECT 1, '2026-03-01', '08:00', 'breakfast', 'Kaše ' || n, '[]' FROM n";
        let database = Connection::open(world.database()).expect("the database");
        database.execute_batch(many).expect("entries");
        let new = json!({ "name": "Počítač", "proof": { "password": PASSWORD } });
        let made = admin.post("/api/reading-keys", new).await.ok();
        let secret = made["secret"].as_str().expect("a secret").to_owned();
        let address = world.listen(Limits::default()).await;
        let folder = world.database().with_file_name("diary");
        Self {
            world,
            admin,
            address,
            secret,
            folder,
        }
    }

    fn command(&self, url: &str) -> Command {
        let tool = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/download-diary.py");
        let mut command = Command::new("python3");
        command.args([tool, url]).arg(&self.folder);
        command.env("FOOD_READING_KEY", &self.secret);
        // Such a proxy must not get it.
        command.env("http_proxy", "http://127.0.0.1:9");
        command
    }

    fn run(&self, more: &[&str]) -> Output {
        let mut command = self.command(&format!("http://{}", self.address));
        let output = command.args(more).output().expect("python3");
        self.says_no_key(&output);
        output
    }

    fn says_no_key(&self, output: &Output) {
        assert!(!said(output).contains(&self.secret));
    }

    fn entries(&self) -> Vec<Value> {
        let text = std::fs::read(self.folder.join("entries.json")).expect("the entries");
        serde_json::from_slice(&text).expect("a list")
    }
}

fn said(output: &Output) -> String {
    let both = [output.stdout.as_slice(), &output.stderr].concat();
    String::from_utf8(both).expect("a text")
}

fn mode(path: &Path) -> u32 {
    let about = std::fs::metadata(path).expect("a file");
    about.permissions().mode() & 0o777
}

#[tokio::test]
async fn a_diary_is_downloaded_with_its_photos_and_only_for_its_owner() {
    let place = Place::new().await;
    let output = place.run(&[]);
    assert!(output.status.success(), "{}", said(&output));
    let entries = place.entries();
    assert_eq!(entries.len(), 52);
    let photos: Vec<_> = entries
        .iter()
        .filter_map(|entry| entry["photo_files"][0].as_str())
        .collect();
    assert_eq!(photos.len(), 2);
    for photo in photos {
        assert!(photo.ends_with("-large.jpg"));
        let photo = place.folder.join(photo);
        assert_eq!(mode(&photo), 0o600);
        let bytes = std::fs::read(photo).expect("a photo");
        assert!(bytes.len() > 30_000 && bytes.starts_with(&[0xFF, 0xD8]));
    }
    assert_eq!(mode(&place.folder), 0o700);
    assert_eq!(mode(&place.folder.join("entries.json")), 0o600);
    // Nothing in the folder has the key.
    let found = Command::new("grep")
        .args(["-r", &place.secret])
        .arg(&place.folder)
        .output()
        .expect("grep");
    assert_eq!(found.status.code(), Some(1));

    // Again: what was changed is new, and a photo that is large here stays.
    let entry = &entries[0];
    let path = format!("/api/entries/{}", entry["id"]);
    assert_eq!(place.admin.delete(&path).await.status, 204);
    let database = Connection::open(place.world.database()).expect("the database");
    let old = "UPDATE photo SET large = NULL";
    database.execute(old, []).expect("old photos");
    assert!(place.run(&[]).status.success());
    let entries = place.entries();
    assert_eq!(entries.len(), 51);
    let kept = entries
        .iter()
        .find_map(|entry| entry["photo_files"][0].as_str());
    assert!(kept.is_some_and(|photo| photo.ends_with("-large.jpg")));
}

#[tokio::test]
async fn what_was_interrupted_goes_on_where_it_ended() {
    let place = Place::new().await;
    let march = ["--from", "2026-03-01", "--to", "2026-03-31"];
    // As if it had ended after the first page, in the middle of writing another.
    let page = place.world.visitor();
    let mut request = page.bare("GET", "/api/read/entries?from=2026-03-01&to=2026-03-31");
    let bearer = format!("Bearer {}", place.secret);
    let bearer = bearer.parse().expect("a value");
    request.headers_mut().insert("authorization", bearer);
    let page = page.send(request).await.ok();
    let lines: String = page["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| format!("{}\n", json!({ "id": entry["id"], "from_before": true })))
        .collect();
    std::fs::create_dir(&place.folder).expect("a folder");
    let own = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(&place.folder, own).expect("a mode");
    let progress = json!({
        "wanted": { "url": format!("http://{}", place.address),
                    "from": "2026-03-01", "to": "2026-03-31" },
        "done": false, "from": "2026-03-01", "after": page["next"], "bytes": lines.len(),
    });
    let write = |name: &str, text: String| {
        std::fs::write(place.folder.join(name), text).expect("written");
    };
    write("progress.json", progress.to_string());
    write("entries.part.jsonl", format!("{lines}{{\"half"));
    let output = place.run(&march);
    assert!(output.status.success(), "{}", said(&output));
    let entries = place.entries();
    let before = entries.iter().filter(|entry| entry["from_before"] == true);
    assert_eq!((entries.len(), before.count()), (51, 20));
    let mut ids: Vec<_> = entries.iter().map(|entry| entry["id"].as_i64()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 51);
}

#[tokio::test]
async fn what_is_not_safe_is_refused() {
    let place = Place::new().await;
    let refused = |output: &Output, reason: &str| {
        place.says_no_key(output);
        assert!(!output.status.success());
        assert!(said(output).contains(reason), "{}", said(output));
        assert!(!place.folder.join("entries.json").exists());
    };
    for url in [
        "http://food.example.com",
        "ftp://localhost",
        "food.example.com",
    ] {
        let output = place.command(url).output().expect("python3");
        refused(&output, "https://");
    }
    let wrong = place
        .command(&format!("http://{}", place.address))
        .env("FOOD_READING_KEY", "f".repeat(64))
        .output();
    refused(&wrong.expect("python3"), "The key does not hold");
    std::fs::remove_dir_all(&place.folder).expect("the folder was made");

    // A file with the key that others can read.
    let file = place.world.database().with_file_name("key.txt");
    std::fs::write(&file, format!("{}\n", place.secret)).expect("a file");
    let with_file = |mode: u32| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&file, mode).expect("a mode");
        let mut command = place.command(&format!("http://{}", place.address));
        command.env_remove("FOOD_READING_KEY").arg("--key-file");
        command.arg(&file).output().expect("python3")
    };
    refused(&with_file(0o644), "Others can read");
    refused(&with_file(0o640), "Others can read");

    // A folder that others can open, one with something else and a repository.
    let make = |mode: u32| {
        std::fs::create_dir(&place.folder).expect("a folder");
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&place.folder, mode).expect("a mode");
    };
    make(0o755);
    refused(&place.run(&[]), "Others can get into");
    std::fs::remove_dir(&place.folder).expect("removed");
    make(0o700);
    std::fs::write(place.folder.join("neco.txt"), "").expect("a file");
    refused(&place.run(&[]), "something else");
    std::fs::remove_file(place.folder.join("neco.txt")).expect("removed");
    let git = place.folder.with_file_name(".git");
    std::fs::create_dir(&git).expect("a repository");
    refused(&place.run(&[]), "git repository");
    std::fs::remove_dir(&git).expect("removed");

    assert!(with_file(0o600).status.success());
    assert_eq!(place.entries().len(), 52);
}

/// The key would go along.
#[tokio::test]
async fn a_redirect_is_not_followed() {
    use std::io::{Read, Write};
    let place = Place::new().await;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().expect("an address"));
    let to = format!("http://{}", place.address);
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a request");
        let _ = stream.read(&mut [0; 4096]);
        let head = format!("HTTP/1.1 302 Found\r\nLocation: {to}/api/read/entries\r\n");
        let end = "Content-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(format!("{head}{end}").as_bytes());
    });
    let output = place.command(&url).output().expect("python3");
    server.join().expect("one request");
    place.says_no_key(&output);
    assert!(!output.status.success());
    assert!(said(&output).contains("status 302"), "{}", said(&output));
}
