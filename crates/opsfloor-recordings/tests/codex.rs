//! The recordings of Codex: that nothing private is in them, that a planted piece is found, and that what the README says is so.
//!
//! Every planted value is made up. None of them belongs to anybody.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]

use opsfloor_recordings::codex::{self, Change, Event, FOLDER, NAMES, clean, load};
use opsfloor_recordings::folder;
use opsfloor_recordings::schema::{self, Finding};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CHAT: &str = "01a2b3c4-5d6e-7f80-91a2-b3c4d5e6f708";
const ACCOUNT: &str = "9d8c7b6a-1111-4222-8333-444455556666";

/// A folder that is gone when the test is over.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("opsfloor-codex-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn text(name: &str) -> String {
    fs::read_to_string(folder().join(FOLDER).join(format!("{name}.jsonl"))).unwrap()
}

/// A real line of a recording, with one field changed or added in the object at `at`.
fn with(name: &str, at: &str, field: &str, value: &Value) -> String {
    let mut line = text(name)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|line| line.pointer(at).is_some())
        .unwrap();
    line.pointer_mut(at)
        .and_then(Value::as_object_mut)
        .unwrap()
        .insert(field.to_owned(), value.clone());
    line.to_string()
}

/// Puts a line into a copy of a recording, and runs the check on the copy as it runs on the real ones.
fn check_with(test: &str, line: &str) -> Vec<Finding> {
    let scratch = Scratch::new(test);
    let copy = scratch.0.join(FOLDER).join("allowed.jsonl");
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::write(&copy, text("allowed")).unwrap();
    assert_eq!(schema::check_recordings(&scratch.0).unwrap(), []);
    fs::write(&copy, format!("{}{line}\n", text("allowed"))).unwrap();
    schema::check_recordings(&scratch.0).unwrap()
}

#[test]
fn recordings_hold_nothing_private() {
    for name in NAMES {
        assert!(!load(name).unwrap().is_empty(), "{name}");
    }
    assert_eq!(schema::check_recordings(&folder()).unwrap(), []);
}

#[test]
fn a_planted_piece_of_private_data_is_found() {
    let run = "01VqZkWf".repeat(3);
    let words = "/line/payload/content/0";
    let head = "/line/payload/base_instructions";
    let cases = [
        // The text of a chat, and what may stand in one
        (
            "allowed",
            words,
            "text",
            json!("Tell Mara about the flight"),
        ),
        ("allowed", words, "text", json!(format!("Ask user-{run}"))),
        ("allowed", words, "text", json!(ACCOUNT)),
        ("allowed", words, "text", json!("/home/mquill/try")),
        ("allowed", words, "text", json!(r"C:\Users\mquill\try")),
        ("allowed", head, "text", json!("You are an agent of Mara")),
        (
            "subagents",
            "/line/payload/content/1",
            "encrypted_content",
            json!(format!("gAAAA{run}")),
        ),
        (
            "denied",
            "/line/payload/item",
            "command",
            json!("cat mara.txt"),
        ),
        ("renamed", "/line", "thread_name", json!("Mara's plans")),
        // IDs that nobody made up
        ("allowed", "/line/payload", "id", json!(CHAT)),
        (
            "allowed",
            "/line/payload",
            "id",
            json!(format!("user-{run}")),
        ),
        (
            "denied",
            "/line/payload/item",
            "id",
            json!(format!("call_{run}")),
        ),
        ("allowed", "", "thread", json!(ACCOUNT)),
        // Folders and files
        ("allowed", "/line/payload", "cwd", json!("/home/mquill/try")),
        (
            "denied",
            "/line/payload/item",
            "cwd",
            json!("file:///work/mquill"),
        ),
        (
            "allowed",
            "",
            "file",
            json!(format!(
                "sessions/2026/12/30/rollout-2026-12-30T10-00-00-{CHAT}.jsonl"
            )),
        ),
        ("allowed", "", "file", json!("auth.json")),
        (
            "allowed",
            "/line",
            "timestamp",
            json!("2026-12-30T10:00:00.4155550123Z"),
        ),
        (
            "allowed",
            "/line",
            "timestamp",
            json!("2026-12-30T10:00:00.mquillZ"),
        ),
        // A word that nobody has read, a wide number, a yes where none belongs
        ("allowed", "/line/payload", "originator", json!("mquill")),
        ("allowed", "/line", "ordinal", json!(4_155_550_123_u64)),
        ("allowed", "/line/payload", "cwd", json!(true)),
        // Fields that Codex writes and that the cleaner drops
        ("allowed", "/line/payload", "account_id", json!(ACCOUNT)),
        (
            "allowed",
            "/line/payload",
            "git",
            json!({"repository_url": "https://example.org/mquill"}),
        ),
        ("allowed", "/line/payload", "/home/mquill", json!(1)),
        // Text in a `type` that is no part of the kind of a line
        ("renamed", "/line", "payload", json!({"type": "mquill"})),
        ("allowed", "", "type", json!("mquill")),
        ("allowed", "/line/payload", "type", json!(["mquill"])),
        ("allowed", "/line", "payload", json!([{"type": "mquill"}])),
        (
            "allowed",
            "/line/payload",
            "item",
            json!([{"type": "mquill"}]),
        ),
        ("denied", "/line/payload/item", "type", json!(["mquill"])),
        // Kinds that are not in the list
        ("allowed", "/line", "type", json!("mquill")),
        ("allowed", "", "event", json!("mquill")),
    ];
    for (number, (name, at, field, value)) in cases.iter().enumerate() {
        let line = with(name, at, field, value);
        assert!(!text(name).contains(&line), "Case {number} changes nothing");
        let found = check_with(&format!("planted-{number}"), &line);
        assert!(!found.is_empty(), "Case {number} was not found");
        // The report must not repeat what it found
        let report = format!("{found:?}");
        for private in ["mquill", "Mara", "mara", ACCOUNT, CHAT, &run, "4155550123"] {
            assert!(!report.contains(private), "Case {number} is repeated");
        }
    }
}

