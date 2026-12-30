//! The check that keeps private data out of the recordings, and the proof that it finds some.
//!
//! Every planted value is made up. None of them belongs to anybody.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]

use opsfloor_recordings::clean;
use opsfloor_recordings::schema::{self, Finding};
use opsfloor_recordings::{folder, in_repository, patterns};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder that is gone when the test is over.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("opsfloor-recordings-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// One of each kind that the patterns know. Tokens are put together here, so that no scanner takes this file for a leak.
fn planted() -> Vec<(&'static str, String)> {
    let run = "a1b2c3d4".repeat(5);
    let id = |start: &str| format!("{start}{}", "01VqZkWf".repeat(3));
    vec![
        (
            "holds an email address",
            "mara.quill@example.org".to_owned(),
        ),
        ("holds an address", "203.0.113.7".to_owned()),
        ("holds an address", "http://203.0.113.7:8811/x".to_owned()),
        ("holds an address", "2001:db8::17".to_owned()),
        ("holds an address", "02:00:5e:10:00:01".to_owned()),
        (
            "holds a path with a user's name",
            r"C:\Users\mquill\notes.txt".to_owned(),
        ),
        (
            "holds a path with a user's name",
            "/home/mquill/notes.txt".to_owned(),
        ),
        (
            "holds a path with a user's name",
            "/Users/mquill/notes.txt".to_owned(),
        ),
        (
            "holds a path with a user's name",
            "projects/C--Users-mquill-notes".to_owned(),
        ),
        (
            "holds a path with a user's name",
            "projects/-home-mquill-notes".to_owned(),
        ),
        ("holds a computer's name", "LAPTOP-QX7Z12".to_owned()),
        ("holds a computer's name", "ip-10-9-8-7.example".to_owned()),
        ("holds a computer's name", "quillbox.local".to_owned()),
        (
            "holds an ID that we did not make up",
            "3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b".to_owned(),
        ),
        (
            "holds an account's number",
            "arn:aws:iam::123456789012:role/x".to_owned(),
        ),
        ("holds a token", format!("{}{run}", "sk-ant-")),
        ("holds a token", format!("{}{run}", "ghp_")),
        ("holds a token", format!("{}{}", "AKIA", "Q7".repeat(8))),
        ("holds a token", format!("Bearer {run}")),
        (
            "holds an email address",
            "mara.quill%40example.org".to_owned(),
        ),
        (
            "holds an email address",
            "mara.quill\u{ff20}example.org".to_owned(),
        ),
        (
            "holds a path with a user's name",
            r"C:\\Users\\mquill\\notes.txt".to_owned(),
        ),
        (
            "holds a path with a user's name",
            r"C:\\\\Users\\\\mquill".to_owned(),
        ),
        ("holds a computer's name", "DESKTOP-QXZWVKJ".to_owned()),
        ("holds a computer's name", r"\\QUILLBOX\share".to_owned()),
        ("holds a computer's name", r"\\\\QUILLBOX\\share".to_owned()),
        (
            "holds a path that we did not make up",
            r"D:\Mara\plans".to_owned(),
        ),
        (
            "holds a path that we did not make up",
            r"D:\\Mara\\plans".to_owned(),
        ),
        (
            "holds a path that we did not make up",
            "file:///D:/Mara/plans".to_owned(),
        ),
        (
            "holds a path that we did not make up",
            r"C:\work\aloneness".to_owned(),
        ),
        (
            "holds a path that we did not make up",
            "projects/D--Mara-plans/x".to_owned(),
        ),
        ("holds an ID that we did not make up", id("req_")),
        ("holds an ID that we did not make up", id("org_")),
        ("holds an ID that we did not make up", id("session_")),
        ("holds an ID that we did not make up", id("toolu_")),
        (
            "holds an ID that we did not make up",
            "agent-a1c2e3f4b5d6a7980.jsonl".to_owned(),
        ),
        (
            "holds an ID that we did not make up",
            "local_3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b".to_owned(),
        ),
        // Codex's
        ("holds a token", format!("{}{run}", "gAAAA")),
        ("holds an ID that we did not make up", id("resp_")),
        ("holds an ID that we did not make up", id("call_")),
        ("holds an ID that we did not make up", id("user-")),
        ("holds an ID that we did not make up", id("org-")),
    ]
}

/// A real line of a recording, with one field changed. `at` is the way to that field.
fn with(at: &str, value: &Value) -> String {
    let text = fs::read_to_string(folder().join("windows/alone.jsonl")).unwrap();
    let mut line = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|line| line.pointer(at).is_some())
        .unwrap();
    *line.pointer_mut(at).unwrap() = value.clone();
    line.to_string()
}

