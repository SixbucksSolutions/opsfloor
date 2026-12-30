//! Runs the source on this machine, and prints each report with its time: `watch-sessions [--folders] [<folder of Claude Code>]`.
//!
//! It sees every chat on the machine. So it prints the first characters of an ID and no folder, unless it is told to with
//! `--folders`. The source knows no title. With a folder named, it does not ask `claude agents --json`, which knows only its own.

#![expect(
    clippy::print_stdout,
    reason = "A command talks to the one who runs it"
)]

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use opsfloor_claude_sessions::ClaudeSessions;
use opsfloor_core::{
    agent::WaitingFor,
    place::{SiteId, SiteKind},
    source::{Facts, Report, Reporter, Source as _, SourceSite, State, reports},
};
use serde_json::Value;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::INFO)
        .init();
    let mut with_folders = false;
    let mut claude_folder = None;
    for word in env::args_os().skip(1) {
        if word == "--folders" {
            with_folders = true;
        } else {
            claude_folder = Some(PathBuf::from(word));
        }
    }
    let is_named = claude_folder.is_some();
    let claude_folder = claude_folder
        .or_else(|| env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from))
        .or_else(|| Some(env::home_dir()?.join(".claude")))
        .ok_or("Name the folder of Claude Code")?;

    let site = SourceSite {
        id: SiteId::new("here"),
        kind: SiteKind::Other,
        name: "This machine".to_owned(),
    };
    let mut source = ClaudeSessions::new(site, &claude_folder);
    if is_named {
        source = source.without_list();
    }
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    while let Some(report) = incoming.recv().await {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let show = |what: &str, facts: &Facts| {
            let id = &facts.key.lab_id;
            let mut line = format!("{now} {what} {}: {}", short(id), words(facts.state));
            if let Some(set) = status_set_at(&claude_folder, id) {
                let delay = now.saturating_sub(set.into());
                line = format!("{line}, set {delay} ms before");
            }
            if facts.open_url.is_some() {
                line.push_str(", in the Claude app");
            }
            if let Some(folder) = facts.folder.as_deref().filter(|_| with_folders) {
                line.push_str(", in ");
                line.push_str(folder);
            }
            println!("{line}");
        };
        match report.report {
            Report::Snapshot(all) => {
                println!("{now} Snapshot of {}", all.len());
                for facts in &all {
                    show("  Has", facts);
                }
            }
            Report::Changed(facts) => show("Changed", &facts),
            Report::Gone(key) => println!("{now} Gone {}", short(&key.lab_id)),
            Report::Cards(_) => println!("{now} Cards, which it does not have"),
            Report::Heartbeat => println!("{now} Heartbeat"),
        }
    }
    running.await?
}

/// Enough of an ID to tell two sessions apart.
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

const fn words(state: Option<State>) -> &'static str {
    match state {
        Some(State::Working) => "Working",
        Some(State::Waiting(Some(WaitingFor::Permission))) => "Waiting for permission",
        Some(State::Waiting(Some(WaitingFor::Answer))) => "Waiting for an answer",
        Some(State::Waiting(_)) => "Waiting",
        Some(State::Idle) => "Idle",
        Some(State::Ended) => "Ended",
        Some(State::Unknown) | None => "Unknown",
    }
}

/// When Claude Code set the status, by its own clock, as its status file says.
fn status_set_at(claude_folder: &Path, session: &str) -> Option<u64> {
    fs::read_dir(claude_folder.join("sessions"))
        .ok()?
        .filter_map(|file| {
            let status: Value = serde_json::from_slice(&fs::read(file.ok()?.path()).ok()?).ok()?;
            let is_its = status.get("sessionId")?.as_str()? == session;
            status.get("statusUpdatedAt")?.as_u64().filter(|_| is_its)
        })
        .max()
}