#[test]
fn text_in_a_type_that_nobody_compared_is_found() {
    let index = |line: Value| json!({"event": "append", "file": "session_index.jsonl", "line": line, "ms": 1});
    let time = "2026-12-30T10:00:00.000Z";
    let file = &lines(&load("allowed").unwrap())
        .first()
        .unwrap()
        .file
        .clone();
    for (number, line) in [
        index(json!({"thread_name": "Title 1", "type": "mquill"})),
        index(json!({"payload": {"type": "mquill"}, "thread_name": "Title 1"})),
        json!({"event": "append", "file": file, "ms": 1, "line": {
            "payload": {"item": [{"type": "mquill"}], "type": "item_completed/Reasoning"},
            "timestamp": time, "type": "event_msg"}}),
    ]
    .iter()
    .enumerate()
    {
        let found = check_with(&format!("type-{number}"), &line.to_string());
        assert!(!found.is_empty(), "Case {number} was not found");
        assert!(!format!("{found:?}").contains("mquill"));
    }
}

#[test]
fn no_line_is_missing_and_none_is_out_of_order() {
    for name in NAMES {
        let events = load(name).unwrap();
        assert!(events.is_sorted_by_key(|event| event.ms), "{name}");
        let all = lines(&events);
        for file in all.iter().map(|line| &line.file).collect::<BTreeSet<_>>() {
            let own: Vec<_> = all.iter().filter(|line| line.file == *file).collect();
            for (at, line) in own.iter().enumerate() {
                assert_eq!(line.json["ordinal"], at, "{name}");
            }
            assert!(
                own.is_sorted_by_key(|line| line.json["timestamp"].as_str().unwrap()),
                "{name}"
            );
        }
    }
}

#[test]
fn a_field_that_is_there_twice_is_found() {
    let line = with("allowed", "/line", "ordinal", &json!(1));
    let twice = line.replacen(r#""ordinal":1"#, r#""ordinal":4155550123,"ordinal":1"#, 1);
    assert_ne!(line, twice);
    assert_eq!(check_with("twice", &twice).len(), 1);
}

#[test]
fn what_does_not_belong_in_the_folder_is_found() {
    for (number, file) in [
        "codex/linux/mquill.jsonl",
        "codex/linux/allowed.txt",
        "codex/linux/more/allowed.jsonl",
        "codex/mquill/allowed.jsonl",
        "codex/allowed.jsonl",
    ]
    .iter()
    .enumerate()
    {
        let scratch = Scratch::new(&format!("place-{number}"));
        let path = scratch.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text("allowed")).unwrap();
        let found = schema::check_recordings(&scratch.0).unwrap();
        assert_eq!(found.len(), 1, "Place number {number}");
        assert!(!format!("{found:?}").contains("mquill"));
    }
}

