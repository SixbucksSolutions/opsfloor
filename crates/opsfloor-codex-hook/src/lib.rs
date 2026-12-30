//! What the program `opsfloor-codex-hook` writes when Codex runs it, and how OpsFloor reads it.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! While a Codex chat waits for permission, nothing about that is on disk. Codex runs a hook just before it asks, and this crate is
//! that hook. Each run leaves one [`Note`]: an empty file whose name says everything, in the folder of [`Notes`].
//!
//! - **A note holds a moment, a kind and IDs, and MUST NOT hold any text.** What is no ID never gets into a name: see [`Note::hear`].
//! - **An empty file is there at once or not at all.** So nobody ever reads half a note.
//! - **The program decides nothing, prints nothing and always ends with success,** and it MUST NOT hold Codex up.
//!
//! What a reader has to know about who answers a prompt is in this crate's README.

mod note;
mod notes;

pub use crate::{
    note::{Kind, Note},
    notes::{KEPT_FOR, Notes},
};
