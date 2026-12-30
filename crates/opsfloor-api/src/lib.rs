//! The API: who runs, and each change as it happens.
//!
//! `#0008` fills this crate. It owns the [`opsfloor_core::floor::Floor`] and its clock, reads the reports of all sources, and serves
//! the paths of [`opsfloor_core::description`]. It gives an `axum::Router` and opens no port: the guard goes around it, and the
//! program puts both together.

// Until the story uses them, so that every story finds its libraries in the lock file. The story removes this block, and from
// Cargo.toml what it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the
// dependencies that nobody uses, so the list SHOULD be read once more by hand.
use {
    axum as _, futures as _, opsfloor_core as _, serde as _, serde_json as _, tokio as _,
    tokio_stream as _, tower as _, tracing as _, utoipa as _,
};
