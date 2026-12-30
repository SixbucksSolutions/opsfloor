//! The source that knows which cards of localswim need a person, and which agents work on one.
//!
//! `#0059` fills this crate. It implements [`opsfloor_core::source::Source`], names itself with
//! [`SourceInfo::of_cards`](opsfloor_core::source::SourceInfo::of_cards), and says all that it knows in one
//! [`Report::Cards`](opsfloor_core::source::Report::Cards). It MUST only read, and localswim's token MUST NOT reach a log, an error or a
//! report.

mod credential;

pub use credential::{Credential, NoCredential};

// Until the story uses them, so that it finds its libraries in the lock file. The story removes this block, and from Cargo.toml what
// it did not need. That changes `Cargo.lock` too, which is committed with it. Cargo reports only some of the dependencies that nobody
// uses, so the list SHOULD be read once more by hand.
#[cfg(test)]
use {axum as _, tempfile as _};
use {
    futures as _, jiff as _, opsfloor_core as _, reqwest as _, serde as _, serde_json as _,
    thiserror as _, tokio as _, tokio_util as _, tracing as _,
};
