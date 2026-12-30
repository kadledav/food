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
        "account": page["account"],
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
    // It is made already, and that does not stop the next try.
    let output = place.run(&["--from", "2026-03-11", "--to", "2026-03-12"]);
    assert!(output.status.success(), "{}", said(&output));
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

/// The files of the folder with what is in them.
fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for file in std::fs::read_dir(folder).expect("a folder") {
        let path = file.expect("a file").path();
        if path.is_dir() {
            files.extend(self::files(&path));
        } else {
            let bytes = std::fs::read(&path).expect("a file");
            files.push((path, bytes));
        }
    }
    files.sort();
    files
}

#[tokio::test]
async fn a_folder_is_of_one_account_and_not_of_one_key() {
    let mut place = Place::new().await;
    assert!(place.run(&[]).status.success());
    // As if it were interrupted, then as it is when it is whole.
    let progress = place.folder.join("progress.json");
    let whole = std::fs::read_to_string(&progress).expect("the progress");
    let half = whole.replace("\"done\": true", "\"done\": false");
    assert_ne!(whole, half);
    let eva = place.world.user(&place.admin, "eva").await;
    let new = json!({ "name": "Počítač", "proof": { "password": PASSWORD } });
    let hers = eva.post("/api/reading-keys", new.clone()).await.ok();
    let hers = hers["secret"].as_str().expect("a secret").to_owned();
    let own = std::mem::replace(&mut place.secret, hers);
    for (progress_now, more) in [
        (&half, &[][..]),
        (&whole, &[]),
        (&half, &["--from", "2026-01-01"]),
    ] {
        std::fs::write(&progress, progress_now).expect("written");
        let before = files(&place.folder);
        let output = place.run(more);
        assert!(!output.status.success());
        assert!(
            said(&output).contains("of another account"),
            "{}",
            said(&output)
        );
        assert!(files(&place.folder) == before, "nothing is touched");
    }

    // A new key of the same person goes on.
    let list = place.admin.get("/api/reading-keys").await.ok();
    let path = format!("/api/reading-keys/{}", list[0]["id"]);
    assert_eq!(place.admin.delete(&path).await.status, 204);
    let another = place.admin.post("/api/reading-keys", new).await.ok();
    another["secret"]
        .as_str()
        .expect("a secret")
        .clone_into(&mut place.secret);
    assert_ne!(place.secret, own);
    let output = place.run(&[]);
    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.entries().len(), 52);
}

/// A server that answers each path as it is told, and what the tool says to it.
fn against(
    folder: &Path,
    mut answer: impl FnMut(&str) -> Vec<u8> + Send + 'static,
) -> std::process::Output {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().expect("an address"));
    // It ends with the test.
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let mut asked = [0; 4096];
            let length = stream.read(&mut asked).unwrap_or(0);
            let asked = String::from_utf8_lossy(&asked[..length]).into_owned();
            let path = asked.split(' ').nth(1).unwrap_or_default();
            let _ = stream.write_all(&answer(path));
        }
    });
    let tool = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/download-diary.py");
    let mut command = Command::new("python3");
    command.args([tool, &url, "--from", "2026-03-01", "--to", "2026-03-31"]);
    command.arg(folder).env("FOOD_READING_KEY", "a".repeat(64));
    command.output().expect("python3")
}

/// An answer that says how long it is, and maybe ends before.
fn sent(body: &[u8], length: usize) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), &body[..length]].concat()
}

fn whole(body: &str) -> Vec<u8> {
    sent(body.as_bytes(), body.len())
}

