//! The source that knows which Codex agents run and what each does.
//!
//! `#0007` fills this crate. It implements [`opsfloor_core::source::Source`] by the rules for a Codex agent in `docs/contract.md`. It puts
//! together which threads a running program has open (`opsfloor-codex-live`), what the file of each says
//! ([`Reader`](opsfloor_codex::read::Reader)), and what the hook noted (`opsfloor-codex-hook`).
//!
//! It MUST take an [`Open`](opsfloor_codex::read::Open) as a value, so that its tests can give it threads that are made up. The program gives it
//! [`open`](opsfloor_codex::read::open).

// Until the story uses them, so that it finds its libraries in the lock file. The story removes this block, and from Cargo.toml what
// it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the dependencies that nobody
// uses, so the list SHOULD be read once more by hand.
use {
    jiff as _, notify as _, opsfloor_codex as _, opsfloor_core as _, serde_json as _,
    thiserror as _, tokio as _, tracing as _,
};
#[cfg(test)]
use {opsfloor_recordings as _, tempfile as _, tracing_subscriber as _};
