//! Runs the source on this machine, and prints each report with its time: `watch-codex [<home of Codex> [<folder of the hook's notes>]]`.
//!
//! It sees every Codex thread on the machine. So it prints the whole ID of a thread, which opens it, and no title and no folder.

#![expect(
    clippy::print_stdout,
    reason = "A command talks to the one who runs it"
)]

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use jiff as _;
use notify as _;
use opsfloor_codex::read;
use opsfloor_codex_hook::Notes;
use opsfloor_codex_live as _;
use opsfloor_codex_threads::CodexThreads;
use opsfloor_core::{
    agent::WaitingFor,
    place::{SiteId, SiteKind},
    source::{AgentKind, Facts, Report, Reporter, Source as _, SourceSite, State, reports},
};
use tempfile as _;
use uuid as _;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::INFO)
        .init();
    let mut words = env::args_os().skip(1).map(PathBuf::from);
    let home = words
        .next()
        .or_else(|| env::var_os("CODEX_HOME").map(PathBuf::from))
        .or_else(|| Some(env::home_dir()?.join(".codex")))
        .ok_or("Name the home of Codex")?;
    let notes = words.next().map(Notes::within).or_else(Notes::of_this_user);

    let site = SourceSite {
        id: SiteId::new("here"),
        kind: SiteKind::Other,
        name: "This machine".to_owned(),
    };
    let source = CodexThreads::new(site, home, notes, Box::new(read::open));
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    let mut last = BTreeMap::new();
    while let Some(report) = incoming.recv().await {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        match report.report {
            Report::Snapshot(all) => {
                println!("{now} Snapshot of {}", all.len());
                for facts in &all {
                    println!("{now}   {}", line(facts));
                }
                last = all
                    .into_iter()
                    .map(|facts| (facts.key.clone(), facts))
                    .collect();
            }
            Report::Changed(facts) => {
                let what = match last.get(&facts.key) {
                    None => "Came",
                    Some(before) if line(before) == line(&facts) => "Changed otherwise",
                    Some(_) => "Changed",
                };
                println!("{now} {what} {}", line(&facts));
                last.insert(facts.key.clone(), *facts);
            }
            Report::Gone(key) => {
                last.remove(&key);
                println!("{now} Gone {}", key.lab_id);
            }
            Report::Cards(_) => return Err("This source has no cards".into()),
            Report::Heartbeat => println!("{now} Heartbeat"),
        }
    }
    running.await?
}

fn line(facts: &Facts) -> String {
    let kind = match facts.kind {
        AgentKind::Session => "chat",
        AgentKind::Subagent { .. } => "subagent",
    };
    let does = match facts.state {
        Some(State::Waiting(Some(WaitingFor::Permission))) => "waits for a permission",
        Some(State::Waiting(Some(WaitingFor::Answer))) => "waits for an answer",
        Some(State::Waiting(_)) => "waits",
        Some(State::Working) => "works",
        Some(State::Idle) => "is idle",
        Some(_) => "is unknown",
        None => "says nothing",
    };
    let unseen = if facts.prompts_unseen {
        ", and nobody would see its prompts"
    } else {
        ""
    };
    format!("{} {kind} {does}{unseen}", facts.key.lab_id)
}
