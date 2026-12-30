//! The guard before the API, which lets in only OpsFloor's own page.
//!
//! `#0050` fills this crate. It is a layer around any `axum::Router`, so it needs nothing of the API's crate. What it refuses gets an
//! [`opsfloor_core::description::Problem`].

// Until the story uses them, so that every story finds its libraries in the lock file. The story removes this block, and from
// Cargo.toml what it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the
// dependencies that nobody uses, so the list SHOULD be read once more by hand.
use {
    axum as _, axum_extra as _, getrandom as _, http as _, opsfloor_core as _, subtle as _,
    thiserror as _, tower as _, tower_http as _, tracing as _,
};
