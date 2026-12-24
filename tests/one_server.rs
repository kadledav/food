//! The server as a real process: its log, and two of them over one database.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

struct Server {
    process: Child,
    address: String,
    /// Kept open: the server writes there.
    log: BufReader<ChildStdout>,
}

fn command(database: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_food"));
    command
        .args(arguments)
        .env_clear()
        .env("FOOD_DB", database)
        .env("FOOD_LISTEN", "127.0.0.1:0")
        .env("FOOD_OPEN_FOOD_FACTS", "off");
    command
}

impl Server {
    /// Returns when it listens.
    fn start(database: &Path) -> Self {
        let mut process = command(database, &[])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the server");
        let mut log = BufReader::new(process.stdout.take().expect("a log"));
        let mut line = String::new();
        while !line.contains("listening on") {
            line.clear();
            let read = log.read_line(&mut line).expect("a line");
            assert!(read > 0, "the server ended");
        }
        let address = line.rsplit(' ').next().expect("an address").trim();
        Self {
            process,
            address: address.to_owned(),
            log,
        }
    }

    /// Without any chance to clean up.
    fn kill(&mut self) {
        self.process.kill().expect("killed");
        self.process.wait().expect("an end");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
fn a_second_server_is_refused_and_a_crash_leaves_nothing_in_the_way() {
    let directory = std::env::temp_dir().join(format!("food-servers-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let database = directory.join("food.sqlite");
    let mut first = Server::start(&database);

    let mut second = command(&database, &[])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the second one");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while second.try_wait().expect("a state").is_none() {
        if std::time::Instant::now() > deadline {
            second.kill().expect("killed");
            second.wait().expect("an end");
            panic!("the second server runs");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let second = second.wait_with_output().expect("its log");
    assert!(!second.status.success());
    let log = String::from_utf8_lossy(&second.stdout);
    assert!(log.contains("another server already runs"), "{log}");

    // This is no server: it ends only because there is no such account.
    let reset = command(&database, &["reset-password", "nikdo"]).output();
    let reset = reset.expect("the command").stdout;
    let log = String::from_utf8_lossy(&reset);
    assert!(!log.contains("another server"), "{log}");
    assert!(log.contains("neexistuje"), "{log}");

    first.kill();
    assert!(directory.join("food.sqlite-lock").exists());
    Server::start(&database).kill();
    std::fs::remove_dir_all(&directory).expect("cleaned");
}

#[test]
fn failed_logins_are_one_line_without_what_was_typed() {
    let directory = std::env::temp_dir().join(format!("food-log-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let mut server = Server::start(&directory.join("food.sqlite"));
    for _ in 0..8 {
        let form = r#"{"name":"nekdo cizi","password":"tajny pokus"}"#;
        let mut stream = TcpStream::connect(&server.address).expect("connected");
        write!(
            stream,
            "POST /api/login HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{form}",
            form.len()
        )
        .expect("sent");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("an answer");
        assert!(answer.starts_with("HTTP/1.1 4"), "{answer}");
    }
    server.kill();
    let mut log = String::new();
    server.log.read_to_string(&mut log).expect("the log");
    std::fs::remove_dir_all(&directory).expect("cleaned");
    // Another one only if all of it took longer than ten seconds.
    let lines: Vec<_> = log.lines().collect();
    assert!((1..=2).contains(&lines.len()), "{log}");
    assert!(
        lines[0].ends_with(" WARN food::refusals: login failed count=1"),
        "{log}"
    );
    assert!(!log.contains("nekdo") && !log.contains("pokus"), "{log}");
}
