//! The source that knows which Codex agents run and what each does.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! It implements [`Source`] by the rules for a Codex agent in `docs/contract.md`. How it decides, what it costs and what it cannot see is in this
//! crate's `README.md`.
//!
//! # What it puts together
//!
//! | News | Who tells |
//! |---|---|
//! | A thread is opened or closed | `opsfloor-codex-live` |
//! | What a thread does | Its file, by [`Reader`](opsfloor_codex::read::Reader). The system reports each write |
//! | A chat asks for permission, or its hook runs | A new note of `opsfloor-codex-hook`. The system reports it |
//! | A thread gets a name | `session_index.jsonl`. The system reports each write |
//!
//! # Where each part is
//!
//! | Part | Does |
//! |---|---|
//! | `chats` | Holds all that is known, and says at each moment which agents there are. It has no clock, no disk and no task |
//! | `work` | The one loop that hears the news, sends the reports, and has the disk read elsewhere |
//! | `look`, `files`, `watches` | Find the files, the notes and the names, and have the system watch them |
//!
//! So the order in which news comes does not matter: after each piece, everything is decided anew from all that is known.
//!
//! # What it MUST NOT do
//!
//! - It MUST NOT open `auth.json`, nor the file of a thread that nobody has open, apart from that of a chat's reviewer. A test holds that.
//! - It MUST NOT write anything into Codex's home or into the hook's folder.
//! - It MUST NOT let any text of a chat out, apart from titles: not in a report, an error or a log.

mod chats;
mod files;
mod look;
mod program;
mod reading;
mod watches;
mod work;

use std::{
    fmt,
    path::{self, PathBuf},
    time::Duration,
};

use opsfloor_codex::read::Open;
use opsfloor_codex_hook::Notes;
use opsfloor_core::source::{Reporter, Running, Source, SourceInfo, SourceSite};

/// How long a thread's file that is there may keep us from reading it before its agent is `unknown`. A virus scanner holds a file for much less, and a
/// long chat takes about a second.
pub const READS_WITHIN: Duration = Duration::from_secs(3);

/// How long after its grace a prompt can wait for one more look at the files, so that no reviewer is missed on a slow disk.
pub const CONFIRMS_WITHIN: Duration = Duration::from_secs(1);

/// How long a file that was there may be gone before its thread counts as one without a file. Codex puts another one in its place at times.
pub const RETURNS_WITHIN: Duration = Duration::from_secs(1);

/// How long a subagent can work while nobody has its chat open, before that chat is named all the same. When a program ends, it lets go of its threads one
/// after the other.
pub const PARTS_WITHIN: Duration = Duration::from_secs(2);

/// How soon each file of an open thread is read again on Windows, whatever the system reports.
pub const READS_AGAIN_EVERY: Duration = Duration::from_secs(1);

/// Watches the agents of Codex on this machine.
pub struct CodexThreads {
    info: SourceInfo,
    home: PathBuf,
    notes: Option<Notes>,
    open: Open,
}

impl fmt::Debug for CodexThreads {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CodexThreads")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

impl CodexThreads {
    /// Watches the Codex whose home is `codex_home`, which is `~/.codex` unless `CODEX_HOME` names another. It need not be there yet: a computer
    /// without Codex has no agents of it.
    ///
    /// - `notes` is where the hook leaves its notes, [`Notes::of_this_user`]. Without them, each agent at work is one whose prompts nobody would see.
    /// - `open` reads the file of a thread: [`read::open`](opsfloor_codex::read::open), or in a test something that is made up.
    #[must_use]
    pub fn new(
        site: SourceSite,
        codex_home: impl Into<PathBuf>,
        notes: Option<Notes>,
        open: Open,
    ) -> Self {
        let home = codex_home.into();
        Self {
            info: SourceInfo::new("codex-threads", site),
            // The folders above it are looked at too, and a relative path does not name them all.
            home: path::absolute(&home).unwrap_or(home),
            notes,
            open,
        }
    }
}

impl Source for CodexThreads {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            tokio::select! {
                () = reporter.closed() => Ok(()),
                () = work::watch(self.home, self.notes, self.open, &reporter) => Ok(()),
            }
        })
    }
}
