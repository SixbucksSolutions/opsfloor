//! The check that keeps private data out of the recordings, and the proof that it finds some.
//!
//! Every planted value is made up. None of them belongs to anybody.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]

use opsfloor_recordings::clean;
use opsfloor_recordings::schema::{self, Finding};
use opsfloor_recordings::{folder, patterns};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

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
    let copy = scratch.0.join("alone.jsonl");
    let clean = fs::read_to_string(folder().join("windows/alone.jsonl")).unwrap();
    fs::write(&copy, &clean).unwrap();
    assert_eq!(schema::check_folder(&scratch.0).unwrap(), []);
    fs::write(&copy, format!("{clean}{line}\n")).unwrap();
    schema::check_folder(&scratch.0).unwrap()
}

#[test]
fn recordings_hold_nothing_private() {
    for system in ["windows", "linux"] {
        for name in schema::NAMES {
            assert!(
                folder()
                    .join(system)
                    .join(format!("{name}.jsonl"))
                    .is_file(),
                "There is no {system}/{name}"
            );
        }
    }
    assert_eq!(schema::check_folder(&folder()).unwrap(), []);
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
fn a_file_that_is_no_recording_fails() {
    let scratch = Scratch::new("file");
    fs::write(scratch.0.join("notes.txt"), "Nothing").unwrap();
    assert_eq!(schema::check_folder(&scratch.0).unwrap().len(), 1);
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
fn the_cleaner_stops_at_what_it_does_not_know() {
    let raw =
        "{\"folder\":\"/x\"}\n{\"ms\":1,\"event\":\"write\",\"json\":{\"status\":\"mquill\"}}";
    let why = clean::recording(false, "alone", raw).unwrap_err();
    assert!(why.contains("/json/status") && !why.contains("mquill"));
}
