//! The source that knows which Claude Code sessions run on this machine, and what each does.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! It implements [`Source`], names each session with [`opsfloor_claude::session`], and states the `state`, `folder` and `open_url`
//! of sessions. It MUST NOT state what `opsfloor-claude-details` states.
//!
//! # Where the news comes from
//!
//! | News | Who tells |
//! |---|---|
//! | A session starts or changes | Claude Code writes `sessions/<pid>.json`, and the system reports each write |
//! | A session ends | The system reports that its process ended. After a kill, the file stays as it was |
//! | What a file means, when it cannot be understood, or its process did not start when it says | `claude agents --json`, asked once. It is documented, and the files are not |
//!
//! The list is also asked once at the start. Nothing is asked on a timer, with three exceptions, where the system tells us nothing:
//!
//! - A process that it does not let us wait for is looked at every 15 seconds. Nobody has seen one yet, and the log says when there
//!   is one.
//! - A file that cannot be read is read again, soon at first and then every 15 seconds.
//! - Every 15 seconds it looks whether the folder that is watched is still the one that is there, and whether this program can still
//!   list it and open the file of each known session. A watch can die without a word, and says nothing of a permission or a lock.
//!
//! # When it sees nothing
//!
//! Without the folder, without a watch on it, or when it cannot be listed, the source sends nothing at all, and the floor notices that.
//! The same holds while there is a session that it cannot even name (see below). That holds from the start
//! too, on a computer where Claude Code has no folder yet. It does not call its sessions `unknown` first: that report would be a sign of
//! life, and take away a call that may be real. The source tries again for as long as it takes, whatever the system's reason is, and
//! says in the log why. It never ends by itself.
//!
//! When it sees again, it trusts nothing from before. It reads every file, asks the system about every process, and only then reports
//! a `Snapshot`. So a session that died meanwhile is not in it, also when another program has the number of its process by now. When
//! the system does not say whether a process runs, its session is `unknown`.
//!
//! # When a file says nothing
//!
//! The first write of a file can lack a status. So such a file gets a moment before it counts ([`SETTLES_WITHIN`]). After that the
//! session is `unknown`, and never `idle`.
//!
//! A file can also be half written, held by another program, or refused by the system. Those look the same from here, and most are over
//! in a moment. So the file is read again a few times, and `claude agents --json` is asked. A session keeps its state meanwhile. What
//! happens when the file still says nothing after [`READS_WITHIN`]:
//!
//! | What is known | What the source says |
//! |---|---|
//! | The list names the session | What the list says, until the file changes. Then the list is asked again |
//! | An earlier reading named it | The session is `unknown`, and all others stay as they are |
//! | Nothing names it, and its process runs | Nothing at all, for that session may wait. If the list has not answered, only after [`NAMED_WITHIN`] |
//! | Its process ended, or started after the file was written | The file counts for nothing |
//!
//! Once the file can be read again, all is right within 15 seconds, and nothing has to be started anew.
//!
//! A session never leaves because of its file: only the end of its process ends it, or another session in the same process. `/clear` does that: the file of the process
//! then names a new session (tried on 2026-12-29 with 2.1.358, on Linux).
//!
//! # What it does not see
//!
//! A session in the background without a process has no status file. `claude agents --json` lists it (read, and not tried), and
//! nothing would say when it changes. So it is not reported.

mod error;
mod folder;
mod list;
mod process;
mod record;
mod sessions;
mod work;

use std::{
    ffi::OsString,
    path::{self, PathBuf},
    time::Duration,
};

use opsfloor_core::source::{Reporter, Running, Source, SourceInfo, SourceSite};

use crate::{list::ListCommand, sessions::Sessions};

/// How long a file may lack a status before its session is `unknown`. On Windows, a new session's status came about 0.02 s after its
/// file. On Linux it came 0.57 s and 0.48 s after it (seen on 2026-12-29 and 2026-12-30 with 2.1.358). Each `unknown` makes the light stale, so
/// with less time than this it would flicker with every chat that starts. With more, an agent that nobody can tell about would look calm.
pub const STATES_WITHIN: Duration = Duration::from_secs(1);

/// How soon a file that cannot be read or understood is read again.
pub const SETTLES_WITHIN: Duration = Duration::from_millis(100);

/// How long a file that is there gets new tries, when it cannot be read or understood. Another program, such as a virus scanner, holds
/// a file for much less. After that its session is `unknown`. If the source cannot even name the session, it falls silent.
pub const READS_WITHIN: Duration = Duration::from_secs(3);

/// The same while `claude agents --json` was asked for the name and has not answered.
pub const NAMED_WITHIN: Duration = Duration::from_secs(15);

/// How long a session keeps its state after its file is gone. When a chat is closed, its process ends 0.2 to 0.8 s after its file.
pub const CLOSES_WITHIN: Duration = Duration::from_secs(1);

/// Watches the Claude Code sessions of this machine.
#[derive(Debug)]
pub struct ClaudeSessions {
    info: SourceInfo,
    /// Where the status files are.
    folder: PathBuf,
    list: Option<ListCommand>,
}

impl ClaudeSessions {
    /// Watches the sessions whose records are in `claude_folder`, which is `~/.claude` unless `CLAUDE_CONFIG_DIR` names another. It
    /// need not be there yet: until it is, the source does not report. The folder MUST be the one that the command `claude` uses too.
    /// For any other, use [`Self::without_list`].
    #[must_use]
    pub fn new(site: SourceSite, claude_folder: impl Into<PathBuf>) -> Self {
        let folder = claude_folder.into().join("sessions");
        Self {
            info: SourceInfo::new("claude-sessions", site),
            // The folders above it are looked at too, and a relative path does not name them all.
            folder: path::absolute(&folder).unwrap_or(folder),
            list: Some(ListCommand::claude()),
        }
    }

    /// Never asks `claude agents --json`. The files alone are enough, as on a machine without the command.
    #[must_use]
    pub fn without_list(self) -> Self {
        Self { list: None, ..self }
    }

    /// Asks this command, and not `claude agents --json`. It MUST print the same.
    #[must_use]
    pub fn with_list(self, program: impl Into<OsString>, args: Vec<OsString>) -> Self {
        Self {
            list: Some(ListCommand::new(program.into(), args)),
            ..self
        }
    }
}

impl Source for ClaudeSessions {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            tokio::select! {
                () = reporter.closed() => Ok(()),
                () = work::watch(Sessions::new(self.folder), self.list, &reporter) => Ok(()),
            }
        })
    }
}