/// A raw recording as the recorder writes it, with private data wherever Codex puts some.
fn raw(more: &[Value]) -> String {
    let folder = "/home/mquill/try";
    let run = "01VqZkWf".repeat(3);
    let file = format!("sessions/2026/12/30/rollout-2026-12-30T10-00-00-{CHAT}.jsonl");
    let time = "2026-12-30T10:00:00.000Z";
    let line = |kind: &str, payload: Value| json!({"ms": 2, "event": "append", "file": file, "line": {"timestamp": time, "type": kind, "payload": payload}});
    let mut lines = vec![
        json!({"folder": folder}),
        json!({"ms": 1, "event": "lock", "file": format!("thread-writer-locks/{CHAT}.lock"), "held": true}),
        line(
            "session_meta",
            json!({
                "id": CHAT, "cwd": folder, "originator": "codex_exec", "account_id": ACCOUNT,
                "base_instructions": {"text": "You help Mara Quill"},
                "git": {"repository_url": "https://example.org/mquill/try"}}),
        ),
        line(
            "world_state",
            json!({"full": true, "state": {"agents_md": "Always answer Mara in rhyme"}}),
        ),
        line(
            "response_item",
            json!({
                "type": "message", "role": "user",
                "content": [{"type": "input_text", "text": "Write to mara.quill@example.org"}]}),
        ),
        line(
            "response_item",
            json!({
                "type": "agent_message", "author": "/root",
                "content": [{"type": "encrypted_content", "encrypted_content": format!("gAAAA{run}")}]}),
        ),
        line(
            "response_item",
            json!({
                "type": "custom_tool_call", "name": "exec", "call_id": format!("call_{run}"), "input": "cat /home/mquill/plans"}),
        ),
        line(
            "response_item",
            json!({"type": "custom_tool_call_output", "call_id": format!("call_{run}"), "output": "Mara flies at noon"}),
        ),
        line(
            "event_msg",
            json!({"type": "token_count", "rate_limits": {"plan_type": "quillbox", "user_id": format!("user-{run}")}}),
        ),
        json!({"ms": 3, "event": "append", "file": "session_index.jsonl", "line": {
            "id": CHAT, "thread_name": "Mara's plans", "updated_at": time}}),
        json!({"ms": 4, "event": "status", "thread": CHAT, "status": "idle", "flags": []}),
    ];
    lines.extend_from_slice(more);
    let lines: Vec<_> = lines.iter().map(ToString::to_string).collect();
    lines.join("\n")
}

#[test]
fn the_cleaner_takes_everything_private_out() {
    let cleaned = clean::recording("allowed", &raw(&[])).unwrap();
    for private in [
        "mquill", "Mara", "mara", "quillbox", "rhyme", "noon", "gAAAA", "01VqZkWf", "user-",
        "9d8c7b6a", CHAT,
    ] {
        assert!(!cleaned.contains(private), "Still there: {private}");
    }
    // What belonged together still does: the lock, the file of five lines and more, the name and the status are of one thread
    let made_up = "00000000-0000-4000-8000-000000000001";
    assert!(cleaned.lines().all(|line| line.contains(made_up)));
    assert_eq!(cleaned.matches("call_000000000000000000000002").count(), 2);
    assert_eq!(cleaned.matches("/work/allowed").count(), 1);
    assert_eq!(cleaned.matches("Title 1").count(), 1);
}

