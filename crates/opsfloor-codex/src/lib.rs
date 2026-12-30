//! What every reader of Codex's records shares: how its agents are named, and what is known of one thread.
//!
//! RFC 2119 keywords; the capitals are load-bearing. A thread is what Codex calls a chat. A subagent has a thread of its own, with a file and
//! an ID of its own, and so has what Codex runs for itself. The rules for a Codex agent are in `docs/contract.md`.
//!
//! # The seam
//!
//! | Part | Does | Whose |
//! |---|---|---|
//! | [`Thread`](thread::Thread) | Holds what the lines of one thread say, and makes the facts of an agent from it | `#0082` |
//! | [`Reader`](read::Reader) | Reads one thread's file, a piece at a time, and gives its [`Thread`](thread::Thread) | `#0085` fills [`read::open`] |
//! | [`Opening`](opening::Opening) | Says which turns are over because their thread was opened again | `#0082` |
//! | [`names`](names::names) | Reads the names that threads were given, which are in another file | `#0082` |
//! | `opsfloor-codex-threads` | Watches all threads, opens a [`Reader`](read::Reader) for each, and reports | `#0007` |
//!
//! `opsfloor-codex-threads` MUST take what opens a reader as a value, [`Open`](read::Open), and not call [`read::open`] by itself. So its tests
//! can give it threads that are made up.

use opsfloor_core::agent::{AgentKey, Lab};

pub mod names;
pub mod opening;
pub mod read;
pub mod thread;

/// The lab of every agent that Codex runs.
pub const LAB: &str = "openai";

/// Names the agent of a thread, by the ID that Codex gave it. A subagent's thread has an ID of its own that no other thread has, so it is named
/// in the same way.
#[must_use]
pub fn agent(thread_id: &str) -> AgentKey {
    AgentKey {
        lab: Lab::new(LAB),
        lab_id: thread_id.to_owned(),
    }
}

/// The link that opens a thread in the Codex app.
#[must_use]
pub fn link(thread_id: &str) -> String {
    format!("codex://threads/{thread_id}")
}

// Until `#0085` uses them, so that it finds its libraries in the lock file. That story removes this block, and from Cargo.toml what it did not
// need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the dependencies that nobody uses, so the list
// SHOULD be read once more by hand.
#[cfg(test)]
use {opsfloor_recordings as _, tempfile as _, tracing_subscriber as _};
use {ruzstd as _, serde as _, tracing as _};
