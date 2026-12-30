//! The program that Terry starts.
//!
//! `#0051` fills it. It holds the page, the API, the guard and every source.

// Until the story uses them, so that every story finds its libraries in the lock file. The story removes this block, and from
// Cargo.toml what it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the
// dependencies that nobody uses, so the list SHOULD be read once more by hand.
use {
    axum as _, opsfloor_api as _, opsfloor_claude_details as _, opsfloor_claude_sessions as _,
    opsfloor_core as _, opsfloor_guard as _, rust_embed as _, tokio as _, tracing as _,
    tracing_subscriber as _,
};

fn main() {}
