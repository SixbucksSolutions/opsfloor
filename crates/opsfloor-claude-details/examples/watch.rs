//! Runs the source on this machine's real records, and prints each report with its time.
//!
//!     cargo run --release -p opsfloor-claude-details --example watch -- [--seconds <n>] [--show-texts] [--root <folder>]
//!
//! It sees real chats. So it prints titles, folders and projects only with `--show-texts`, and else only whether there is one. At its
//! end it says how much of the processor and the memory it used.

use std::{
    collections::HashSet,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use jiff::ZonedDateTime;
use opsfloor_claude_details::ClaudeDetails;
use opsfloor_core::{
    agent::{AgentKey, Speed},
    fake::laptop,
    source::{Facts, Report, Reporter, Source as _, reports},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::time::{Instant, sleep_until};

struct Options {
    root: PathBuf,
    how_long: Duration,
    show_texts: bool,
}

impl Options {
    fn read() -> Result<Self, Box<dyn Error>> {
        let mut options = Self {
            root: env::home_dir()
                .ok_or("There is no home folder")?
                .join(".claude"),
            how_long: Duration::from_mins(10),
            show_texts: false,
        };
        let mut arguments = env::args().skip(1);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--show-texts" => options.show_texts = true,
                "--seconds" => {
                    let seconds = arguments.next().ok_or("Say how many seconds")?;
                    options.how_long = Duration::from_secs(seconds.parse()?);
                }
                "--root" => options.root = arguments.next().ok_or("Name the folder")?.into(),
                _ => {
                    return Err(
                        "Usage: watch [--seconds <n>] [--show-texts] [--root <folder>]".into(),
                    );
                }
            }
        }
        Ok(options)
    }

    /// One agent in one line. `is_new` is for a subagent that was not there before.
    fn line(&self, facts: &Facts, is_new: bool) -> String {
        let text = |name: &str, text: &Option<String>| match text {
            Some(text) if self.show_texts => format!("{name} {text:?}"),
            Some(_) => format!("{name} yes"),
            None => format!("{name} no"),
        };
        let or = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".to_owned());
        let parent = facts.parent.as_ref().map_or_else(String::new, |parent| {
            format!("  under {}", short(&parent.key))
        });
        format!(
            "{}{parent}  model {}  effort {}  speed {}  commands {}  {}  {}  {}{}",
            short(&facts.key),
            or(&facts.model),
            or(&facts.effort),
            match facts.speed {
                Some(Speed::Standard) => "standard",
                Some(Speed::Fast) => "fast",
                Some(Speed::Ultrafast) => "ultrafast",
                None => "-",
            },
            facts
                .commands
                .map_or_else(|| "-".to_owned(), |count| count.to_string()),
            text("title", &facts.title),
            text("project", &facts.project),
            text("folder", &facts.folder),
            if is_new {
                self.age(&facts.key)
            } else {
                String::new()
            },
        )
    }

    /// How long ago the note of a subagent was written. For one that came or finished, that is how late this report is.
    fn age(&self, key: &AgentKey) -> String {
        let Some((session, id)) = key.lab_id.split_once('/') else {
            return String::new();
        };
        fs::read_dir(self.root.join("projects"))
            .into_iter()
            .flatten()
            .flatten()
            .find_map(|home| {
                let note = home
                    .path()
                    .join(session)
                    .join("subagents")
                    .join(format!("agent-{id}.meta.json"));
                let written = fs::metadata(note).ok()?.modified().ok()?;
                SystemTime::now().duration_since(written).ok()
            })
            .map_or_else(String::new, |age| {
                format!("  Its note is {} ms old", age.as_millis())
            })
    }
}

/// Enough of an ID to tell agents apart.
fn short(key: &AgentKey) -> String {
    let parts = key.lab_id.split('/');
    let parts: Vec<String> = parts.map(|part| part.chars().take(8).collect()).collect();
    parts.join("/")
}

#[expect(
    clippy::print_stdout,
    reason = "Whoever runs this reads it in the terminal"
)]
fn say(what: &str) {
    println!(
        "{}  {what}",
        ZonedDateTime::now().strftime("%-I:%M:%S%.3f%P")
    );
}

/// How much of the processor and the memory this program used.
fn used() -> Option<String> {
    let me = Pid::from_u32(std::process::id());
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[me]),
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let process = system.process(me)?;
    Some(format!(
        "Used {} ms of processor time, and {} MiB of memory",
        process.accumulated_cpu_time(),
        process.memory() / 1024 / 1024
    ))
}

async fn watch(options: &Options) -> Result<(), Box<dyn Error>> {
    let source = Box::new(ClaudeDetails::new(
        Path::new(&options.root).to_owned(),
        laptop(),
    ));
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let mut running = tokio::spawn(source.run(reporter));
    let end = Instant::now() + options.how_long;
    let mut here = HashSet::<AgentKey>::new();
    say("Started");
    loop {
        let report = tokio::select! {
            report = incoming.recv() => report.ok_or("The source ended")?.report,
            ended = &mut running => {
                ended?.map_err(|why| -> Box<dyn Error> { why })?;
                return Err("The source ended".into());
            }
            () = sleep_until(end) => return Ok(()),
        };
        match report {
            Report::Snapshot(all) => {
                say(&format!("Everything: {} agents", all.len()));
                for facts in &all {
                    say(&format!("  {}", options.line(facts, false)));
                }
                here = all.into_iter().map(|facts| facts.key).collect();
            }
            Report::Changed(facts) => {
                let is_new = here.insert(facts.key.clone());
                let what = if is_new { "New" } else { "Changed" };
                say(&format!("{what}: {}", options.line(&facts, is_new)));
            }
            Report::Gone(key) => {
                here.remove(&key);
                say(&format!("Gone: {}{}", short(&key), options.age(&key)));
            }
            Report::Cards(_) => return Err("It has no cards".into()),
            Report::Heartbeat => say("Heartbeat"),
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let options = Options::read()?;
    // What the source would write to OpsFloor's log
    tracing_subscriber::fmt().init();
    watch(&options).await?;
    say(&used().unwrap_or_else(|| "The system does not say what this used".to_owned()));
    Ok(())
}
