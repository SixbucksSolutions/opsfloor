//! Runs the hook as Codex does, 20 times in each way, and says how long it took.
//!
//! ```text
//! cargo run --release -p opsfloor-codex-hook --example as-codex -- <path of the built program>
//! ```
//!
//! Codex starts a hook in the shell that it found: PowerShell on Windows, and this user's own elsewhere (read in its source at
//! 0.180.0). The notes go into a throwaway home, so nobody's own folder changes.

#![expect(
    clippy::print_stdout,
    clippy::use_debug,
    reason = "It tells a person what it measured, and is no part of OpsFloor"
)]

use std::{
    env,
    error::Error,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use opsfloor_codex_hook::{Kind, Note, Notes};
use uuid::Uuid;

/// What Codex 0.180.0 gives to the hook of a subagent's prompt, with made-up IDs and texts.
const INPUT: &str = r#"{"session_id":"01a2c77d-362f-7753-84a8-9b2d60a051b5","turn_id":"01a2c77d-4621-7212-9526-c739001cb9ea",
"agent_id":"01a2c77d-45f5-79c2-bdac-8d7f7fdcd887","agent_type":"default","transcript_path":null,"cwd":".",
"hook_event_name":"PermissionRequest","model":"made-up","permission_mode":"default","tool_name":"Bash",
"tool_input":{"command":"echo made-up","description":"May I?"}}"#;

const RUNS: usize = 20;

/// So many other chats have a note when a turn starts, which is when the program looks for old ones.
const OTHERS: u32 = 1000;

/// What stands before the program, for each way to start it.
fn ways() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut ways = vec![("Directly", Vec::new())];
    if cfg!(windows) {
        ways.extend([
            (
                "In Windows PowerShell",
                vec!["powershell.exe", "-NoProfile", "-Command"],
            ),
            (
                "In PowerShell 7",
                vec!["pwsh.exe", "-NoProfile", "-Command"],
            ),
            ("In cmd", vec!["cmd.exe", "/C"]),
        ]);
    } else {
        ways.push(("In sh", vec!["sh", "-c"]));
    }
    ways
}

fn main() -> Result<(), Box<dyn Error>> {
    let program = env::args()
        .nth(1)
        .ok_or("Give it the path of the built program")?;
    // A shell would take a space for the end of the program's name.
    if program.contains(' ') || !Path::new(&program).is_file() {
        return Err("The path has to be that of a file, and without a space".into());
    }
    let turn = INPUT.replace(Kind::Asks.event(), Kind::Turn.event());
    let mut tries: Vec<_> = ways()
        .into_iter()
        .map(|(name, before)| (name, before, INPUT))
        .collect();
    tries.push(("Directly, for a turn, beside 1000 notes", Vec::new(), &turn));
    for (name, before, input) in tries {
        let home = tempfile::tempdir()?;
        let notes = Notes::within(home.path().join(".opsfloor/codex-hook"));
        if input == turn {
            for other in 0..OTHERS {
                notes.leave(&Note {
                    at: Timestamp::now(),
                    kind: Kind::Turn,
                    chat: Uuid::from_u128(other.into()),
                    subagent: None,
                    turn: None,
                    process: other,
                })?;
            }
        }
        let mut times = Vec::new();
        for _ in 0..RUNS {
            match run(&program, &before, input, home.path()) {
                Ok(time) => times.push(time),
                Err(why) => {
                    println!("{name}: {why}");
                    break;
                }
            }
        }
        times.sort_unstable();
        if let (Some(least), Some(middle), Some(most)) =
            (times.first(), times.get(times.len() / 2), times.last())
        {
            let notes = notes.read()?;
            println!(
                "{name}: {} runs, {least:.1?} at the least, {middle:.1?} in the middle, {most:.1?} at the most. {} notes, such as {}",
                times.len(),
                notes.len(),
                notes
                    .last()
                    .map_or_else(|| "none".to_owned(), ToString::to_string),
            );
        }
    }
    Ok(())
}

/// One run, and how long it took until Codex would go on.
fn run(
    program: &str,
    before: &[&str],
    json: &str,
    home: &Path,
) -> Result<Duration, Box<dyn Error>> {
    let mut command = if let [shell, options @ ..] = before {
        let mut command = Command::new(shell);
        command.args(options);
        command
    } else {
        Command::new(program)
    };
    if before.last() == Some(&"-Command") {
        // The lines that Codex itself puts behind a hook.
        command.arg(format!(
            "{program}\nif ($?) {{ exit 0 }}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}\nexit 1"
        ));
    } else if !before.is_empty() {
        command.arg(program);
    }
    let since = Instant::now();
    let mut child = command
        .env("HOME", home)
        .env("USERPROFILE", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(json.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    let time = since.elapsed();
    if output.status.success() && output.stdout.is_empty() && output.stderr.is_empty() {
        Ok(time)
    } else {
        Err(format!("It did not end in silence and with success: {output:?}").into())
    }
}
