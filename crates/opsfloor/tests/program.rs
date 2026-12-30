//! The whole program, started as a person starts it: with the page, the guard, the API and both sources.
//!
//! It gets folders of its own, so it sees no chat of this computer and touches no file of the person's `OpsFloor`.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{
    fs,
    io::{self, BufRead as _, BufReader, Read as _},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    process::{self, Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use reqwest::{Client, RequestBuilder, Response, redirect::Policy};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Folders for a program that has nothing to do with this computer's own.
struct Place {
    folder: TempDir,
    port: u16,
}

impl Place {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        fs::create_dir_all(folder.path().join("claude/sessions")).unwrap();
        // It is free again right after this. Another program could take it in between, and then the test fails and says so.
        let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = free.local_addr().unwrap().port();
        Self { folder, port }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_opsfloor"));
        command
            .args(["--no-browser", "--port", &self.port.to_string()])
            // Where the guard's folder is, on Windows and elsewhere.
            .env("LOCALAPPDATA", self.folder.path())
            .env("XDG_STATE_HOME", self.folder.path())
            .env("CLAUDE_CONFIG_DIR", self.folder.path().join("claude"))
            // So that it does not find the command `claude`, which knows the real chats.
            .env("PATH", "")
            .env_remove("RUST_LOG")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn guard(&self) -> PathBuf {
        self.folder
            .path()
            .join("OpsFloor")
            .join(format!("guard-{}", self.port))
    }

    fn secret(&self) -> String {
        fs::read_to_string(self.guard().join("secret")).unwrap()
    }

    fn session_file(&self) -> PathBuf {
        self.folder
            .path()
            .join("claude/sessions")
            .join(format!("{}.json", process::id()))
    }

    /// Lets this test's own process be a chat with this status.
    fn chat(&self, status: &Value) {
        let mut record = json!({ "sessionId": "made-up", "pid": process::id() });
        for (name, value) in status.as_object().unwrap() {
            record[name] = value.clone();
        }
        let file = self.session_file();
        let new = file.with_extension("new");
        fs::write(&new, record.to_string()).unwrap();
        fs::rename(&new, file).unwrap();
    }

    /// Starts it, and waits until it says that it runs.
    fn start(&self) -> Program {
        let mut child = self.command().spawn().unwrap();
        let mut said = BufReader::new(child.stdout.take().unwrap());
        let mut text = String::new();
        while !text.contains("open.html") {
            let is_over = said.read_line(&mut text).unwrap() == 0;
            assert!(
                !is_over,
                "It ended at its start. If its page is missing, `npm run check` builds it: {}",
                io::read_to_string(child.stderr.take().unwrap()).unwrap()
            );
        }
        // Somebody has to read the rest, or the program would wait for that.
        let rest = thread::spawn(move || {
            let mut rest = String::new();
            said.read_to_string(&mut rest).unwrap();
            rest
        });
        Program {
            child,
            rest: Some(rest),
            port: self.port,
            // The answer of the door leads on to the page, and its own headers are looked at here.
            client: Client::builder().redirect(Policy::none()).build().unwrap(),
        }
    }
}

/// A program that runs, and that ends with the test.
struct Program {
    child: Child,
    rest: Option<thread::JoinHandle<String>>,
    port: u16,
    client: Client,
}

impl Drop for Program {
    fn drop(&mut self) {
        // It fails when the program is over already, and then nothing is left to do.
        drop(self.child.kill());
        drop(self.child.wait());
    }
}

impl Program {
    fn get(&self, path: &str) -> RequestBuilder {
        self.client
            .get(format!("http://127.0.0.1:{}{path}", self.port))
            .header("host", format!("opsfloor.localhost:{}", self.port))
    }

    /// Does what `open.html` does in a browser, and gives the cookie.
    async fn open(&self, secret: &str) -> String {
        let answer = self
            .client
            .post(format!("http://127.0.0.1:{}/open", self.port))
            .header("host", format!("opsfloor.localhost:{}", self.port))
            .header("origin", "null")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(format!("secret={secret}"))
            .send()
            .await
            .unwrap();
        let given = answer.headers()["set-cookie"].to_str().unwrap();
        given.split(';').next().unwrap().to_owned()
    }

    async fn agents(&self, cookie: &str) -> Vec<Value> {
        let answer = self.get("/api/v1/agents").header("cookie", cookie);
        let agents: Value = answer.send().await.unwrap().json().await.unwrap();
        agents.as_array().unwrap().clone()
    }

    async fn until(&self, cookie: &str, is_right: impl Fn(&[Value]) -> bool) {
        let began = Instant::now();
        loop {
            let agents = self.agents(cookie).await;
            if is_right(&agents) {
                return;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "{agents:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn header<'answer>(answer: &'answer Response, name: &str) -> &'answer str {
    answer.headers()[name].to_str().unwrap()
}

#[tokio::test]
async fn the_page_is_inside_and_each_file_of_it_comes_without_the_secret() {
    let place = Place::new();
    let program = place.start();
    let start = program.get("/").send().await.unwrap();
    assert_eq!(start.status(), 200);
    assert_eq!(header(&start, "content-type"), "text/html; charset=utf-8");
    assert_eq!(header(&start, "cache-control"), "no-cache");
    let policies: Vec<_> = start
        .headers()
        .get_all("content-security-policy")
        .into_iter()
        .map(|policy| policy.to_str().unwrap().to_owned())
        .collect();
    for wanted in ["default-src 'none'", "frame-ancestors 'none'"] {
        assert!(
            policies.iter().any(|one| one.contains(wanted)),
            "{policies:?}"
        );
    }

    let html = start.text().await.unwrap();
    let files: Vec<_> = html
        .split('"')
        .filter(|word| word.starts_with("/assets/"))
        .collect();
    assert_eq!(files.len(), 2, "A script and a style: {html}");
    for file in files {
        let answer = program.get(file).send().await.unwrap();
        assert_eq!(answer.status(), 200, "{file}");
        assert!(header(&answer, "cache-control").contains("immutable"));
        assert!(header(&answer, "content-type").starts_with("text/"));
        assert!(!answer.bytes().await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn a_chat_is_listed_changes_and_waits_behind_the_guard() {
    let place = Place::new();
    let program = place.start();
    let refused = program.get("/api/v1/agents").send().await.unwrap();
    assert_eq!(refused.status(), 403);

    let cookie = program.open(&place.secret()).await;
    let sites = program.get("/api/v1/sites").header("cookie", &cookie);
    let sites: Value = sites.send().await.unwrap().json().await.unwrap();
    assert_eq!(sites.as_array().unwrap().len(), 1, "{sites}");
    assert_eq!(sites[0]["kind"], "laptop");

    place.chat(&json!({ "status": "busy" }));
    program
        .until(
            &cookie,
            |agents| matches!(agents, [one] if one["status"] == "working"),
        )
        .await;
    place.chat(&json!({ "status": "waiting", "waitingFor": "permission prompt" }));
    program
        .until(&cookie, |agents| {
            matches!(agents, [one] if one["status"] == "waiting" && one["waiting_for"] == "permission")
        })
        .await;

    let unknown = program.get("/nothing-here").header("cookie", &cookie);
    assert_eq!(unknown.send().await.unwrap().status(), 404);
}

#[test]
fn a_second_one_ends_at_once_and_touches_nothing() {
    let place = Place::new();
    let _first = place.start();
    let secret = place.secret();
    let Output {
        status,
        stdout,
        stderr,
    } = place.command().output().unwrap();
    assert_eq!(status.code(), Some(1));
    assert!(stdout.is_empty());
    let said = String::from_utf8(stderr).unwrap();
    assert!(said.contains("OpsFloor may run already"), "{said}");
    assert!(said.contains("Stop it with Ctrl+C"), "{said}");
    assert_eq!(place.secret(), secret);
}

#[test]
fn a_word_that_makes_no_sense_starts_nothing() {
    let place = Place::new();
    let output = place.command().arg("--nonsense").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.contains("no option --nonsense"), "{said}");
    assert!(!place.guard().exists());
}

/// An empty list looks as if all were well, so somebody has to say that nothing can be seen.
#[test]
fn a_computer_without_claude_code_is_told_so() {
    let place = Place::new();
    fs::remove_dir_all(place.folder.path().join("claude")).unwrap();
    let mut program = place.start();
    program.child.kill().unwrap();
    let said = program.rest.take().unwrap().join().unwrap();
    assert!(said.contains("Claude Code has no folder at"), "{said}");
}

/// Rust's library cannot press Ctrl+C on Windows, so there it has to be tried by hand.
#[cfg(unix)]
mod the_end {
    use super::{Command, Duration, Instant, Place, Program, thread};

    /// Presses Ctrl+C, and gives how long the end took and what the program said last.
    fn end(mut program: Program) -> (Duration, String) {
        let began = Instant::now();
        let number = program.child.id().to_string();
        let pressed = Command::new("kill").args(["-INT", &number]).status();
        assert!(pressed.unwrap().success());
        while program.child.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < Duration::from_secs(10), "It never ends");
            thread::sleep(Duration::from_millis(5));
        }
        let took = began.elapsed();
        assert_eq!(program.child.wait().unwrap().code(), Some(0));
        (took, program.rest.take().unwrap().join().unwrap())
    }

    #[tokio::test]
    async fn an_open_page_does_not_hold_it_up() {
        let place = Place::new();
        let program = place.start();
        let cookie = program.open(&place.secret()).await;
        let events = program.get("/api/v1/events").header("cookie", &cookie);
        let mut events = events.send().await.unwrap();
        assert!(events.chunk().await.unwrap().is_some());

        let (took, said) = end(program);
        assert!(took < Duration::from_secs(2), "It took {took:?}");
        assert!(said.contains("OpsFloor has ended"), "{said}");
    }

    /// A pipe that nobody writes into holds whoever reads it for ever, as a disk that does not answer does.
    #[tokio::test]
    async fn sources_that_hang_do_not_hold_it_up() {
        let place = Place::new();
        let made = Command::new("mkfifo").arg(place.session_file()).status();
        assert!(made.unwrap().success());
        let program = place.start();
        let cookie = program.open(&place.secret()).await;
        assert!(program.agents(&cookie).await.is_empty());

        let (took, said) = end(program);
        // The sources have a second, and it is used up here.
        assert!(took > Duration::from_secs(1), "Nothing hung: {took:?}");
        assert!(took < Duration::from_secs(3), "It took {took:?}");
        assert!(said.contains("OpsFloor has ended"), "{said}");
    }
}
