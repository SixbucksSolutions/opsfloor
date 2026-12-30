//! Runs the program as Codex does: with JSON on its standard input, in a home of its own.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, and Clippy allows that by itself only inside of a test function"
)]

use std::{
    fs,
    io::Write as _,
    path::Path,
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use opsfloor_codex_hook::{Kind, Note, Notes};

const CHAT: &str = "01a2c77d-362f-7753-84a8-9b2d60a051b5";
const SUBAGENT: &str = "01a2c77d-45f5-79c2-bdac-8d7f7fdcd887";
const TURN: &str = "01a2c77d-4621-7212-9526-c739001cb9ea";

/// What Codex 0.180.0 gave for a subagent's prompt on 2026-12-30, with other IDs and texts, and with every field that it can have.
fn a_prompt(command: &str) -> String {
    format!(
        r#"{{"session_id":"{CHAT}","turn_id":"{TURN}","agent_id":"{SUBAGENT}","agent_type":"SECRET-1",
        "transcript_path":"/home/SECRET-2/rollout.jsonl","cwd":"/home/SECRET-3","hook_event_name":"PermissionRequest",
        "model":"SECRET-4","permission_mode":"default","tool_name":"SECRET-5",
        "tool_input":{{"command":"{command}","description":"SECRET-6","session_id":"SECRET-7"}}}}"#
    )
}

const PROGRAM: &str = env!("CARGO_BIN_EXE_opsfloor-codex-hook");

fn start(home: &Path) -> Child {
    start_by(Command::new(PROGRAM), home)
}

fn start_by(mut command: Command, home: &Path) -> Child {
    command
        .env("HOME", home)
        .env("USERPROFILE", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn run(home: &Path, input: &str) -> (u32, Output) {
    give(start(home), input)
}

/// Gives it the input and closes the pipe. A program that has ended does not read, and that is no mistake.
fn give(mut program: Child, input: &str) -> (u32, Output) {
    let process = program.id();
    drop(program.stdin.take().unwrap().write_all(input.as_bytes()));
    (process, program.wait_with_output().unwrap())
}

fn assert_silent_success(output: &Output) {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn notes(home: &Path) -> Notes {
    Notes::within(home.join(".opsfloor/codex-hook"))
}

#[test]
fn a_note_holds_ids_and_a_moment_and_no_text() {
    let home = tempfile::tempdir().unwrap();
    let before = Timestamp::now().as_millisecond();
    let (process, output) = run(home.path(), &a_prompt("SECRET-0"));
    let after = Timestamp::now().as_millisecond();
    assert_silent_success(&output);

    let made = notes(home.path()).read().unwrap();
    let [note] = made.as_slice() else {
        panic!("{made:?}");
    };
    assert!((before..=after).contains(&note.at.as_millisecond()));
    // The whole name, letter by letter, and nothing else on the disk.
    let name = format!(
        "{}.asks.{CHAT}.{SUBAGENT}.{TURN}.{process}.note",
        note.at.as_millisecond()
    );
    let files: Vec<_> = walk(home.path());
    assert_eq!(
        files,
        [
            (".opsfloor".to_owned(), None),
            ("codex-hook".to_owned(), None),
            (name, Some(Vec::new())),
        ]
    );
}

/// Codex starts a hook in PowerShell on Windows, and in this user's shell elsewhere (read in its source at 0.180.0). The input has to
/// get through that shell.
#[test]
fn it_hears_codex_through_a_shell() {
    let home = tempfile::tempdir().unwrap();
    let mut shell;
    if cfg!(windows) {
        shell = Command::new("powershell.exe");
        // The lines that Codex itself puts behind a hook. The path is quoted here alone, since a checkout may be anywhere.
        shell.args(["-NoProfile", "-Command"]).arg(format!(
            "& '{PROGRAM}'\nif ($?) {{ exit 0 }}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}\nexit 1"
        ));
    } else {
        shell = Command::new("sh");
        shell.args(["-c", &format!("'{PROGRAM}'")]);
    }
    let (_, output) = give(start_by(shell, home.path()), &a_prompt("SECRET-0"));
    assert_silent_success(&output);
    let made = notes(home.path()).read().unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].thread().to_string(), SUBAGENT);
}

/// Every folder and file below a folder, with what is in the files.
fn walk(folder: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            found.push((name, None));
            found.extend(walk(&entry.path()));
        } else {
            found.push((name, Some(fs::read(entry.path()).unwrap())));
        }
    }
    found
}

#[test]
fn a_new_turn_takes_the_place_of_the_last_one() {
    let home = tempfile::tempdir().unwrap();
    let turn = |id: &str| {
        format!(
            r#"{{"session_id":"{CHAT}","turn_id":"{id}","hook_event_name":"UserPromptSubmit","prompt":"SECRET"}}"#
        )
    };
    let read = || -> Vec<Note> { notes(home.path()).read().unwrap() };
    assert_silent_success(&run(home.path(), &turn(TURN)).1);
    let first = read();
    assert_eq!(first.len(), 1);
    // Two notes of one millisecond have no order, so the first one is let grow old.
    while Timestamp::now().as_millisecond() <= first[0].at.as_millisecond() {
        thread::sleep(Duration::from_millis(1));
    }
    assert_silent_success(&run(home.path(), &turn(SUBAGENT)).1);
    let second = read();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].kind, Kind::Turn);
    assert_eq!(second[0].turn.unwrap().to_string(), SUBAGENT);
}

#[test]
fn a_very_long_command_changes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let (_, output) = run(home.path(), &a_prompt(&"x".repeat(4_000_000)));
    assert_silent_success(&output);
    assert_eq!(notes(home.path()).read().unwrap().len(), 1);
}

#[test]
fn it_ends_well_when_the_input_makes_no_sense() {
    let home = tempfile::tempdir().unwrap();
    for input in ["", "SECRET", "{", "null", r#"{"session_id":7}"#] {
        assert_silent_success(&run(home.path(), input).1);
    }
    assert_eq!(walk(home.path()), []);
}

#[test]
fn it_ends_well_when_the_folder_cannot_be_made() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".opsfloor"), "A file is in the way").unwrap();
    assert_silent_success(&run(home.path(), &a_prompt("SECRET-0")).1);
}

/// Codex keeps the pipe open and sends nothing, or stops in the middle.
#[test]
fn it_ends_by_itself_when_the_input_never_ends() {
    let home = tempfile::tempdir().unwrap();
    for begun in ["", r#"{"session_id":"#] {
        let mut program = start(home.path());
        let mut input = program.stdin.take().unwrap();
        input.write_all(begun.as_bytes()).unwrap();
        let since = Instant::now();
        let output = program.wait_with_output().unwrap();
        // The program gives itself half a second, and a busy computer adds to that. After five Codex would stop it, by our entry.
        assert!(since.elapsed() < Duration::from_secs(5));
        assert_silent_success(&output);
        drop(input);
    }
    assert_eq!(walk(home.path()), []);
}

/// The note is there although Codex never closes the pipe.
#[test]
fn it_needs_no_end_of_the_input() {
    let home = tempfile::tempdir().unwrap();
    let mut program = start(home.path());
    let mut input = program.stdin.take().unwrap();
    input.write_all(a_prompt("SECRET-0").as_bytes()).unwrap();
    assert_silent_success(&program.wait_with_output().unwrap());
    drop(input);
    assert_eq!(notes(home.path()).read().unwrap().len(), 1);
}
