//! The source that knows which Claude Code sessions run on this machine, and what each does.
//!
//! `#0006` fills this crate. It implements [`opsfloor_core::source::Source`], names each session with [`opsfloor_claude::session`],
//! and states the `state`, `folder` and `open_url` of sessions, and nothing that `opsfloor-claude-details` states. The folder with
//! Claude Code's records is an argument, so that a test can point at a recording.

// Until the story uses them, so that every story finds its libraries in the lock file. The story removes this block, and from
// Cargo.toml what it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the
// dependencies that nobody uses, so the list SHOULD be read once more by hand.
use {
    notify as _, opsfloor_claude as _, opsfloor_core as _, serde as _, serde_json as _,
    sysinfo as _, thiserror as _, tokio as _, tracing as _,
};