#[test]
fn the_cleaner_stops_at_what_it_does_not_know() {
    let append = |line: Value| json!({"ms": 5, "event": "append", "file": "session_index.jsonl", "line": line});
    let in_chat = |kind: &str, payload: Value| {
        json!({
            "ms": 5, "event": "append",
            "file": format!("sessions/2026/12/30/rollout-2026-12-30T10-00-00-{CHAT}.jsonl"),
            "line": {"timestamp": "2026-12-30T10:00:00.000Z", "type": kind, "payload": payload}})
    };
    for (number, line) in [
        in_chat("mquill", json!({})),
        in_chat("event_msg", json!({"type": "mquill"})),
        in_chat(
            "event_msg",
            json!({"type": "item_completed", "item": {"type": "mquill"}}),
        ),
        // A word, an ID, a folder and a number of a known field
        in_chat("session_meta", json!({"originator": "mquill"})),
        in_chat("session_meta", json!({"id": "mquill at home"})),
        in_chat("session_meta", json!({"cwd": "/home/mquill/other"})),
        in_chat(
            "event_msg",
            json!({"type": "task_started", "started_at": 4_155_550_123_u64}),
        ),
        append(json!({"updated_at": "mquill"})),
        // Text in a `type` that is no part of the kind of a line
        append(json!({"id": CHAT, "type": "mquill"})),
        append(json!({"id": CHAT, "payload": {"type": "mquill"}})),
        json!({"ms": 5, "event": "exit", "how": "closed", "type": "mquill"}),
        in_chat("session_meta", json!({"type": ["mquill"]})),
        in_chat("world_state", json!({"type": ["mquill"]})),
        in_chat("world_state", json!([{"type": "mquill"}])),
        in_chat("world_state", json!({"item": [{"type": "mquill"}]})),
        in_chat(
            "event_msg",
            json!({"type": "item_completed/Reasoning", "item": [{"type": "mquill"}]}),
        ),
        in_chat(
            "event_msg",
            json!({"type": "item_completed/Reasoning", "item": {"id": "mquill"}}),
        ),
        in_chat(
            "event_msg",
            json!({"type": "item_completed", "item": {"type": ["mquill"]}}),
        ),
        in_chat("event_msg/token_count", json!({"id": "mquill"})),
        json!({"ms": 5, "event": "mquill"}),
        json!({"ms": 5, "event": "remove", "file": "mquill.json"}),
    ]
    .into_iter()
    .enumerate()
    {
        let why = clean::recording("allowed", &raw(&[line])).unwrap_err();
        assert!(why.starts_with("Line 12: "), "Case {number}: {why}");
        assert!(!why.contains("mquill"), "Case {number}: {why}");
        assert!(!why.contains("4155550123"), "Case {number}: {why}");
    }
}

#[test]
fn the_recorder_refuses_a_folder_in_a_repository() {
    let scratch = Scratch::new("repository");
    fs::write(scratch.0.join(".git"), "gitdir: elsewhere").unwrap();
    // With no PATH, so that a recorder that does not refuse finds no `codex` to start
    let recorder = Command::new(env!("CARGO_BIN_EXE_record-codex"))
        .arg("fast")
        .arg(&scratch.0)
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(!recorder.status.success());
    assert!(!scratch.0.join("fast.jsonl").exists());
    if cfg!(target_os = "linux") {
        assert!(String::from_utf8_lossy(&recorder.stderr).contains("Git repository"));
    }
}

/// The files of a thread, each with its content.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else {
                drop(all.insert(entry.path(), fs::read(entry.path()).unwrap()));
            }
        }
    }
    all
}

#[test]
fn a_replay_leaves_the_files_that_codex_left() {
    for name in NAMES {
        let scratch = Scratch::new(&format!("replay-{name}"));
        let mut lines = BTreeMap::<String, Vec<String>>::new();
        for event in load(name).unwrap() {
            event.apply(&scratch.0).unwrap();
            if let Change::Append { file, line } = event.change {
                lines.entry(file).or_default().push(line.to_string());
            }
        }
        for (file, lines) in lines {
            let written = fs::read_to_string(scratch.0.join(file)).unwrap();
            assert_eq!(written.lines().collect::<Vec<_>>(), lines, "{name}");
        }
    }
}

#[test]
fn a_compressed_thread_has_one_file_and_comes_back_as_it_was() {
    let scratch = Scratch::new("compressed");
    let threads = || -> BTreeMap<PathBuf, Vec<u8>> {
        files(&scratch.0)
            .into_iter()
            .filter(|(path, _)| path.starts_with(scratch.0.join("sessions")))
            .collect()
    };
    let (mut before, mut compressed) = (BTreeMap::new(), 0);
    for event in load("compressed").unwrap() {
        if matches!(event.change, Change::Compress { .. }) {
            before = threads();
            event.apply(&scratch.0).unwrap();
            let after = threads();
            assert_eq!(after.len(), 1);
            assert!(after.keys().all(|path| path.extension().unwrap() == "zst"));
            compressed += 1;
        } else {
            event.apply(&scratch.0).unwrap();
        }
    }
    assert_eq!(compressed, 1);
    assert_eq!(threads(), before);
}

/// A line of a thread's file, with its kind and the moment in which it came.
struct Line {
    ms: u64,
    file: String,
    kind: String,
    json: Value,
}

