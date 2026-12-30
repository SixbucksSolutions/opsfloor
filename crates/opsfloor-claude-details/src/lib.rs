//! The source that knows what each Claude Code session runs on and works on, and which subagents it has.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! - It states the project, title, model, effort, speed and number of shell commands of a session and who started it, and never its
//!   state, folder or link: those are for `opsfloor-claude-sessions` to say.
//! - It states everything about a subagent. One that works is reported, and one that is over is not.
//! - Only `claude` programs that run now count. Of all other chats it reads nothing, apart from what a running one was before a
//!   `/clear`.
//! - It MUST NOT let any text of a chat out, apart from titles: not in a report, an error or a log.
//!
//! What stands where is in [`records`], and how we know it in the README of `opsfloor-recordings` and beside the code.

mod chat_file;
mod lines;
mod note;
mod origin;
pub mod programs;
mod records;
mod watches;

use std::{
    collections::BTreeSet,
    error::Error,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use opsfloor_core::{
    project,
    source::{
        FloorClosed, HEARTBEAT_EVERY, Report, Reporter, Running as SourceRunning, Source,
        SourceInfo, SourceSite,
    },
};
use tokio::{
    task::spawn_blocking,
    time::{MissedTickBehavior, interval, sleep},
};

use crate::{
    programs::Program,
    records::{Look, Records},
    watches::{Inbox, Watches},
};

/// How long to wait after the first news for what comes with it. Claude Code writes several files at a time.
const SETTLE: Duration = Duration::from_millis(30);

/// How soon to look again at a file that could not be read. It doubles each time, up to [`TICK`].
const SOON: Duration = Duration::from_millis(50);

/// How often to say that this source is alive, and to look for what it is not told of: which programs still run, which project a
/// folder belongs to, a chat that has no file yet, and a file that could not be read.
const TICK: Duration = Duration::from_secs(10);

/// How soon to ask again when the system refuses to watch. Another program can hold all that it allows a user.
const ASK_AGAIN: Duration = Duration::from_secs(10);

const _: () = assert!(TICK.as_secs() < HEARTBEAT_EVERY.as_secs());

/// Says which project a folder belongs to.
pub type ProjectOf = Arc<dyn Fn(&Path) -> Option<String> + Send + Sync>;

/// Says which of these programs still run, by the numbers of their processes. `None` when nobody can tell now.
pub type Running = Arc<dyn Fn(&[Program]) -> Option<BTreeSet<u32>> + Send + Sync>;

/// The source.
#[derive(Clone)]
pub struct ClaudeDetails {
    root: PathBuf,
    site: SourceSite,
    project_of: ProjectOf,
    running: Running,
    tick: Duration,
    ask_again: Duration,
}

impl fmt::Debug for ClaudeDetails {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClaudeDetails")
            .field("site", &self.site)
            .finish_non_exhaustive()
    }
}

impl ClaudeDetails {
    /// A source for the records in `root`, which is `~/.claude` on a real machine.
    #[must_use]
    pub fn new(root: PathBuf, site: SourceSite) -> Self {
        Self {
            root,
            site,
            project_of: Arc::new(project::of_folder),
            running: Arc::new(programs::running),
            tick: TICK,
            ask_again: ASK_AGAIN,
        }
    }

    /// Finds projects in another way than by Git. The folders in a recording do not exist.
    #[must_use]
    pub fn with_project_of(mut self, project_of: ProjectOf) -> Self {
        self.project_of = project_of;
        self
    }

    /// Finds out in another way which programs run. Those of a recording do not.
    #[must_use]
    pub fn with_running(mut self, running: Running) -> Self {
        self.running = running;
        self
    }

    async fn watch(
        self,
        reporter: Reporter,
        inbox: Arc<Inbox>,
        watches: Watches,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut records = Records::new(&self.root, self.project_of, self.running, watches);
        let mut why = Look::All;
        // A clock of its own: no report sets it back, so a killed session is found on a busy floor too
        let mut tick = interval(self.tick);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        tick.tick().await;
        let mut soon = SOON;
        loop {
            let is_tick = matches!(why, Look::Tick);
            // Files are read on a thread that may wait for the disk. This loop waits for it, so a source that hangs falls silent
            let (back, mut reports) = spawn_blocking(move || {
                let reports = records.look(why);
                (records, reports)
            })
            .await
            // It goes into OpsFloor's log as it is, so it MUST NOT hold more than fixed words
            .map_err(|_why| "Reading the records of Claude Code failed at an unforeseen place")?;
            records = back;
            if records.is_blind() {
                tokio::select! {
                    () = reporter.closed() => return Ok(()),
                    () = sleep(self.ask_again) => {}
                }
                why = Look::All;
                continue;
            }
            if is_tick && reports.is_empty() {
                reports.push(Report::Heartbeat);
            }
            for report in reports {
                if reporter.send(report).await == Err(FloorClosed) {
                    return Ok(());
                }
            }
            soon = if records.has_unread() {
                (soon * 2).min(TICK)
            } else {
                SOON
            };
            why = tokio::select! {
                // In this order, so that no amount of news can hold up the heartbeat
                biased;
                () = reporter.closed() => return Ok(()),
                _ = tick.tick() => Look::Tick,
                () = inbox.came() => {
                    sleep(SETTLE).await;
                    Look::News(inbox.take())
                }
                () = sleep(soon), if records.has_unread() => Look::Again,
            };
        }
    }
}

impl Source for ClaudeDetails {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("claude-details", self.site.clone())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> SourceRunning {
        let inbox = Arc::new(Inbox::default());
        let watches = Watches::new(Arc::clone(&inbox));
        Box::pin(self.watch(reporter, inbox, watches))
    }
}

#[cfg(test)]
mod tests;