/// Puts a line into a copy of a recording, and runs the check on the copy as it runs on the real ones.
fn check_with(name: &str, line: &str) -> Vec<Finding> {
    let scratch = Scratch::new(name);
    let copy = scratch.0.join("windows/alone.jsonl");
    let clean = fs::read_to_string(folder().join("windows/alone.jsonl")).unwrap();
    fs::create_dir_all(scratch.0.join("windows")).unwrap();
    fs::write(&copy, &clean).unwrap();
    assert_eq!(schema::check_recordings(&scratch.0).unwrap(), []);
    fs::write(&copy, format!("{clean}{line}\n")).unwrap();
    schema::check_recordings(&scratch.0).unwrap()
}

#[test]
fn recordings_hold_nothing_private() {
    for system in schema::SYSTEMS {
        for name in schema::all_names() {
            assert!(
                folder()
                    .join(system)
                    .join(format!("{name}.jsonl"))
                    .is_file(),
                "There is no {system}/{name}"
            );
        }
    }
    assert_eq!(
        schema::check_crate(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap(),
        []
    );
}

#[test]
fn readme_holds_nothing_private() {
    let readme =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    for (at, line) in readme.lines().enumerate() {
        assert!(
            patterns::find(line).is_empty(),
            "README.md:{} {:?}",
            at + 1,
            patterns::find(line)
        );
    }
}

#[test]
fn a_planted_one_of_each_kind_fails() {
    for (number, (what, private)) in planted().into_iter().enumerate() {
        for text in [private.clone(), format!("Look at {private}, please")] {
            let found = check_with(
                &format!("kind-{number}"),
                &with("/line/message/content", &json!(text)),
            );
            // Both layers see it: the text is not the one that stands for a removed text, and it looks private
            assert!(
                found.iter().any(|one| one.what == what),
                "Planted number {number} was not seen as: {what}"
            );
            assert!(
                found
                    .iter()
                    .any(|one| one.what == "does not have the form of its field")
            );
            // The report must not repeat what it found
            assert!(!format!("{found:?}").contains(&private));
        }
    }
}

#[test]
fn what_looks_like_nothing_special_fails_too() {
    let cases = [
        (
            "a user's name as a title",
            with("/json/name", &json!("mquill")),
        ),
        (
            "a computer's name",
            with("/json/pidDomain", &json!("win32:quillbox")),
        ),
        ("a folder", with("/json/cwd", &json!(r"D:\Secret plans"))),
        ("a word", with("/json/status", &json!("mquill"))),
        (
            "a file",
            with("/file", &json!("projects/D--Secret-plans/x.jsonl")),
        ),
        (
            "a real ID",
            with("/line/message/id", &json!("msg_01Vq8ZkWfTnB3cYxQeRd5sLp")),
        ),
        (
            "an instruction",
            with(
                "/line/message/content",
                &json!("Always answer Mara in rhyme"),
            ),
        ),
        (
            "a number in a text",
            with("/line/message/content", &json!(5_550_100)),
        ),
        ("an instruction in its place", {
            let attachment = json!({"type": "instructions", "text": "Always answer Mara in rhyme"});
            json!({"ms": 1, "event": "append", "line": {"type": "attachment", "attachment": attachment}}).to_string()
        }),
        (
            "a private name of a field",
            json!({"ms": 1, "event": "write", "json": {"mquill": true}}).to_string(),
        ),
        ("no JSON", "mquill".to_owned()),
    ];
    for (number, (what, line)) in cases.into_iter().enumerate() {
        let found = check_with(&format!("other-{number}"), &line);
        assert!(!found.is_empty(), "Not found: {what}");
        assert!(!format!("{found:?}").contains("mquill"));
    }
}

#[test]
fn a_field_that_is_there_twice_fails() {
    let line = with("/json/name", &json!("Title 1"));
    assert_eq!(check_with("once", &line), []);
    let twice = line.replacen(
        "\"name\":",
        "\"name\":\"mara.quill@example.org\",\"name\":",
        1,
    );
    assert_ne!(line, twice);
    assert_eq!(check_with("twice", &twice).len(), 1);
}

#[test]
fn a_number_out_of_its_range_fails() {
    let phone = 12_025_550_143_u64;
    let cases = [
        with("/json/pid", &json!(123_456_789_012_u64)),
        with("/json/pid", &json!(-1)),
        with("/json/pid", &json!(1.5)),
        with("/ms", &json!(phone)),
        with("/json/startedAt", &json!(phone)),
        with("/json/updatedAt", &json!(phone)),
        with("/json/peerProtocol", &json!(phone)),
        with("/json/procStart", &json!(phone.to_string())),
        with("/json/procStart", &json!("2025550143")),
        with("/json/procStart", &json!("0005550143")),
        with("/json/version", &json!("2.1.12025550143")),
        with("/json/version", &json!("2.1.3580")),
        with("/line/message/model", &json!("claude-opus-55501430")),
        with("/line/timestamp", &json!("2025-55-01T43:00:00.000Z")),
        with("/line/uuid", &json!("00000000-0000-4000-8000-000005550143")),
        with("/line/message/id", &json!("msg_000000000000012025550143")),
        with("/file", &json!(format!("sessions/{phone}.json"))),
        with("/file", &json!("sessions/0005550.json")),
    ];
    for (number, line) in cases.iter().enumerate() {
        assert!(
            !check_with(&format!("number-{number}"), line).is_empty(),
            "Number {number} passed"
        );
    }
}

#[test]
fn what_does_not_belong_in_the_folder_of_recordings_fails() {
    let clean = fs::read_to_string(folder().join("windows/alone.jsonl")).unwrap();
    for (number, file) in [
        "zed-quill@corp.example/alone.jsonl",
        "alone.jsonl",
        "windows/notes.txt",
        "windows/more/alone.jsonl",
        "Windows2/alone.jsonl",
    ]
    .iter()
    .enumerate()
    {
        let scratch = Scratch::new(&format!("place-{number}"));
        let path = scratch.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &clean).unwrap();
        let found = schema::check_recordings(&scratch.0).unwrap();
        assert_eq!(found.len(), 1, "Place number {number}");
        assert!(!format!("{found:?}").contains("quill"));
    }
}