fn lines(events: &[Event]) -> Vec<Line> {
    events
        .iter()
        .filter_map(|event| match &event.change {
            Change::Append { file, line } => Some(Line {
                ms: event.ms,
                file: file.clone(),
                kind: codex::kind_of(line)?,
                json: line.clone(),
            }),
            _ => None,
        })
        .collect()
}

fn of_kind<'lines>(lines: &'lines [Line], kind: &str) -> Vec<&'lines Line> {
    lines.iter().filter(|line| line.kind == kind).collect()
}

fn step(events: &[Event], name: &str) -> u64 {
    events
        .iter()
        .find(|event| matches!(&event.change, Change::Step { step } if step == name))
        .unwrap()
        .ms
}

fn asked(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event.change, Change::Asked { .. }))
        .count()
}

const COMMAND: &str = "event_msg/item_completed/CommandExecution";
const CALL: &str = "response_item/custom_tool_call";
const OUTPUT: &str = "response_item/custom_tool_call_output";
const TURN: &str = "event_msg/task_started";
const END: &str = "event_msg/task_complete";
const SETTINGS: &str = "event_msg/thread_settings_applied";

#[test]
fn who_answers_a_prompt_shows_in_two_fields_and_in_the_reviewers_thread() {
    for (name, policy, reviewer, prompts) in [
        ("allowed", "untrusted", "user", 1),
        ("asks-anyway", "untrusted", "auto_review", 1),
        ("reviewed", "on-request", "auto_review", 0),
        ("refused", "on-request", "auto_review", 0),
        ("subagent-asks-anyway", "untrusted", "auto_review", 1),
        ("subagent-reviewed", "on-request", "auto_review", 0),
        // Nobody is there who could answer
        ("exec", "on-request", "user", 0),
    ] {
        let events = load(name).unwrap();
        let all = lines(&events);
        let chat = &all.first().unwrap().file;
        for (kind, at) in [
            ("turn_context", "/payload"),
            (SETTINGS, "/payload/thread_settings"),
        ] {
            let line = of_kind(&all, kind)
                .into_iter()
                .find(|line| line.file == *chat)
                .unwrap();
            let fields = line.json.pointer(at).unwrap();
            assert_eq!(fields["approval_policy"], policy, "{name}");
            assert_eq!(fields["approvals_reviewer"], reviewer, "{name}");
        }
        assert_eq!(asked(&events), prompts, "{name}");
        let is_reviewer = |line: &Line| line.json["payload"]["thread_source"] == "guardian_review";
        assert_eq!(
            all.iter().any(is_reviewer),
            ["reviewed", "refused", "subagent-reviewed"].contains(&name),
            "{name}"
        );
    }
}

#[test]
fn after_a_long_wait_the_output_says_that_it_is_over_and_after_a_short_one_only_the_end() {
    let events = load("allowed").unwrap();
    let all = lines(&events);
    let allowed = step(&events, "allow");
    let [output] = of_kind(&all, OUTPUT)[..] else {
        panic!("There is not one output");
    };
    let [command] = of_kind(&all, COMMAND)[..] else {
        panic!("There is not one command");
    };
    let call = of_kind(&all, CALL).first().unwrap().ms;
    assert!(allowed - call > 60_000);
    // The count of tokens still follows the call, and then nothing is written while the prompt waits
    assert!(
        all.iter()
            .all(|line| line.ms < call + 1000 || line.ms >= allowed)
    );
    assert!((allowed..allowed + 1000).contains(&output.ms));
    assert!(command.ms > output.ms + 15_000);

    let events = load("allowed-soon").unwrap();
    let all = lines(&events);
    let allowed = step(&events, "allow");
    let next = all.iter().find(|line| line.ms >= allowed).unwrap();
    assert!(next.ms > allowed + 15_000);
    assert_eq!(next.kind, COMMAND);
}

#[test]
fn what_a_person_denies_has_an_end_on_file_and_what_the_reviewer_refuses_has_none() {
    let all = lines(&load("denied").unwrap());
    let [command] = of_kind(&all, COMMAND)[..] else {
        panic!("There is not one command");
    };
    assert_eq!(command.json["payload"]["item"]["status"], "declined");

    let events = load("refused").unwrap();
    let all = lines(&events);
    assert_eq!(of_kind(&all, CALL).len(), 2);
    assert_eq!(of_kind(&all, OUTPUT).len(), 2);
    assert!(of_kind(&all, COMMAND).is_empty());
    let waits =
        |event: &Event| matches!(&event.change, Change::Status { flags, .. } if !flags.is_empty());
    assert!(!events.iter().any(waits));
}

