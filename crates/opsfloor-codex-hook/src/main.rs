//! The program that Codex runs before it asks for permission, and when a turn starts. It leaves a note for OpsFloor.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! Codex waits for it. So it MUST end soon and with success, whatever is broken around it, and it MUST NOT print anything: Codex would
//! take that for an answer. A note that could not be left is lost without a word.

use std::{
    io, panic,
    process::{self, ExitCode},
    sync::mpsc,
    thread,
    time::Duration,
};

use jiff::Timestamp;
use opsfloor_codex_hook::{Note, Notes};

/// The most that Codex ever waits for us. It takes some milliseconds, unless the input or the disk hangs.
const LIMIT: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
    let at = Timestamp::now();
    // Even a mistake of ours is silent.
    panic::set_hook(Box::new(|_| {}));
    let (done, ended) = mpsc::channel::<()>();
    let work = thread::Builder::new().spawn(move || {
        // Dropped at the end, also after a panic.
        let _done = done;
        leave_a_note(at)
    });
    if work.is_ok() {
        // Nothing is ever sent. It returns when the work has ended, or at the limit, and then the work ends with the program.
        ended.recv_timeout(LIMIT).unwrap_or_default();
    }
    ExitCode::SUCCESS
}

/// Nobody hears why it ends early: there is nobody to tell.
fn leave_a_note(at: Timestamp) -> Option<()> {
    let note = Note::hear(io::stdin(), at, process::id())?;
    let notes = Notes::of_this_user()?;
    notes.leave(&note).ok()?;
    notes.tidy_after(&note).ok()
}