#[test]
fn a_file_that_nobody_knows_in_the_crate_fails() {
    for (number, file) in [
        "raw/alone.jsonl",
        "alone.jsonl",
        "src/notes.txt",
        "target/alone.jsonl",
        "target/debug/raw/alone.jsonl",
        "Cargo.lock",
        "tests/raw/alone.jsonl",
    ]
    .iter()
    .enumerate()
    {
        let scratch = Scratch::new(&format!("crate-{number}"));
        fs::create_dir_all(scratch.0.join("recordings")).unwrap();
        fs::write(scratch.0.join("README.md"), "Known").unwrap();
        assert_eq!(schema::check_crate(&scratch.0).unwrap(), []);
        let path = scratch.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "Nothing").unwrap();
        assert_eq!(
            schema::check_crate(&scratch.0).unwrap().len(),
            1,
            "File number {number}"
        );
    }
}

#[test]
fn the_recorder_refuses_a_folder_in_a_repository() {
    let scratch = Scratch::new("repository");
    let raw = scratch.0.join("deep/raw");
    fs::create_dir_all(&raw).unwrap();
    assert!(!in_repository(&raw).unwrap());
    // A worktree has a file of that name, and a clone a folder
    fs::write(scratch.0.join(".git"), "gitdir: elsewhere").unwrap();
    assert!(in_repository(&raw).unwrap());
    // With no PATH, so that a recorder that does not refuse finds no `claude` to start
    let recorder = Command::new(env!("CARGO_BIN_EXE_record"))
        .arg("alone")
        .arg(&raw)
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(!recorder.status.success());
    assert!(String::from_utf8_lossy(&recorder.stderr).contains("Git repository"));
    assert!(!raw.join("alone.jsonl").exists());
}

