//! Both labs on one floor, with a Codex that is made up: its locks are real, its hook's notes are, and the lines of its threads have the form that
//! Codex 0.180.0 writes (`opsfloor-recordings` has whole ones).

use std::{
    env, fs,
    io::{BufRead as _, stdin},
    path::Path,
};

use opsfloor_codex_hook::Kind;
use uuid::Uuid;

use super::{
    BufReader, Child, Command, Duration, Place, Stdio, Value,
    codex::{Codex, id_from, lock, now},
    json, named,
    the_cards::made_up,
};
use crate::made_up::World;

/// Tells the test that is started as a stand-in for Codex which lock to hold.
const LOCK: &str = "OPSFLOOR_STAND_IN_LOCK";

/// A program that has a thread open. It is this very test program, which runs [`stand_in`] alone.
struct Holder(Child);

impl Holder {
    /// It has the lock when this is back.
    fn start(lock_file: &Path) -> Self {
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "both_labs::stand_in", "--ignored", "--nocapture"])
            .env(LOCK, lock_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(lines.any(|line| line.unwrap().ends_with("Holds it")));
        Self(child)
    }
}

impl Drop for Holder {
    /// A kill, after which the file of the lock is still there.
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

/// Not a test: [`Holder::start`] runs it in a process of its own.
#[test]
#[ignore = "It is the stand-in for Codex, and other tests start it"]
fn stand_in() {
    let Some(file) = env::var_os(LOCK) else {
        return;
    };
    let _lock = lock(Path::new(&file));
    println!("Holds it");
    let mut line = String::new();
    stdin().read_line(&mut line).unwrap();
}

/// A place whose home is that of this Codex.
fn place_of(codex: &Codex) -> Place {
    let mut place = Place::new();
    for home in ["HOME", "USERPROFILE"] {
        place.more.push((home, codex.folder.path().into()));
    }
    place
}

/// As Codex does, it says the time to the millisecond. So a note that is made right after it is not older.
fn line(kind: &str, payload: &Value) -> String {
    json!({ "timestamp": now(), "type": kind, "payload": payload }).to_string()
}

/// The first line of a chat's file.
fn chat(id: Uuid) -> String {
    let payload = json!({ "id": id, "session_id": id, "cwd": "/work/lamps", "source": "vscode" });
    line("session_meta", &payload)
}

fn subagent(id: Uuid, chat: Uuid) -> String {
    let spawn = json!({ "parent_thread_id": chat, "agent_path": "/root/lamp", "depth": 1 });
    let payload = json!({
        "id": id, "session_id": chat, "parent_thread_id": chat, "cwd": "/work/lamps", "agent_path": "/root/lamp",
        "thread_source": "subagent", "source": { "subagent": { "thread_spawn": spawn } },
    });
    line("session_meta", &payload)
}

/// A turn begins or ends.
fn turn(kind: &str) -> String {
    line("event_msg", &json!({ "type": kind, "turn_id": "turn" }))
}

fn runs_on(model: &str) -> String {
    let payload =
        json!({ "turn_id": "turn", "cwd": "/work/lamps", "model": model, "effort": "high" });
    line("turn_context", &payload)
}

fn message(text: &str) -> String {
    let item = json!({ "type": "UserMessage", "id": "item", "content": [{ "type": "text", "text": text }] });
    line(
        "event_msg",
        &json!({ "type": "item_completed", "turn_id": "turn", "item": item }),
    )
}

/// A command begins, or its output is there.
fn command(kind: &str) -> String {
    line(
        "response_item",
        &json!({ "type": kind, "call_id": "call", "name": "exec" }),
    )
}

/// Starts a turn in a new chat, as a person's first message does.
fn begin(codex: &Codex, thread: Uuid) {
    for said in [
        chat(thread),
        turn("task_started"),
        runs_on("gpt-6.3-astra"),
        message("Plan the lamps"),
    ] {
        codex.write(thread, &said);
    }
}

fn agent_of(agents: &[Value], thread: Uuid) -> Option<&Value> {
    let id = thread.to_string();
    agents.iter().find(|agent| agent["lab_id"] == id.as_str())
}

fn does(agents: &[Value], thread: Uuid, status: &str) -> bool {
    agent_of(agents, thread).is_some_and(|agent| agent["status"] == status)
}

/// One chat of Codex from its first message to the death of its program, beside one of Claude.
#[tokio::test]
async fn both_labs_are_in_one_tree_and_a_prompt_of_codex_turns_the_light_on() {
    let codex = Codex::new();
    let localswim = made_up(World::default()).await;
    let mut place = place_of(&codex);
    let folder = place.folder.path().to_owned();
    place
        .more
        .extend(named::name(&folder, &localswim.credential()));
    place.chat(&json!({ "status": "busy", "name": "Desk" }));
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    let is_calm = |light: &Value| light["state"] == "calm";
    program.light_until(&cookie, is_calm).await;

    let thread = id_from(now());
    let app = Holder::start(&codex.lock_file(thread));
    begin(&codex, thread);
    codex.note(Kind::Turn, thread, now());
    let helper = id_from(now());
    let its_app = Holder::start(&codex.lock_file(helper));
    codex.write(helper, &subagent(helper, thread));
    codex.write(helper, &turn("task_started"));
    program
        .until(&cookie, |agents| {
            does(agents, thread, "working") && does(agents, helper, "working")
        })
        .await;

    let agents = program.agents(&cookie).await;
    assert_eq!(agents.len(), 3, "{agents:?}");
    let claude = agents.iter().find(|agent| agent["lab"] == "anthropic");
    assert_eq!(claude.unwrap()["title"], "Desk");
    let of_codex = agent_of(&agents, thread).unwrap();
    assert_eq!(of_codex["lab"], "openai");
    assert_eq!(of_codex["title"], "Plan the lamps");
    assert_eq!(of_codex["model"], "gpt-6.3-astra");
    assert_eq!(of_codex["open_url"], format!("codex://threads/{thread}"));
    assert_eq!(of_codex["site"], claude.unwrap()["site"]);
    let its_helper = agent_of(&agents, helper).unwrap();
    assert_eq!(its_helper["parent"], of_codex["id"]);
    assert_eq!(its_helper["title"], "lamp");

    codex.write(thread, &command("custom_tool_call"));
    codex.note(Kind::Asks, thread, now());
    let light = program
        .light_until(&cookie, |light| light["state"] == "on")
        .await;
    assert_eq!(light["calls"].as_array().unwrap().len(), 1, "{light}");
    let call = &light["calls"][0];
    assert_eq!(call["agent"], of_codex["id"]);
    assert_eq!(call["waiting_for"], "permission");
    assert_eq!(call["answer_url"], of_codex["open_url"]);

    codex.write(thread, &command("custom_tool_call_output"));
    program.light_until(&cookie, is_calm).await;
    let agents = program.agents(&cookie).await;
    assert!(does(&agents, thread, "working"), "{agents:?}");

    // It asks once more, and then its program is killed. Nothing on file says so, and the call has to go all the same.
    codex.write(thread, &command("custom_tool_call"));
    codex.note(Kind::Asks, thread, now());
    program
        .light_until(&cookie, |light| light["state"] == "on")
        .await;
    drop((app, its_app));
    assert!(codex.lock_file(thread).exists(), "It was no orderly end");
    program
        .until(
            &cookie,
            |agents| matches!(agents, [one] if one["lab"] == "anthropic"),
        )
        .await;
    program.light_until(&cookie, is_calm).await;
}

/// The light stays as it is, and names the chat, since it cannot promise more.
#[tokio::test]
async fn a_chat_whose_hook_does_not_run_is_named() {
    let mut codex = Codex::new();
    let place = place_of(&codex);
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    let [quiet, heard] = [id_from(now()), id_from(now())];
    for thread in [quiet, heard] {
        codex.open(thread);
        begin(&codex, thread);
    }
    codex.note(Kind::Turn, heard, now());
    let light = program
        .light_until(&cookie, |light| {
            !light["prompts_unseen"].as_array().unwrap().is_empty()
        })
        .await;
    let agents = program.agents(&cookie).await;
    let id = &agent_of(&agents, quiet).unwrap()["id"];
    assert_eq!(light["prompts_unseen"], json!([id]), "{light}");
    assert_eq!(light["calls"], json!([]));

    codex.write(quiet, &turn("task_complete"));
    program
        .light_until(&cookie, |light| light["prompts_unseen"] == json!([]))
        .await;
}

/// Its source has to report that there is nothing, or the light would be stale on every computer without Codex.
#[tokio::test]
async fn without_codex_everything_of_claude_is_as_before() {
    let localswim = made_up(World::default()).await;
    let mut place = Place::new();
    let folder = place.folder.path().to_owned();
    place
        .more
        .extend(named::name(&folder, &localswim.credential()));
    place.chat(&json!({ "status": "busy", "name": "Desk" }));
    let mut program = place.start();
    let cookie = program.open(&place.secret()).await;
    let light = program
        .light_until(&cookie, |light| light["state"] != "unknown")
        .await;
    assert_eq!(light["state"], "calm");
    assert_eq!(light["prompts_unseen"], json!([]));
    assert!(program.reports(&cookie).await);
    place.chat(&json!({ "status": "waiting", "waitingFor": "permission prompt" }));
    let light = program
        .light_until(&cookie, |light| light["state"] == "on")
        .await;
    assert_eq!(light["gaps"], json!([]), "{light}");
    // It makes none either, or Codex would find a home that is not its own.
    assert!(!place.folder.path().join(".codex").exists());

    program.child.kill().unwrap();
    let said = program.rest.take().unwrap().join().unwrap();
    assert!(said.contains("Codex has no folder at"), "{said}");
}

/// Codex can come while `OpsFloor` runs.
#[tokio::test]
async fn a_codex_that_comes_later_is_seen() {
    let mut codex = Codex::new();
    let place = place_of(&codex);
    let away = codex.folder.path().join("away");
    fs::rename(codex.home(), &away).unwrap();
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    assert!(program.agents(&cookie).await.is_empty());

    fs::rename(&away, codex.home()).unwrap();
    let thread = codex.new_thread();
    program
        .until(&cookie, |agents| does(agents, thread, "working"))
        .await;
}

impl Codex {
    /// Opens a chat, and starts a turn in it that the hook has noted.
    fn new_thread(&mut self) -> Uuid {
        let thread = id_from(now());
        self.open(thread);
        begin(self, thread);
        self.note(Kind::Turn, thread, now());
        thread
    }
}

/// Opens a thread whose file is a pipe that nobody writes into. It holds whoever reads it for ever, as a disk that does not answer does.
#[cfg(unix)]
fn open_a_pipe(codex: &mut Codex) -> Uuid {
    let thread = id_from(now());
    let file = codex.file(thread);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let made = Command::new("mkfifo").arg(file).status();
    assert!(made.unwrap().success());
    codex.open(thread);
    thread
}

/// The source reads 8 files at a time, so nothing is left to read with here. What needs no file goes on, and so does its heartbeat.
#[cfg(unix)]
#[tokio::test]
async fn files_that_hang_hold_up_neither_the_news_nor_the_other_lab() {
    let mut codex = Codex::new();
    let place = place_of(&codex);
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    let hang: Vec<_> = std::iter::repeat_with(|| open_a_pipe(&mut codex))
        .take(9)
        .collect();
    program
        .until(&cookie, |agents| {
            hang.iter().all(|thread| does(agents, *thread, "unknown"))
        })
        .await;

    codex.close(hang[0]);
    program
        .until(&cookie, |agents| agent_of(agents, hang[0]).is_none())
        .await;
    place.chat(&json!({ "status": "busy", "name": "Desk" }));
    program
        .until(&cookie, |agents| {
            agents
                .iter()
                .any(|agent| agent["title"] == "Desk" && agent["status"] == "working")
        })
        .await;
    assert!(program.reports(&cookie).await);
}

/// The same for longer than the floor waits for a heartbeat.
#[cfg(unix)]
#[tokio::test]
#[ignore = "It takes 50 seconds"]
async fn files_that_hang_do_not_make_the_light_stale_by_the_real_clock() {
    let mut codex = Codex::new();
    let place = place_of(&codex);
    let program = place.start();
    let cookie = program.open(&place.secret()).await;
    let thread = open_a_pipe(&mut codex);
    program
        .until(&cookie, |agents| does(agents, thread, "unknown"))
        .await;
    let began = std::time::Instant::now();
    while began.elapsed() < Duration::from_secs(50) {
        assert!(program.reports(&cookie).await, "{:?}", began.elapsed());
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Codex's own silence is told as any other's.
#[tokio::test]
async fn the_source_of_codex_can_be_silenced_in_a_drill() {
    let mut codex = Codex::new();
    let place = place_of(&codex);
    let program = place.start_with(&["--drill"]);
    let cookie = program.open(&place.secret()).await;
    let first = codex.new_thread();
    program
        .until(&cookie, |agents| does(agents, first, "working"))
        .await;

    let said = place.tell(&["--silence", "codex-threads@laptop"]);
    assert!(said.contains("Silenced: codex-threads@laptop"), "{said}");
    let second = codex.new_thread();
    codex.write(first, &turn("task_complete"));
    // The other lab goes on, and by its news this one would have told long ago.
    for title in ["Desk", "Chair"] {
        place.chat(&json!({ "status": "busy", "name": title }));
        program
            .until(&cookie, |agents| {
                agents.iter().any(|agent| agent["title"] == title)
            })
            .await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let agents = program.agents(&cookie).await;
    assert!(does(&agents, first, "working"), "{agents:?}");
    assert!(agent_of(&agents, second).is_none(), "{agents:?}");

    place.tell(&["--speak", "codex-threads@laptop"]);
    program
        .until(&cookie, |agents| {
            does(agents, first, "idle") && does(agents, second, "working")
        })
        .await;
}