#[test]
fn the_reviewer_has_a_thread_of_its_own_and_keeps_it() {
    for (name, reviews) in [("reviewed", 1), ("refused", 2)] {
        let events = load(name).unwrap();
        let all = lines(&events);
        let heads = of_kind(&all, "session_meta");
        let [chat, reviewer] = heads[..] else {
            panic!("There are not two threads in {name}");
        };
        let head = &reviewer.json["payload"];
        assert_eq!(head["thread_source"], "guardian_review");
        assert_eq!(head["source"]["subagent"]["other"], "guardian");
        assert_eq!(head["parent_thread_id"], chat.json["payload"]["id"]);
        let turns = of_kind(&all, TURN)
            .into_iter()
            .filter(|line| line.file == reviewer.file)
            .count();
        assert_eq!(turns, reviews, "{name}");
        // The chat's own file says when the reviewer has decided
        let decided = of_kind(&all, "event_msg/raw_response_completed");
        assert_eq!(decided.len(), reviews, "{name}");
        assert!(
            decided
                .iter()
                .all(|line| line.file == chat.file && line.json["payload"]["guardian"].is_object())
        );
    }
}

fn turn_of(line: &Line) -> String {
    let id = line.json.pointer("/payload/turn_id").unwrap();
    id.as_str().unwrap().to_owned()
}

