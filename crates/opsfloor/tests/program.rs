//! The whole program, started as a person starts it: with the page, the guard, the API and every source.
//!
//! It gets folders of its own, so it sees no chat of this computer, of either lab, and touches no file of the person's `OpsFloor`.
//!
//! **No test here may reach the person's localswim,** whose cards are real. So the program gets an environment that is empty but for what
//! [`Place::other_window`] names. Neither the address nor the token is in it, and the program has no other way to either. Every test MUST start the
//! program with that, and `the_cards` shows that it holds.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

#[path = "program/both_labs.rs"]
mod both_labs;
#[expect(
    dead_code,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unwrap_in_result,
    reason = "The tests of the source need more of it, and it stops at a surprise as they do"
)]
#[path = "../../opsfloor-codex-threads/tests/made_up/codex.rs"]
mod codex;
#[expect(dead_code, reason = "The tests of the source need more of it")]
#[path = "../../opsfloor-localswim/src/tests/made_up.rs"]
mod made_up;
#[path = "../../opsfloor-localswim/examples/made-up-localswim/named.rs"]
mod named;

use std::{
    cell::Cell,
    ffi::OsString,
    fs,
    io::{self, BufRead as _, BufReader, Read as _},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    process::{self, Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use opsfloor_localswim::Credential;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, redirect::Policy};
use serde_json::{Value, json};
use tempfile::TempDir;

/// How long a test waits for what has to come. GitHub's Windows is slow, and it comes much sooner.
const COMES_WITHIN: Duration = Duration::from_secs(30);

/// Folders for a program that has nothing to do with this computer's own.
struct Place {
    folder: TempDir,
    /// It can change at a start: see [`Self::start_with`].
    port: Cell<u16>,
    /// What else its environment has. Without it, nothing leads to a localswim, and there is no Codex.
    more: Vec<(&'static str, OsString)>,
}

/// A port that nobody has right now. It is free again right after this, so another program can take it before ours does.
fn free_port() -> u16 {
    let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    free.local_addr().unwrap().port()
}

impl Place {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        fs::create_dir_all(folder.path().join("claude/sessions")).unwrap();
        let port = Cell::new(free_port());
        Self {
            folder,
            port,
            more: Vec::new(),
        }
    }

    /// The program, as it is started.
    fn command(&self) -> Command {
        let mut command = self.other_window();
        command.arg("--no-browser");
        command
    }

    /// The program in this place, with nothing said yet but the port.
    fn other_window(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_opsfloor"));
        command
            // Nothing that this computer's own has: see above.
            .env_clear()
            .args(["--port", &self.port.get().to_string()])
            // Where the guard's folder is, on Windows and elsewhere.
            .env("LOCALAPPDATA", self.folder.path())
            .env("XDG_STATE_HOME", self.folder.path())
            .env("CLAUDE_CONFIG_DIR", self.folder.path().join("claude"))
            // Codex and the notes of its hook, on Linux and on Windows. Without a name, the system would say where the real home is.
            .env("HOME", self.folder.path())
            .env("USERPROFILE", self.folder.path())
            // So that it does not find the command `claude`, which knows the real chats.
            .env("PATH", "")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .envs(self.more.iter().cloned());
        // Without it, Windows gives a program no network.
        #[cfg(windows)]
        command.env("SystemRoot", std::env::var_os("SystemRoot").unwrap());
        command
    }

    fn guard(&self) -> PathBuf {
        self.folder
            .path()
            .join("OpsFloor")
            .join(format!("guard-{}", self.port.get()))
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

    /// Gives an order from another window, and gives what the person is told.
    fn tell(&self, order: &[&str]) -> String {
        let output = self.other_window().args(order).output().unwrap();
        let why = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{why}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Gives an order of which nothing comes, and gives what the person is told.
    fn tell_in_vain(&self, order: &[&str]) -> String {
        let output = self.other_window().args(order).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        String::from_utf8(output.stderr).unwrap()
    }

    /// Everything in the guard's folder.
    fn kept(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.guard())
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Starts it, and waits until it says that it runs.
    fn start(&self) -> Program {
        self.start_with(&[])
    }

    /// When another program was faster and has the port, it starts again at another one. That happens: a program that a test beside this one
    /// starts holds a copy of our listener for a moment, and so its port. A test that wants the port taken MUST use [`Self::command`].
    fn start_with(&self, options: &[&str]) -> Program {
        let mut tries = 0;
        let (child, mut said) = loop {
            let mut child = self.command().args(options).spawn().unwrap();
            let mut said = BufReader::new(child.stdout.take().unwrap());
            let mut text = String::new();
            while !text.contains("open.html") && said.read_line(&mut text).unwrap() > 0 {}
            if text.contains("open.html") {
                break (child, said);
            }
            let why = io::read_to_string(child.stderr.take().unwrap()).unwrap();
            child.wait().unwrap();
            tries += 1;
            assert!(
                why.contains("is taken on") && tries < 5,
                "It ended at its start. If its page is missing, `npm run check` builds it: {why}"
            );
            self.port.set(free_port());
        };
        // Somebody has to read the rest, or the program would wait for that.
        let rest = thread::spawn(move || {
            let mut rest = String::new();
            said.read_to_string(&mut rest).unwrap();
            rest
        });
        Program {
            child,
            rest: Some(rest),
            port: self.port.get(),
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

    /// Asks for something that is not only read, as our own page would.
    async fn order(&self, cookie: &str, method: Method, path: &str, body: &Value) -> StatusCode {
        let request = self
            .client
            .request(method, format!("http://127.0.0.1:{}{path}", self.port))
            .header("host", format!("opsfloor.localhost:{}", self.port))
            .header("origin", format!("http://opsfloor.localhost:{}", self.port))
            .header("cookie", cookie)
            .json(body);
        request.send().await.unwrap().status()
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
        self.list(cookie, "/api/v1/agents").await
    }

    async fn list(&self, cookie: &str, path: &str) -> Vec<Value> {
        let answer = self.get(path).header("cookie", cookie);
        let all: Value = answer.send().await.unwrap().json().await.unwrap();
        all.as_array().unwrap().clone()
    }

    /// Whether every source that watches this computer reports.
    async fn reports(&self, cookie: &str) -> bool {
        self.list(cookie, "/api/v1/sites").await[0]["reporting"] == true
    }

    /// Whether the page is told that this is a drill.
    async fn is_drill(&self, cookie: &str) -> bool {
        let events = self.get("/api/v1/events").header("cookie", cookie);
        let mut events = events.send().await.unwrap();
        let mut text = String::new();
        // The first event ends with an empty line.
        while !text.contains("\n\n") {
            let part = events.chunk().await.unwrap().unwrap();
            text.push_str(str::from_utf8(&part).unwrap());
        }
        let first = text.lines().next().unwrap();
        let first: Value = serde_json::from_str(first.strip_prefix("data: ").unwrap()).unwrap();
        first["drill"].as_bool().unwrap()
    }

    async fn until(&self, cookie: &str, is_right: impl Fn(&[Value]) -> bool) {
        let began = Instant::now();
        loop {
            let agents = self.agents(cookie).await;
            if is_right(&agents) {
                return;
            }
            assert!(began.elapsed() < COMES_WITHIN, "{agents:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn header<'answer>(answer: &'answer Response, name: &str) -> &'answer str {
    answer.headers()[name].to_str().unwrap()
}

/// The page may load its own files and talk to its own program, and nothing else. So text from an agent that got into it as code would not
/// run, and could send nothing away. A rule that is new or gone has to be meant, so all of them are named.
fn assert_policy(answer: &Response) {
    let mut policies: Vec<_> = answer
        .headers()
        .get_all("content-security-policy")
        .into_iter()
        .map(|policy| policy.to_str().unwrap().split("; ").collect::<Vec<_>>())
        .collect();
    policies.sort();
    let of_the_page = vec![
        "default-src 'none'",
        "script-src 'self'",
        "style-src 'self'",
        "img-src 'self'",
        "connect-src 'self'",
        "base-uri 'none'",
        "form-action 'none'",
    ];
    assert_eq!(policies, [of_the_page, vec!["frame-ancestors 'none'"]]);
}

#[tokio::test]
async fn the_page_is_inside_and_each_file_of_it_comes_without_the_secret() {
    let place = Place::new();
    let program = place.start();
    let start = program.get("/").send().await.unwrap();
    assert_eq!(start.status(), 200);
    assert_eq!(header(&start, "content-type"), "text/html; charset=utf-8");
    assert_eq!(header(&start, "cache-control"), "no-cache");
    assert_policy(&start);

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
        assert_policy(&answer);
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

/// The guard changes its files at a start. So whoever does not get the port has to end before there is one.
#[test]
fn without_the_port_there_is_no_guard() {
    let place = Place::new();
    // One that is held from the start. A port that was free a moment ago can be taken again by now.
    let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    place.port.set(other.local_addr().unwrap().port());
    let output = place.command().output().unwrap();
    let said = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(said.contains("is taken on 127.0.0.1"), "{said}");
    assert!(!place.guard().exists());
}

/// A browser can try either address for our name.
#[tokio::test]
async fn it_answers_at_both_addresses_of_this_computer() {
    let place = Place::new();
    let program = place.start();
    for address in ["127.0.0.1", "[::1]"] {
        if TcpListener::bind(format!("{address}:0")).is_err() {
            // This computer has no such address, and then nobody can try it.
            assert_eq!(address, "[::1]");
            continue;
        }
        let answer = program
            .client
            .get(format!("http://{address}:{}/", place.port.get()))
            .header("host", format!("opsfloor.localhost:{}", place.port.get()))
            .send()
            .await;
        assert_eq!(answer.unwrap().status(), 200, "{address}");
    }
}

/// The status is what one source says, and the title what the other does.
#[tokio::test]
async fn it_has_every_source() {
    let place = Place::new();
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    place.chat(&json!({ "status": "busy", "name": "Lamp" }));
    program
        .until(
            &cookie,
            |agents| matches!(agents, [one] if one["status"] == "working" && one["title"] == "Lamp"),
        )
        .await;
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

/// The page says that this computer does not report, and somebody has to say why.
#[test]
fn a_computer_without_claude_code_is_told_so() {
    let place = Place::new();
    fs::remove_dir_all(place.folder.path().join("claude")).unwrap();
    let mut program = place.start();
    program.child.kill().unwrap();
    let said = program.rest.take().unwrap().join().unwrap();
    assert!(said.contains("Claude Code has no folder at"), "{said}");
}

/// A drill, and what is not one.
mod the_drill {
    use super::{Method, Place, StatusCode, Value, json};

    /// What a program that is no drill has to refuse, by all the ways that there are in one.
    const SILENCE: [&str; 2] = ["--silence", "claude-sessions@laptop"];

    /// The names of all sources, as the program itself says them to somebody who does not know them.
    pub(super) fn sources(place: &Place) -> Vec<String> {
        let why = place.tell_in_vain(&["--silence", "nobody"]);
        let (_, names) = why.trim_end().split_once("It has ").unwrap();
        names.split(", ").map(str::to_owned).collect()
    }

    fn is(agents: &[Value], status: &str, title: &str) -> bool {
        matches!(agents, [one] if one["status"] == status && one["title"] == title)
    }

    /// A light that somebody can silence in daily use would be worth nothing.
    #[tokio::test]
    async fn without_its_option_nobody_can_silence_a_source() {
        let place = Place::new();
        let program = place.start();
        let cookie = program.open(&place.secret()).await;
        assert!(!program.is_drill(&cookie).await);

        let why = place.tell_in_vain(&SILENCE);
        assert!(why.contains("not for a drill"), "{why}");
        let order = json!([{ "source": "claude-sessions@laptop", "silent": true }]);
        for path in ["/drill", "/api/drill", "/api/v1/drill"] {
            for method in [Method::POST, Method::PUT, Method::GET] {
                let status = program.order(&cookie, method, path, &order).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            }
        }
        assert_eq!(place.kept(), ["open.html", "secret"]);

        for (status, shown) in [("busy", "working"), ("idle", "idle")] {
            place.chat(&json!({ "status": status, "name": "Lamp" }));
            program
                .until(&cookie, |agents| is(agents, shown, "Lamp"))
                .await;
        }
    }

    #[tokio::test]
    async fn a_silenced_source_says_nothing_until_it_may_speak_again() {
        let place = Place::new();
        let program = place.start_with(&["--drill"]);
        let cookie = program.open(&place.secret()).await;
        assert!(program.is_drill(&cookie).await);
        // No file does it, so none can be left behind for the next start.
        assert_eq!(place.kept(), ["open.html", "secret"]);
        place.chat(&json!({ "status": "busy", "name": "Lamp" }));
        program
            .until(&cookie, |agents| is(agents, "working", "Lamp"))
            .await;

        let said = place.tell(&SILENCE);
        assert!(said.contains("Silenced: claude-sessions@laptop"), "{said}");
        // The other source tells of each new title. By the second one, this one would have told of the status long ago.
        for title in ["Desk", "Chair"] {
            place.chat(&json!({ "status": "idle", "name": title }));
            program
                .until(&cookie, |agents| is(agents, "working", title))
                .await;
        }
        let said = place.tell(&["--speak", "claude-sessions@laptop"]);
        assert!(
            said.contains("Speaks again: claude-sessions@laptop"),
            "{said}"
        );
        program
            .until(&cookie, |agents| is(agents, "idle", "Chair"))
            .await;
    }

    /// The order needs the secret, as everything else does.
    #[tokio::test]
    async fn a_stranger_cannot_silence_a_source() {
        let place = Place::new();
        let program = place.start_with(&["--drill"]);
        let order = json!([{ "source": "claude-sessions@laptop", "silent": true }]);
        let status = program.order("no=cookie", Method::POST, "/drill", &order);
        assert_eq!(status.await, StatusCode::FORBIDDEN);
        std::fs::write(place.guard().join("secret"), "0".repeat(64)).unwrap();
        let why = place.tell_in_vain(&SILENCE);
        assert!(why.contains("another secret"), "{why}");
    }

    #[tokio::test]
    async fn a_drill_does_not_outlive_the_program() {
        let place = Place::new();
        let why = place.tell_in_vain(&SILENCE);
        assert!(why.contains("has not run OpsFloor"), "{why}");
        let first = place.start_with(&["--drill"]);
        let port = place.port.get();
        let names = sources(&place);
        let orders: Vec<_> = names.iter().flat_map(|name| ["--silence", name]).collect();
        place.tell(&orders);
        drop(first);
        let why = place.tell_in_vain(&SILENCE);
        assert!(why.contains("does not answer"), "{why}");

        let program = place.start();
        // At another port it would have another folder, and so it could know nothing of the first one anyway.
        assert_eq!(place.port.get(), port, "Another program took the port");
        let cookie = program.open(&place.secret()).await;
        assert!(!program.is_drill(&cookie).await);
        place.chat(&json!({ "status": "busy", "name": "Lamp" }));
        program
            .until(&cookie, |agents| is(agents, "working", "Lamp"))
            .await;
    }

    /// Each source that watches this computer, in a program of its own, all at the same time, since each takes the real 45 seconds.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "It takes 45 seconds. The tests of the drill in src show the same with a clock that they set"]
    async fn each_source_can_be_silenced_and_comes_back_by_the_real_clock() {
        let names = {
            let place = Place::new();
            let _program = place.start_with(&["--drill"]);
            sources(&place)
        };
        let mut all = tokio::task::JoinSet::new();
        // Here is no service with cards that could report.
        for name in names.into_iter().filter(|name| name.contains('@')) {
            all.spawn(silence(name));
        }
        while let Some(done) = all.join_next().await {
            done.unwrap();
        }
    }

    async fn silence(name: String) {
        use super::{Duration, Instant};

        let place = Place::new();
        let program = place.start_with(&["--drill"]);
        let cookie = program.open(&place.secret()).await;
        place.chat(&json!({ "status": "busy", "name": "Lamp" }));
        program
            .until(&cookie, |agents| is(agents, "working", "Lamp"))
            .await;
        assert!(program.reports(&cookie).await);

        place.tell(&["--silence", &name]);
        let began = Instant::now();
        while program.reports(&cookie).await {
            assert!(began.elapsed() < Duration::from_secs(47), "{name}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let took = began.elapsed();
        // Its last report was at most 15 seconds before the order.
        assert!(took > Duration::from_secs(29), "{name}: {took:?}");

        place.chat(&json!({ "status": "idle", "name": "Desk" }));
        place.tell(&["--speak", &name]);
        program
            .until(&cookie, |agents| is(agents, "idle", "Desk"))
            .await;
        assert!(program.reports(&cookie).await);
    }
}

/// The source of cards in the program, with a made-up localswim or with none.
mod the_cards {
    use std::{env, sync::Arc};

    use super::{
        COMES_WITHIN, Command, Duration, Instant, Place, Program, TempDir, Value, json,
        made_up::{AGENT, MadeUp, World},
        named,
    };

    const LINK: &str = "claude://claude.ai/epitaxy/local_a-1";

    impl Program {
        pub(super) async fn light(&self, cookie: &str) -> Value {
            let answer = self.get("/api/v1/light").header("cookie", cookie);
            answer.send().await.unwrap().json().await.unwrap()
        }

        /// Gives the first light that is right.
        pub(super) async fn light_until(
            &self,
            cookie: &str,
            is_right: impl Fn(&Value) -> bool,
        ) -> Value {
            let began = Instant::now();
            loop {
                let light = self.light(cookie).await;
                if is_right(&light) {
                    return light;
                }
                assert!(began.elapsed() < COMES_WITHIN, "{light}");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    }

    /// A localswim with a token that Windows takes too.
    pub(super) async fn made_up(world: World) -> Arc<MadeUp> {
        let localswim = MadeUp::start(world).await;
        localswim.start_again(named::TOKEN).await;
        localswim
    }

    #[tokio::test]
    async fn a_card_calls_with_its_agent_and_is_answered() {
        let mut world = World::default();
        world.add_board("One");
        world.add_card("One", "Lamp", "doing");
        world.comment("One", 1, AGENT, &format!("Signed: {LINK}"));
        let localswim = made_up(world).await;
        let mut place = Place::new();
        place.more = named::name(place.folder.path(), &localswim.credential());
        let program = place.start();
        let cookie = program.open(&place.secret()).await;
        place.chat(&json!({ "status": "busy", "hostSessionId": "local_a-1" }));
        program
            .until(
                &cookie,
                |agents| matches!(agents, [one] if one["ticket"]["number"] == "#0001"),
            )
            .await;
        program
            .light_until(&cookie, |light| light["state"] == "calm")
            .await;

        localswim.change(|world| {
            let call = format!("Needs Terry: Pick a name.\nSigned: {LINK}");
            world.comment("One", 1, AGENT, &call);
            world.move_card("One", 1, "any-name");
        });
        let light = program
            .light_until(&cookie, |light| light["state"] == "on")
            .await;
        let agent = &program.agents(&cookie).await[0]["id"];
        assert_eq!(light["calls"].as_array().unwrap().len(), 1, "{light}");
        assert_eq!(&light["calls"][0]["agent"], agent);
        assert_eq!(light["calls"][0]["what"], "Pick a name.");
        assert_eq!(light["calls"][0]["answer_url"], LINK);

        localswim.change(|world| world.move_card("One", 1, "doing"));
        program
            .light_until(&cookie, |light| light["state"] == "calm")
            .await;
    }

    #[tokio::test]
    async fn without_localswim_the_agents_are_there_and_the_light_cannot_tell() {
        let place = Place::new();
        let program = place.start();
        let cookie = program.open(&place.secret()).await;
        place.chat(&json!({ "status": "busy" }));
        program
            .until(
                &cookie,
                |agents| matches!(agents, [one] if one["status"] == "working"),
            )
            .await;
        // The other source of this computer may take longer than the one that found the agent.
        let light = program
            .light_until(&cookie, |light| {
                matches!(light["gaps"].as_array().unwrap().as_slice(), [gap] if gap["watched"] == "cards")
            })
            .await;
        assert_eq!(light["state"], "unknown");
        assert!(program.reports(&cookie).await);
    }

    /// A test runs once more, on a computer that has a localswim of its own, as an agent's host and the person's laptop do.
    #[tokio::test]
    async fn the_localswim_of_this_computer_is_never_asked() {
        let own = made_up(World::default()).await;
        let folder = TempDir::new().unwrap();
        let mut again = Command::new(env::current_exe().unwrap());
        again
            .args(["--exact", "it_has_every_source"])
            .envs(named::name(folder.path(), &own.credential()));
        let output = tokio::task::spawn_blocking(move || again.output().unwrap())
            .await
            .unwrap();
        let said = String::from_utf8(output.stdout).unwrap();
        assert!(said.contains("1 passed"), "{said}");
        assert_eq!(own.asked(), [""; 0]);

        // A program that is told of it does ask, so the silence above says something.
        let mut place = Place::new();
        place.more = named::name(place.folder.path(), &own.credential());
        let _program = place.start();
        let began = Instant::now();
        while own.asked().is_empty() {
            assert!(began.elapsed() < COMES_WITHIN, "It is never asked");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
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
