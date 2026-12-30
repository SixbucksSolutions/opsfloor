//! Knows which Codex threads a running program has open on this machine, and never gets in Codex's way.
//!
//! RFC 2119 keywords; the capitals are load-bearing. How to use it, and what it cannot know, is in the crate's `README.md`.
//!
//! Codex holds a lock on `thread-writer-locks/<thread>.lock` in its home while it has a thread open, and refuses to open a thread
//! whose lock somebody else holds. So this crate MUST NOT take such a lock, not for a moment and not a shared one either:
//!
//! | System | How it tells that a lock is held |
//! |---|---|
//! | Linux | From `/proc/locks`, which also names the program. The lock's file is never opened |
//! | Windows | It reads one byte of the file, which the system refuses while another program holds the lock |
//!
//! # Where the news comes from
//!
//! | News | Linux | Windows |
//! |---|---|---|
//! | A thread opens with a new file | The folder's change | The folder's change |
//! | A thread opens with a file that was left behind | The opening of the file | Nothing is reported: a look each second |
//! | A thread closes, and its file goes | The folder's change | The folder's change |
//! | A program dies, and the files stay | The closing of the files, and the end of the program | Nothing is reported: a look each second |
//!
//! Each piece of news only says that it is time to look. What is reported comes from a look at all files alone. So lost news costs
//! time, and never makes a report wrong.

mod error;
mod holders;
mod look;
mod threads;
mod watch;
mod work;

use std::{
    path::{self, PathBuf},
    time::Duration,
};

use tokio::sync::mpsc;
use uuid::Uuid;

pub use crate::{
    error::CannotSee,
    look::{Held, Seen, look_once},
};

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("How to tell a held lock without taking it is known for Linux and Windows alone");

/// How long a lock has to be held before its thread counts as open, or free before it counts as closed. Codex also takes a lock for
/// a moment: when it clears away old files, repairs, renames, archives or compresses a thread (read in the source of 0.180.0).
pub const SETTLES_WITHIN: Duration = Duration::from_millis(100);

/// The longest time between two reports, unless nothing can be seen. While a change settles it can be [`SETTLES_WITHIN`] more.
pub const SPEAKS_EVERY: Duration = Duration::from_secs(10);

/// How soon it looks again where the system does not report every change: on Windows, and without a watch.
pub const LOOKS_EVERY: Duration = Duration::from_secs(1);

/// How long nothing can be seen before [`Report::CannotSee`] says so. A virus scanner holds a file for much less.
pub const SEES_WITHIN: Duration = Duration::from_secs(3);

/// A thread that a running program has open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpenThread {
    /// Codex's own ID of the thread. As text it is what stands in the name of the thread's file, and in its link.
    pub thread: Uuid,
    /// The number of the process that has it open. `None` on Windows, where the system does not say.
    pub process: Option<u32>,
}

/// What is known about how a thread was closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ending {
    /// Codex let go of it: it cleared the lock's file away, or its program goes on without the thread.
    LetGo,
    /// Its program has ended and left the lock's file behind. This MUST NOT be read as a crash: a kill leaves all files, and an end in
    /// order often leaves some. Codex does that when it closes several threads at the same moment.
    ProgramEnded,
    /// The lock's file is still there and nobody holds it, and this system does not say more. On Windows that is what a kill looks
    /// like, and at times an end in order.
    Unknown,
}

/// What is not there. Neither is an error, and neither says that Codex runs or does not run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Missing {
    /// Codex's home. It has never run here, or has another home.
    Home,
    /// The folder with the locks, in a home that is there. No Codex that locks its threads has opened one yet. One that is too old
    /// to lock them could run unseen.
    Locks,
}

/// What [`LiveThreads`] says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Report {
    /// Every thread that is open. It replaces all from before, and comes first of all, and again after [`Self::Missing`] and
    /// [`Self::CannotSee`].
    Snapshot(Vec<OpenThread>),
    /// A thread was opened. When another program took a thread over, its [`Self::Closed`] comes right before this.
    Opened(OpenThread),
    /// A thread is not open anymore.
    Closed {
        /// Codex's own ID of the thread.
        thread: Uuid,
        /// How it was closed.
        ending: Ending,
    },
    /// There is nothing to look at. What was open before is not known to be open anymore.
    Missing(Missing),
    /// Something is there and cannot be read, so nobody knows which threads are open. This MUST NOT be shown as "no agent runs". No
    /// [`Self::Same`] follows it: there is silence until a [`Self::Snapshot`] or [`Self::Missing`] comes.
    CannotSee(CannotSee),
    /// Nothing has changed since the last report, and that is still seen. It comes at least every [`SPEAKS_EVERY`].
    Same,
}

/// Watches which threads are open. It does so until it is dropped.
#[derive(Debug)]
pub struct LiveThreads {
    reports: mpsc::UnboundedReceiver<Report>,
}

impl LiveThreads {
    /// Watches the threads of the Codex whose home is `codex_home`, which is `~/.codex` unless `CODEX_HOME` names another. It need
    /// not be there yet.
    ///
    /// # Panics
    ///
    /// Outside of a Tokio runtime. The runtime also needs its clock and its I/O.
    #[must_use]
    pub fn watch(codex_home: impl Into<PathBuf>) -> Self {
        let home = codex_home.into();
        // The folders above it are looked at too, and a relative path does not name them all.
        let home = path::absolute(&home).unwrap_or(home);
        let (tell, reports) = mpsc::unbounded_channel();
        tokio::spawn(work::watch(home, tell));
        Self { reports }
    }

    /// Waits for the next report. Nothing is lost when this is dropped while it waits, as in a `select!`.
    ///
    /// `None` when the watching broke, which is a mistake in this crate. That is silence, and not "no agent runs".
    pub async fn next(&mut self) -> Option<Report> {
        self.reports.recv().await
    }
}
