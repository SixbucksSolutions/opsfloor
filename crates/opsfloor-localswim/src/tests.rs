//! The source against a made-up localswim, and what the tests share.

mod connection;
mod log;
mod made_up;
mod news;
mod quiet;
mod reports;
mod token;
mod watched;

use serde::de::DeserializeOwned;

/// The cases of `docs/signing-a-card.md` under this heading.
pub(crate) fn cases<T>(heading: &str) -> Vec<T>
where
    T: DeserializeOwned,
{
    const DOCUMENT: &str = include_str!("../../../docs/signing-a-card.md");
    let (_, rest) = DOCUMENT.split_once(&format!("\n{heading}\n")).unwrap();
    let (_, rest) = rest.split_once("```json").unwrap();
    // A comment in the first block has the same marks, but not at the beginning of a line.
    let (json, _) = rest.split_once("\n```").unwrap();
    serde_json::from_str(json).unwrap()
}
