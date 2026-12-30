//! Recordings of the files that Claude Code and Codex write while a chat runs, for tests that have neither at hand. Those of Codex
//! are in [`codex`], and all the rest here is about Claude Code.
//!
//! The README beside this crate says which file holds which field of an agent. [`load`] reads a recording, and
//! [`Event::apply`] does to a folder what Claude Code did to its own, one change at a time.

pub mod clean;
pub mod codex;
pub mod patterns;
pub mod schema;

use serde_json::Value;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// One change that was seen, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Milliseconds since the program was started.
    pub ms: u64,
    /// What happened then.
    pub change: Change,
}

/// What happened. A `file` is relative to `~/.claude`, with `/` on every system.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The `claude` program was started.
    Start {
        /// The number of the program.
        pid: u64,
    },
    /// The program is gone.
    Exit {
        /// `closed` or `killed`.
        how: String,
    },
    /// The one who drives the chat did something.
    Step {
        /// Such as `prompt` or `allow`.
        step: String,
    },
    /// A whole file was written.
    Write {
        /// Its name.
        file: String,
        /// All that it holds now.
        json: Value,
    },
    /// A line was added to the end of a file.
    Append {
        /// Its name.
        file: String,
        /// The new line.
        line: Value,
    },
    /// A file could not be read, or did not hold whole JSON at that moment.
    Unreadable {
        /// Its name.
        file: String,
    },
    /// A file is gone.
    Remove {
        /// The name that it had.
        file: String,
    },
    /// What `claude agents --json` printed about this chat.
    List {
        /// One entry, or none when the chat is not in the list.
        sessions: Vec<Value>,
    },
}

/// The folder with the recordings, one folder for each system.
#[must_use]
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("recordings")
}

/// Whether a folder lies in a Git repository, where a raw recording could be committed.
///
/// # Errors
/// When the folder is not there.
pub fn in_repository(folder: &Path) -> io::Result<bool> {
    // The real path, so that no link and no `..` hides where it is
    let folder = fs::canonicalize(folder)?;
    Ok(folder.ancestors().any(|above| above.join(".git").exists()))
}

/// Reads a recording, such as `load("windows", "alone")`.
///
/// # Errors
/// When the file cannot be read, or a line of it is no event.
pub fn load(system: &str, name: &str) -> io::Result<Vec<Event>> {
    let text = fs::read_to_string(folder().join(system).join(format!("{name}.jsonl")))?;
    text.lines()
        .enumerate()
        .map(|(at, line)| {
            let value: Value = serde_json::from_str(line)?;
            Event::from_json(&value).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Line {} is no event", at + 1),
                )
            })
        })
        .collect()
}

impl Event {
    /// Reads an event from a line of a recording.
    #[must_use]
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
        let change = match value.get("event")?.as_str()? {
            "start" => Change::Start {
                pid: value.get("pid")?.as_u64()?,
            },
            "exit" => Change::Exit { how: text("how")? },
            "step" => Change::Step {
                step: text("step")?,
            },
            "write" => Change::Write {
                file: text("file")?,
                json: value.get("json")?.clone(),
            },
            "append" => Change::Append {
                file: text("file")?,
                line: value.get("line")?.clone(),
            },
            "unreadable" => Change::Unreadable {
                file: text("file")?,
            },
            "remove" => Change::Remove {
                file: text("file")?,
            },
            "list" => Change::List {
                sessions: value.get("sessions")?.as_array()?.clone(),
            },
            _ => return None,
        };
        Some(Self {
            ms: value.get("ms")?.as_u64()?,
            change,
        })
    }

    /// Does the same change to the files under `root`, which stands for `~/.claude`. An event that is no change of a file
    /// does nothing.
    ///
    /// # Errors
    /// When a file cannot be written or removed.
    pub fn apply(&self, root: &Path) -> io::Result<()> {
        let make = |file: &str| -> io::Result<PathBuf> {
            let path = root.join(file);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            Ok(path)
        };
        match &self.change {
            Change::Write { file, json } => fs::write(make(file)?, json.to_string()),
            // What stood there was not kept, so this stands for it
            Change::Unreadable { file } => fs::write(make(file)?, "{"),
            Change::Append { file, line } => {
                let mut open = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(make(file)?)?;
                open.write_all(format!("{line}\n").as_bytes())
            }
            Change::Remove { file } => fs::remove_file(root.join(file)),
            Change::Start { .. }
            | Change::Exit { .. }
            | Change::Step { .. }
            | Change::List { .. } => Ok(()),
        }
    }
}
