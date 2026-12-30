//! Runs the program as Codex does: with JSON on its standard input, in a home of its own.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, and Clippy allows that by itself only inside of a test function"
)]

use std::{
    cell::Cell,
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

/// Gives it the input and closes the pipe. A program that has ended does not read, and that is no mistake, here and in every test below.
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

/// The program MUST keep trying for so long before it gives a note up. It is written here again, so that a shorter limit is a mistake.
const PATIENCE: Duration = Duration::from_secs(3);

/// So often a test tries again what a slow computer has spoiled.
const TRIES: usize = 5;

/// Runs the program until it has left a note, and gives back its process.
///
/// One that ends without a note before its [`PATIENCE`] is over has lost it, however fast the computer is. One that used up its time
/// says only that the computer was slow, so that try does not count.
fn leaves_a_note(home: &Path, run: impl Fn() -> (u32, Output)) -> u32 {
    let there = || notes(home).read().unwrap_or_default();
    let before = there();
    let left = (0..TRIES).find_map(|_| {
        let since = Instant::now();
        let (process, output) = run();
        let took = since.elapsed();
        assert_silent_success(&output);
        let left = there() != before;
        assert!(left || took >= PATIENCE, "It gave up after {took:?}");
        left.then_some(process)
    });
    // Without one, the computer was too slow each time.
    left.unwrap()
}

fn notes(home: &Path) -> Notes {
    Notes::within(home.join(".opsfloor/codex-hook"))
}

#[test]
fn a_note_holds_ids_and_a_moment_and_no_text() {
    let home = tempfile::tempdir().unwrap();
    let before = Timestamp::now().as_millisecond();
    let process = leaves_a_note(home.path(), || run(home.path(), &a_prompt("SECRET-0")));
    let after = Timestamp::now().as_millisecond();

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
    leaves_a_note(home.path(), || {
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
        give(start_by(shell, home.path()), &a_prompt("SECRET-0"))
    });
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
fn a_new_turn_takes_the_place_of_the_one_before_the_last() {
    let home = tempfile::tempdir().unwrap();
    let turn = |id: &str| {
        format!(
            r#"{{"session_id":"{CHAT}","turn_id":"{id}","hook_event_name":"UserPromptSubmit","prompt":"SECRET"}}"#
        )
    };
    let read = || -> Vec<Note> { notes(home.path()).read().unwrap() };
    // Any ID will do for a turn.
    for id in [TURN, SUBAGENT, CHAT] {
        leaves_a_note(home.path(), || run(home.path(), &turn(id)));
        // Two notes of one millisecond have no order, so each is let grow old.
        let newest = read().last().unwrap().at.as_millisecond();
        while Timestamp::now().as_millisecond() <= newest {
            thread::sleep(Duration::from_millis(1));
        }
    }
    let left: Vec<_> = read()
        .iter()
        .map(|note| (note.kind, note.turn.unwrap().to_string()))
        .collect();
    assert_eq!(
        left,
        [
            (Kind::Turn, SUBAGENT.to_owned()),
            (Kind::Turn, CHAT.to_owned())
        ]
    );
}

/// A script of the first turn runs on in the background, and asks when the second turn has begun and its hook is not done yet. It names the
/// first turn, and still waits.
#[test]
fn a_prompt_that_comes_while_a_message_is_heard_stays() {
    let home = tempfile::tempdir().unwrap();
    let message = format!(
        r#"{{"session_id":"{CHAT}","turn_id":"{SUBAGENT}","hook_event_name":"UserPromptSubmit","prompt":"SECRET"}}"#
    );
    let prompt = format!(
        r#"{{"session_id":"{CHAT}","turn_id":"{TURN}","hook_event_name":"PermissionRequest"}}"#
    );
    let mut asked = 0;
    let asks = || -> Vec<Note> {
        let mut notes = notes(home.path()).read().unwrap_or_default();
        notes.retain(|note| note.kind == Kind::Asks);
        notes
    };
    let mut is_heard = false;
    // A slow computer can use up the message's time, and then that try says nothing.
    for _ in 0..TRIES {
        let mut program = start(home.path());
        let (first, rest) = message.split_at(message.len() / 2);
        drop(program.stdin.as_mut().unwrap().write_all(first.as_bytes()));
        leaves_a_note(home.path(), || run(home.path(), &prompt));
        asked += 1;
        let before = asks().last().unwrap().at.as_millisecond();
        while Timestamp::now().as_millisecond() <= before {
            thread::sleep(Duration::from_millis(1));
        }
        assert_silent_success(&give(program, rest).1);
        is_heard = notes(home.path())
            .read()
            .unwrap()
            .iter()
            .any(|note| note.kind == Kind::Turn);
        if is_heard {
            break;
        }
    }
    assert!(is_heard);
    assert_eq!(asks().len(), asked);
}

#[test]
fn a_very_long_command_changes_nothing() {
    let input = a_prompt(&"x".repeat(4_000_000));
    let home = tempfile::tempdir().unwrap();
    leaves_a_note(home.path(), || run(home.path(), &input));
    assert_eq!(notes(home.path()).read().unwrap().len(), 1);
}

/// On a busy computer the input comes late, or in parts. The pause stands for that, and is twice the limit that once lost a note.
///
/// The note's moment is after it, since readers count from there how long Codex can still take to show the prompt.
#[test]
fn an_input_that_comes_slowly_still_leaves_its_note() {
    let input = a_prompt("SECRET-0");
    let home = tempfile::tempdir().unwrap();
    let rest_from = Cell::new(Timestamp::MAX);
    leaves_a_note(home.path(), || {
        let mut program = start(home.path());
        let (first, rest) = input.split_at(input.len() / 2);
        let pipe = program.stdin.as_mut().unwrap();
        drop(pipe.write_all(first.as_bytes()));
        thread::sleep(Duration::from_secs(1));
        rest_from.set(Timestamp::now());
        give(program, rest)
    });
    let made = notes(home.path()).read().unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].thread().to_string(), SUBAGENT);
    assert!(made[0].at.as_millisecond() >= rest_from.get().as_millisecond());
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
    // After 5 seconds Codex would stop it, by our entry. A busy computer adds to the program's own limit, so one try in time is enough.
    let in_time = (0..TRIES).any(|_| {
        let home = tempfile::tempdir().unwrap();
        // Both at the same moment, since each takes the whole limit.
        let took = thread::scope(|scope| {
            ["", r#"{"session_id":"#]
                .map(|begun| scope.spawn(|| waits_in_vain(home.path(), begun)))
                .map(|run| run.join().unwrap())
        });
        assert_eq!(walk(home.path()), []);
        // No computer is so slow or so fast that this could be less.
        assert!(took.iter().all(|took| *took >= PATIENCE), "{took:?}");
        took.iter().all(|took| *took < Duration::from_secs(5))
    });
    assert!(in_time);
}

/// How long the program takes when this is all that ever comes.
fn waits_in_vain(home: &Path, begun: &str) -> Duration {
    let since = Instant::now();
    let mut program = start(home);
    let mut input = program.stdin.take().unwrap();
    drop(input.write_all(begun.as_bytes()));
    assert_silent_success(&program.wait_with_output().unwrap());
    drop(input);
    since.elapsed()
}

/// The note is there although Codex never closes the pipe.
#[test]
fn it_needs_no_end_of_the_input() {
    let home = tempfile::tempdir().unwrap();
    leaves_a_note(home.path(), || {
        let mut program = start(home.path());
        let mut input = program.stdin.take().unwrap();
        drop(input.write_all(a_prompt("SECRET-0").as_bytes()));
        let process = program.id();
        let output = program.wait_with_output().unwrap();
        drop(input);
        (process, output)
    });
    assert_eq!(notes(home.path()).read().unwrap().len(), 1);
}