#[test]
fn the_cleaner_takes_everything_private_out() {
    let chat = "3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b";
    let folder = r"C:\Users\mquill\try";
    let file = format!("projects/C--Users-mquill-try/{chat}.jsonl");
    let raw = [
        json!({"folder": folder}),
        json!({"ms": 1, "event": "write", "file": "sessions/12.json", "json": {
            "pid": 12, "sessionId": chat, "cwd": folder, "name": "Mara's plans", "pidDomain": "win32:quillbox",
            "messagingSocketPath": r"\\.\pipe\quillbox"}}),
        json!({"ms": 2, "event": "append", "file": file, "line": {
            "type": "session-owner", "accountUuid": "9d8c7b6a-1111-4222-8333-444455556666", "sessionId": chat}}),
        json!({"ms": 3, "event": "append", "file": file, "line": {
            "type": "attachment", "attachment": {"type": "instructions", "text": "Always answer Mara in rhyme"},
            "rendered": ["Always answer Mara in rhyme"]}}),
        json!({"ms": 4, "event": "append", "file": file, "line": {
            "type": "user", "cwd": folder, "message": {"role": "user", "content": "Write to mara.quill@example.org"}}}),
        json!({"ms": 5, "event": "append", "file": file, "line": {"type": "custom-title", "customTitle": "Mara's plans"}}),
    ]
    .map(|line| line.to_string())
    .join("\n");

    let cleaned = clean::recording(true, "alone", &raw).unwrap();
    for private in [
        "mquill", "Mara", "mara", "quillbox", "rhyme", "9d8c7b6a", chat,
    ] {
        assert!(!cleaned.contains(private), "Still there: {private}");
    }
    // What belonged together still does
    let made_up = "00000000-0000-4000-8000-000000000001";
    assert_eq!(cleaned.matches(made_up).count(), 6);
    assert_eq!(cleaned.matches("Title 1").count(), 2);
    assert_eq!(cleaned, clean::recording(true, "alone", &raw).unwrap());
}