#[test]
fn a_prompt_of_a_subagent_is_told_by_the_same_signs() {
    let all = lines(&load("subagent-reviewed").unwrap());
    let source = |line: &Line| line.json["payload"]["thread_source"].clone();
    let head = |wanted: &str| {
        let heads = of_kind(&all, "session_meta");
        heads
            .into_iter()
            .find(|line| source(line) == wanted)
            .unwrap()
    };
    let (subagent, reviewer) = (head("subagent"), head("guardian_review"));
    // The reviewer's parent is the thread that waits, and not the chat at the top
    assert_eq!(
        reviewer.json["payload"]["parent_thread_id"],
        subagent.json["payload"]["id"]
    );
    let decided = of_kind(&all, "event_msg/raw_response_completed");
    assert!(decided.iter().any(|line| line.file == subagent.file));

    let events = load("subagent-asks-anyway").unwrap();
    let all = lines(&events);
    let subagent = of_kind(&all, "session_meta")
        .into_iter()
        .find(|line| source(line) == "subagent")
        .unwrap();
    let waits: Vec<_> = events
        .iter()
        .filter_map(|event| match &event.change {
            Change::Asked { thread } => Some(thread.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(waits, [subagent.json["payload"]["id"].as_str().unwrap()]);
}

/// The turns of a thread's file that have begun, and those that have come to an end of some kind.
fn turns(lines: &[Line], file: &str) -> (Vec<String>, Vec<String>) {
    let ids = |kinds: &[&str]| {
        lines
            .iter()
            .filter(|line| line.file == file && kinds.contains(&line.kind.as_str()))
            .map(turn_of)
            .collect()
    };
    (ids(&[TURN]), ids(&[END, "event_msg/turn_aborted"]))
}

#[test]
fn a_killed_turn_never_ends_and_every_other_one_does() {
    for name in NAMES {
        let all = lines(&load(name).unwrap());
        for file in all.iter().map(|line| &line.file).collect::<BTreeSet<_>>() {
            let (begun, ended) = turns(&all, file);
            if name == "killed" {
                // The chat's first turn and the subagent's only one
                assert_eq!(begun.len(), ended.len() + 1);
                assert!(!ended.contains(begun.first().unwrap()));
            } else {
                assert_eq!(begun, ended, "{name}");
            }
        }
    }
}

#[test]
fn an_interrupted_turn_says_so_at_once_and_its_command_ends_later() {
    let events = load("interrupted").unwrap();
    let all = lines(&events);
    let stopped = step(&events, "interrupt");
    let [aborted] = of_kind(&all, "event_msg/turn_aborted")[..] else {
        panic!("There is not one interrupted turn");
    };
    assert!((stopped..stopped + 1000).contains(&aborted.ms));
    assert_eq!(aborted.json["payload"]["reason"], "interrupted");
    let [command] = of_kind(&all, COMMAND)[..] else {
        panic!("There is not one command");
    };
    assert!(command.ms >= step(&events, "close"));
}

#[test]
fn a_subagent_can_begin_with_a_copy_of_its_parents_history() {
    let mut copies = 0;
    for name in [
        "killed",
        "subagent-asks",
        "subagent-asks-anyway",
        "subagent-message",
        "subagent-reviewed",
        "subagents",
    ] {
        let all = lines(&load(name).unwrap());
        let chat = &all.first().unwrap().file;
        for file in all.iter().map(|line| &line.file).collect::<BTreeSet<_>>() {
            let own: Vec<_> = all.iter().filter(|line| line.file == *file).collect();
            let head = &own.first().unwrap().json["payload"];
            assert!(file.contains(head["id"].as_str().unwrap()), "{name}");
            assert_eq!(head["parent_thread_id"].is_string(), file != chat, "{name}");
            let Some(start) = head["subagent_history_start_ordinal"].as_u64() else {
                // Then there is no copy
                let heads = own.iter().filter(|line| line.kind == "session_meta");
                assert_eq!(heads.count(), 1, "{name}");
                continue;
            };
            copies += 1;
            let (copied, own) = own.split_at(usize::try_from(start).unwrap());
            assert_eq!(copied[1].json["payload"]["id"], head["parent_thread_id"]);
            let ids = |lines: &[&Line]| -> BTreeSet<String> {
                lines
                    .iter()
                    .copied()
                    .filter(|line| line.kind == TURN)
                    .map(turn_of)
                    .collect()
            };
            // Calls are copied, and finished items are not
            assert!(copied.iter().any(|line| line.kind.contains("_call")));
            assert!(
                !copied
                    .iter()
                    .any(|line| line.kind.contains("item_completed"))
            );
            assert!(!ids(copied).is_empty() && !ids(own).is_empty());
            assert!(ids(copied).is_disjoint(&ids(own)), "{name}");
            assert!(copied.last().unwrap().ms < copied[0].ms + 1000, "{name}");
        }
    }
    assert_eq!(copies, 5);
}

#[test]
fn a_question_ends_the_turn_or_waits() {
    let events = load("question").unwrap();
    let all = lines(&events);
    let question = |line: &&Line| line.json["payload"]["item"]["questions"].is_array();
    let [question] = all.iter().filter(question).collect::<Vec<_>>()[..] else {
        panic!("There is not one question");
    };
    assert_eq!(question.json["payload"]["item"]["delivery"], "async");
    assert_eq!(asked(&events), 0);
    // The turn is over before the person answers, with a prompt as any other
    let end = of_kind(&all, END).first().unwrap().ms;
    let second = events
        .iter()
        .filter(|event| matches!(&event.change, Change::Step { step } if step == "prompt"))
        .nth(1)
        .unwrap();
    assert!(end < second.ms);

    let events = load("question-waits").unwrap();
    let all = lines(&events);
    let waits = |event: &Event| matches!(&event.change, Change::Status { flags, .. } if flags.iter().any(|flag| flag == "waitingOnUserInput"));
    assert!(events.iter().any(waits));
    assert_eq!(asked(&events), 1);
    let answered = of_kind(&all, "retained_context/verified_answer");
    assert_eq!(answered.len(), 1);
    assert!(
        answered
            .iter()
            .all(|line| line.ms >= step(&events, "answer"))
    );
}

const MESSAGE: &str = "event_msg/item_completed/UserMessage";

#[test]
fn only_a_message_of_a_person_is_a_user_message() {
    let mut from_agents = 0;
    for name in NAMES {
        let all = lines(&load(name).unwrap());
        for file in all.iter().map(|line| &line.file).collect::<BTreeSet<_>>() {
            let own: Vec<_> = all.iter().filter(|line| line.file == *file).collect();
            let head = &own.first().unwrap().json["payload"];
            let has_parent = head["parent_thread_id"].is_string();
            let has_message = own.iter().any(|line| line.kind == MESSAGE);
            assert_eq!(has_message, !has_parent, "{name}");
            if head["thread_source"] == "subagent" {
                from_agents += own
                    .iter()
                    .filter(|line| line.kind == "response_item/agent_message")
                    .count();
            }
        }
    }
    assert!(from_agents > 0);
}

#[test]
fn a_message_to_a_working_subagent_starts_no_turn() {
    let all = lines(&load("subagent-message").unwrap());
    let subagent = &of_kind(&all, "session_meta")
        .into_iter()
        .find(|line| line.json["payload"]["thread_source"] == "subagent")
        .unwrap()
        .file;
    // Its task and then the message, both in the one turn of its own, which comes after the copied one
    let count = |kind: &str| {
        of_kind(&all, kind)
            .iter()
            .filter(|line| line.file == *subagent)
            .count()
    };
    assert_eq!(count("response_item/agent_message"), 2);
    assert_eq!(count(TURN), 2);
}

#[test]
fn no_line_that_ends_a_question_names_it() {
    for (name, end) in [
        ("question", Some(MESSAGE)),
        ("question-ignored", Some(MESSAGE)),
        ("question-steered", Some(MESSAGE)),
        ("question-stopped", Some("event_msg/turn_aborted")),
        ("question-closed", None),
    ] {
        let all = lines(&load(name).unwrap());
        let asked = all
            .iter()
            .position(|line| line.json["payload"]["item"]["delivery"] == "async")
            .unwrap();
        // It has the ID of a call whose name is always the same
        let (before, after) = all.split_at(asked + 1);
        let question = before.last().unwrap();
        let id = question.json["payload"]["item"]["id"].as_str().unwrap();
        let is_call = |line: &Line| {
            let call = &line.json["payload"];
            call["name"] == "request_user_input_async" && call["call_id"] == id
        };
        assert!(before.iter().any(is_call), "{name}");
        // After it, only the output of that call names it, and comes at once
        let naming: Vec<_> = after
            .iter()
            .filter(|line| line.json.to_string().contains(id))
            .collect();
        let [output] = naming[..] else {
            panic!("Not one line names the question in {name}");
        };
        assert_eq!(output.kind, "response_item/function_call_output", "{name}");
        assert!(output.ms < question.ms + 1000, "{name}");

        let ended = after
            .iter()
            .find(|line| [MESSAGE, "event_msg/turn_aborted"].contains(&line.kind.as_str()));
        assert_eq!(ended.map(|line| line.kind.as_str()), end, "{name}");
        // An answer into a turn that still runs starts no new one
        let turns = of_kind(after, TURN).len();
        assert_eq!(
            turns,
            usize::from(["question", "question-ignored"].contains(&name)),
            "{name}"
        );
    }
}

#[test]
fn the_speed_is_in_the_settings() {
    for (name, speeds) in [
        ("fast", &["priority"][..]),
        ("standard", &["default"]),
        ("renamed", &["priority", "default"]),
    ] {
        let all = lines(&load(name).unwrap());
        let seen: Vec<_> = of_kind(&all, SETTINGS)
            .into_iter()
            .map(|line| line.json["payload"]["thread_settings"]["service_tier"].clone())
            .collect();
        assert_eq!(seen, speeds, "{name}");
    }
}

#[test]
fn a_name_is_in_the_index_and_nowhere_else() {
    let mut names = Vec::new();
    for event in load("renamed").unwrap() {
        if let Change::Append { file, line } = &event.change {
            if file == "session_index.jsonl" {
                names.push(line["thread_name"].clone());
            } else {
                assert!(!line.to_string().contains("Title"));
            }
        }
    }
    assert_eq!(names, ["Title 1", "Title 2"]);
}

#[test]
fn a_lock_file_goes_when_a_chat_is_closed_and_stays_when_it_is_killed() {
    for name in NAMES {
        // Each thread's lock: whether it is held, or nothing when its file is gone
        let mut locks = BTreeMap::new();
        for event in load(name).unwrap() {
            match event.change {
                Change::Lock { file, held } => drop(locks.insert(file, Some(held))),
                Change::Remove { file } => drop(locks.insert(file, None)),
                Change::Exit { how } if how == "killed" => {}
                Change::Exit { .. } => {
                    assert!(!locks.values().any(|held| *held == Some(true)), "{name}");
                }
                Change::Start { .. } if name == "killed" && !locks.is_empty() => {
                    assert_eq!(
                        locks.values().copied().collect::<Vec<_>>(),
                        [Some(false); 2]
                    );
                }
                _ => {}
            }
        }
        // One stayed in `subagents`, free, though the program had ended in order
        let left = locks.values().filter(|held| held.is_some()).count();
        assert_eq!(left, usize::from(name == "subagents"), "{name}");
    }
}