/// Of a folder that is not there yet.
fn new_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("food-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

const NOTHING: &str = r#"{"account":7,"entries":[],"next":null}"#;

fn entry(change: &Value) -> Value {
    let mut entry = json!({
        "id": 1, "date": "2026-03-10",
        "estimate": { "photos": [{ "id": 5, "version": "abc", "large": true }] },
    });
    for (name, value) in change.as_object().expect("an object") {
        entry[name] = value.clone();
    }
    entry
}

fn page(entries: &Value, next: &Value) -> String {
    json!({ "account": 7, "entries": entries, "next": next }).to_string()
}

#[test]
fn what_was_cut_on_the_way_is_asked_for_again() {
    let folder = new_folder("cut");
    let photo = [&[0xFF, 0xD8][..], &[0x55; 200_000], &[0xFF, 0xD9]].concat();
    let (expected, photos) = (photo.clone(), folder.join("photos"));
    let mut asked = [0, 0];
    let output = against(&folder, move |path| {
        if path.contains("from=2000") {
            return whole(NOTHING);
        }
        let is_photo = path.contains("/photos/");
        let count = &mut asked[usize::from(is_photo)];
        *count += 1;
        let is_cut = *count == 1;
        // A proxy may hide the length: then only the end says that it is all.
        let hidden = |body: &[u8]| [b"HTTP/1.1 200 OK\r\n\r\n", body].concat();
        if is_photo {
            let stored = std::fs::read_dir(&photos).expect("a folder").count();
            assert_eq!(stored, 0, "a cut one is never stored");
            return match *count {
                1 => sent(&photo, 70_000),
                2 => hidden(&photo[..70_000]),
                _ => hidden(&photo),
            };
        }
        let page = page(&json!([entry(&json!({}))]), &Value::Null);
        if *count == 2 {
            let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
            return format!("{head}{:x}\r\n{page}\r\n", page.len()).into_bytes();
        }
        if *count == 3 {
            return hidden(&page.as_bytes()[..40]);
        }
        if *count == 4 {
            return hidden(page.as_bytes());
        }
        sent(page.as_bytes(), if is_cut { 40 } else { page.len() })
    });
    assert!(output.status.success(), "{}", said(&output));
    let stored = std::fs::read(folder.join("photos/5-abc-large.jpg")).expect("the photo");
    assert!(stored == expected);
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[test]
fn an_answer_that_makes_no_sense_ends_it_with_a_sentence() {
    let photos = |photo: Value| {
        let estimate = json!({ "photos": [photo] });
        page(
            &json!([entry(&json!({ "estimate": estimate }))]),
            &Value::Null,
        )
    };
    let photo = |id: Value, version: Value, large: Value| {
        photos(json!({ "id": id, "version": version, "large": large }))
    };
    let mut without = entry(&json!({}));
    without
        .as_object_mut()
        .expect("an object")
        .remove("estimate");
    let one = json!([entry(&json!({ "estimate": null }))]);
    let answers = [
        "[]".to_owned(),
        "\"\"".to_owned(),
        "<html>\u{1b}[31mproxy</html>".to_owned(),
        "[".repeat(100_000),
        r#"{"account":7,"entries":{},"next":null}"#.to_owned(),
        r#"{"entries":[],"next":null}"#.to_owned(),
        r#"{"account":"\u001b[31m","entries":[],"next":null}"#.to_owned(),
        page(&json!([5]), &Value::Null),
        page(&json!([without]), &Value::Null),
        page(&json!([entry(&json!({ "estimate": 5 }))]), &Value::Null),
        page(&json!([entry(&json!({ "estimate": {} }))]), &Value::Null),
        page(
            &json!([entry(&json!({ "date": "\u{1b}[31mred" }))]),
            &Value::Null,
        ),
        page(&json!([entry(&json!({ "date": null }))]), &Value::Null),
        page(&one, &json!(5)),
        page(&one, &json!("\u{1b}[31m")),
        // Always the same place.
        page(&one, &json!("2026-03-10,12:00,1")),
        photos(json!(5)),
        photo(json!("../../x"), json!("abc"), json!(true)),
        photo(json!(true), json!("abc"), json!(true)),
        photo(json!(-5), json!("abc"), json!(true)),
        photo(json!(5), json!("../x"), json!(true)),
        photo(json!(5), json!(null), json!(true)),
        photo(json!(5), json!("abc"), json!("yes")),
    ];
    let folder = new_folder("senseless");
    for answer in answers {
        let told = answer.chars().take(200).collect::<String>();
        let output = against(&folder, move |path| {
            whole(if path.contains("from=2000") {
                NOTHING
            } else {
                &answer
            })
        });
        assert_eq!(output.status.code(), Some(1), "{told}");
        let said = said(&output);
        assert!(said.contains("no answer of the app"), "{told}: {said}");
        assert!(
            !said.contains("Traceback") && !said.contains('\u{1b}'),
            "{told}"
        );
        assert!(!folder.join("entries.json").exists(), "{told}");
        std::fs::remove_dir_all(&folder).expect("the folder was made");
    }
    // Texts that no file can have are no reason to end.
    let strange = r#"{"account":7,"entries":[{"id":1,"date":"2026-03-10","title":"\ud800",
        "estimate":null}],"next":null}"#;
    let output = against(&folder, |_| whole(strange));
    assert!(output.status.success(), "{}", said(&output));
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[test]
fn only_a_photo_is_stored_as_one() {
    let folder = new_folder("no-photo");
    let empty = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n".to_vec();
    for answer in [whole("<html>proxy</html>"), whole(""), empty] {
        let output = against(&folder, move |path| {
            if path.contains("/photos/") {
                return answer.clone();
            }
            let is_first = path.contains("from=2000");
            let page = page(&json!([entry(&json!({}))]), &Value::Null);
            whole(if is_first { NOTHING } else { &page })
        });
        let told = said(&output);
        assert_eq!(output.status.code(), Some(1), "{told}");
        assert!(told.contains("no answer of the app"), "{told}");
        assert!(files(&folder.join("photos")).is_empty());
        std::fs::remove_dir_all(&folder).expect("the folder was made");
    }
}

#[test]
fn wrong_arguments_get_a_sentence() {
    let folder = new_folder("nowhere").join("diary");
    let output = against(&folder, |_| whole(NOTHING));
    let told = said(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(told.contains("There is no folder"), "{told}");
    assert!(!told.contains("Traceback"), "{told}");
    let tool = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/download-diary.py");
    for url in ["https://[food", "https://food.example.com:port"] {
        let mut command = Command::new("python3");
        command.args([tool, url]).arg(&folder);
        let output = command.env("FOOD_READING_KEY", "a".repeat(64)).output();
        let told = said(&output.expect("python3"));
        assert!(told.contains("Give only the address"), "{told}");
    }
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