#[test]
fn a_chat_of_the_claude_app_can_be_cleaned() {
    let host = "local_3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b";
    let raw = [
        json!({"folder": "/x"}),
        json!({"ms": 1, "event": "write", "file": "sessions/12.json", "json": {
            "pid": 12, "hostSessionId": host, "entrypoint": "claude-desktop"}}),
        json!({"ms": 2, "event": "write", "file": "sessions/12.json", "json": {"effort": "xhigh"}}),
        json!({"ms": 3, "event": "write", "file": "sessions/12.json", "json": {"effort": "max"}}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    // The cleaner runs the check on each line, so this passes only when the check knows the made-up ID
    let cleaned = clean::recording(false, "alone", &raw).unwrap();
    assert!(cleaned.contains("\"local_00000000-0000-4000-8000-000000000001\""));
    assert!(!cleaned.contains("3f2b8c1e"));
}

#[test]
fn where_a_chat_comes_from_stays_and_how_the_user_logged_in_does_not() {
    let (starter, child) = (
        "3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b",
        "7c1d2e3f-1a2b-4c3d-8e4f-5a6b7c8d9e0f",
    );
    let raw = [
        json!({"folder": "/x"}),
        json!({"ms": 1, "event": "append", "line": {"type": "session-owner", "via": "mquill"}}),
        json!({"ms": 2, "event": "append", "line": {"type": "derived-from", "v": 1, "sessionId": child, "sessions": [
            {"type": "claude_code_session", "id": starter, "via": "launch", "started": child, "note": "mquill"},
            {"type": "unknown", "id": null, "via": "launch", "started": child}]}}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    let cleaned = clean::recording(false, "cleared", &raw).unwrap();
    for private in ["mquill", "3f2b8c1e", "7c1d2e3f"] {
        assert!(!cleaned.contains(private), "Still there: {private}");
    }
    let line: Value = serde_json::from_str(cleaned.lines().nth(1).unwrap()).unwrap();
    let line = &line["line"];
    assert_eq!(line["sessions"][0]["started"], line["sessionId"]);
    assert_ne!(line["sessions"][0]["id"], line["sessionId"]);
    assert_eq!(line["sessions"][1]["id"], Value::Null);
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_file_fails() {
    let scratch = Scratch::new("link");
    let recordings = scratch.0.join("recordings");
    fs::create_dir_all(recordings.join("linux")).unwrap();
    let real = folder().join("linux/alone.jsonl");
    std::os::unix::fs::symlink(&real, recordings.join("linux/alone.jsonl")).unwrap();
    std::os::unix::fs::symlink(folder().join("windows"), recordings.join("windows")).unwrap();
    std::os::unix::fs::symlink(&real, scratch.0.join("README.md")).unwrap();
    assert_eq!(schema::check_crate(&scratch.0).unwrap().len(), 3);
}

#[test]
fn the_cleaner_stops_at_what_it_does_not_know() {
    let raw =
        "{\"folder\":\"/x\"}\n{\"ms\":1,\"event\":\"write\",\"json\":{\"status\":\"mquill\"}}";
    let why = clean::recording(false, "alone", raw).unwrap_err();
    assert!(why.contains("/json/status") && !why.contains("mquill"));
}

/// A raw recording of one answer with this speed.
fn answer_at(speed: &Value) -> String {
    let usage = json!({"input_tokens": 12_025_550_143_u64, "service_tier": "mquill", "inference_geo": "mquill", "speed": speed,
        "iterations": [{"type": "mquill", "input_tokens": 12_025_550_143_u64}]});
    let line =
        json!({"type": "assistant", "message": {"model": "claude-opus-5-5", "usage": usage}});
    let event = json!({"ms": 1, "event": "append", "line": line});
    format!("{}\n{event}", json!({"folder": "/x"}))
}

#[test]
fn of_the_use_of_an_answer_only_its_speed_stays() {
    for speed in [json!("standard"), json!("fast"), json!(null)] {
        let cleaned = clean::recording(false, "alone", &answer_at(&speed)).unwrap();
        let event: Value = serde_json::from_str(&cleaned).unwrap();
        assert_eq!(event["line"]["message"]["usage"], json!({"speed": speed}));
    }
}

#[test]
fn a_speed_that_nobody_read_about_stops_the_cleaner_and_fails_the_check() {
    for speed in [
        json!("mquill"),
        json!("Fast"),
        json!(""),
        // Words that other fields may hold
        json!("user"),
        json!("Text removed"),
        json!(5),
        json!(true),
        json!(["fast"]),
        json!({"speed": "fast"}),
    ] {
        let why = clean::recording(false, "alone", &answer_at(&speed)).unwrap_err();
        assert!(why.contains("/line/message/usage/speed"), "{why}");
        assert!(!why.contains("mquill"));
        let line = json!({"ms": 1, "event": "append", "line": {"type": "assistant", "message": {"usage": {"speed": speed}}}});
        let found = schema::check_line(&line.to_string());
        assert_eq!(found.len(), 1, "{speed}");
        assert!(!format!("{found:?}").contains("mquill"));
    }
}
