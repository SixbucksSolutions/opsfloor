//! Recordings of the files that Codex writes under `~/.codex` while a chat runs.
//!
//! The README beside this crate says what each recording shows. [`load`] reads one, and [`Event::apply`] does to a folder what
//! Codex did to its own, one change at a time. What may stand in a recording is in [`kinds`], and [`check_line`] checks it.

pub mod clean;
pub mod kinds;

use crate::patterns;
use crate::schema::{self, Finding, REMOVED};
use kinds::{Fields, Rule};
use serde_json::{Map, Value};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// The folder for these recordings, inside the folder with all of them. They were made on Linux.
pub const FOLDER: &str = "codex/linux";

/// The chats that there are recordings of.
pub const NAMES: [&str; 25] = [
    "allowed",
    "allowed-soon",
    "asks-anyway",
    "compressed",
    "denied",
    "exec",
    "fast",
    "interrupted",
    "killed",
    "question",
    "question-closed",
    "question-ignored",
    "question-steered",
    "question-stopped",
    "question-waits",
    "refused",
    "renamed",
    "resumed",
    "reviewed",
    "standard",
    "subagent-asks",
    "subagent-asks-anyway",
    "subagent-message",
    "subagent-reviewed",
    "subagents",
];

/// One change that was seen, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Milliseconds since the recording began.
    pub ms: u64,
    /// What happened then.
    pub change: Change,
}

/// What happened. A `file` is relative to `~/.codex`, with `/` on every system.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A Codex program was started. A chat that is resumed has more than one of them.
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
    /// A line was added to the end of a file.
    Append {
        /// Its name.
        file: String,
        /// The new line.
        line: Value,
    },
    /// A file is gone.
    Remove {
        /// The name that it had.
        file: String,
    },
    /// The file of a thread's lock is there, and Codex took the lock or let go of it.
    Lock {
        /// Its name.
        file: String,
        /// Whether Codex holds it now.
        held: bool,
    },
    /// Codex put a compressed file in the place of a thread's file.
    Compress {
        /// The name of the thread's file. The compressed one has `.zst` behind it.
        file: String,
    },
    /// Codex put the thread's file back in the place of the compressed one.
    Expand {
        /// The name of the thread's file.
        file: String,
    },
    /// Codex's own server said how a thread is. It is in no file, and says what a person would see.
    Status {
        /// The thread.
        thread: String,
        /// `active` or `idle`.
        status: String,
        /// What it waits for: `waitingOnApproval`, `waitingOnUserInput` or nothing.
        flags: Vec<String>,
    },
    /// Codex's own server asked the person something. It is in no file.
    Asked {
        /// The thread that waits.
        thread: String,
    },
}

/// Reads a recording, such as `load("allowed")`.
///
/// # Errors
/// When the file cannot be read, or a line of it is no event.
pub fn load(name: &str) -> io::Result<Vec<Event>> {
    let file = crate::folder().join(FOLDER).join(format!("{name}.jsonl"));
    fs::read_to_string(file)?
        .lines()
        .enumerate()
        .map(|(at, line)| {
            Event::from_json(&serde_json::from_str(line)?).ok_or_else(|| {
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
            "append" => Change::Append {
                file: text("file")?,
                line: value.get("line")?.clone(),
            },
            "remove" => Change::Remove {
                file: text("file")?,
            },
            "lock" => Change::Lock {
                file: text("file")?,
                held: value.get("held")?.as_bool()?,
            },
            "compress" => Change::Compress {
                file: text("file")?,
            },
            "expand" => Change::Expand {
                file: text("file")?,
            },
            "status" => Change::Status {
                thread: text("thread")?,
                status: text("status")?,
                flags: value
                    .get("flags")?
                    .as_array()?
                    .iter()
                    .map(|flag| flag.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?,
            },
            "asked" => Change::Asked {
                thread: text("thread")?,
            },
            _ => return None,
        };
        Some(Self {
            ms: value.get("ms")?.as_u64()?,
            change,
        })
    }

    /// Does the same change to the files under `root`, which stands for `~/.codex`. An event that is no change of a file does
    /// nothing. The file of a lock is made, and **not locked**: who needs a lock has to take it, and let go of it, by itself.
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
        let append = |file: &str, bytes: &[u8]| -> io::Result<()> {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(make(file)?)?
                .write_all(bytes)
        };
        match &self.change {
            Change::Append { file, line } => append(file, format!("{line}\n").as_bytes()),
            Change::Lock { file, .. } => append(file, &[]),
            Change::Remove { file } => fs::remove_file(root.join(file)),
            Change::Compress { file } => {
                let plain = fs::read(root.join(file))?;
                fs::write(make(&format!("{file}.zst"))?, frame(&plain)?)?;
                fs::remove_file(root.join(file))
            }
            Change::Expand { file } => {
                let compressed = root.join(format!("{file}.zst"));
                let plain = content(&fs::read(&compressed)?).ok_or(io::ErrorKind::InvalidData)?;
                fs::write(make(file)?, plain)?;
                fs::remove_file(compressed)
            }
            Change::Start { .. }
            | Change::Exit { .. }
            | Change::Step { .. }
            | Change::Status { .. }
            | Change::Asked { .. } => Ok(()),
        }
    }
}

/// How every file of Zstandard begins, and then this one's way to say its length: in four bytes.
const START: [u8; 5] = [0x28, 0xb5, 0x2f, 0xfd, 0xa0];
/// No block of a file may be longer.
const BLOCK: usize = 1 << 17;

/// Puts bytes into a whole Zstandard file that any reader of the format opens, but whose blocks are not made smaller. So this
/// needs no library. A file that Codex made has compressed blocks.
#[expect(
    clippy::little_endian_bytes,
    reason = "The format of Zstandard says so, on every machine"
)]
fn frame(plain: &[u8]) -> io::Result<Vec<u8>> {
    let length = u32::try_from(plain.len()).map_err(|_long| io::ErrorKind::FileTooLarge)?;
    let mut file = START.to_vec();
    file.extend(length.to_le_bytes());
    let mut blocks = plain.chunks(BLOCK).peekable();
    if blocks.peek().is_none() {
        file.extend([1, 0, 0]);
    }
    while let Some(block) = blocks.next() {
        // The lowest bit marks the last block, the next two its kind, which is 0 here, and the rest is its length
        let last = u32::from(blocks.peek().is_none());
        let size = u32::try_from(block.len()).map_err(|_long| io::ErrorKind::FileTooLarge)?;
        file.extend(((size << 3) | last).to_le_bytes().into_iter().take(3));
        file.extend(block);
    }
    Ok(file)
}

/// The bytes in a file that [`frame`] made, or nothing when it is another one.
#[expect(
    clippy::little_endian_bytes,
    reason = "The format of Zstandard says so, on every machine"
)]
fn content(file: &[u8]) -> Option<Vec<u8>> {
    let (_, mut rest) = file.strip_prefix(&START)?.split_first_chunk::<4>()?;
    let mut plain = Vec::new();
    loop {
        let ([low, middle, high], after) = rest.split_first_chunk::<3>()?;
        let head = u32::from_le_bytes([*low, *middle, *high, 0]);
        let (block, after) = after.split_at_checked(usize::try_from(head >> 3).ok()?)?;
        plain.extend(block);
        rest = after;
        match head & 7 {
            0 => {}
            1 => return rest.is_empty().then_some(plain),
            _ => return None,
        }
    }
}

/// The kind of a line of a thread's file, as [`kinds::KINDS`] writes it. A line has none when it has no `type`, or when something
/// on the way to an inner one is no plain object or no plain text, such as a list.
#[must_use]
pub fn kind_of(line: &Value) -> Option<String> {
    let mut kind = line.get("type")?.as_str()?.to_owned();
    let mut outer = line.as_object()?;
    for field in ["payload", "item"] {
        let Some(inner) = outer.get(field) else {
            break;
        };
        outer = inner.as_object()?;
        if let Some(word) = outer.get("type") {
            kind.push('/');
            kind.push_str(word.as_str()?);
        }
    }
    Some(kind)
}

/// The fields that something may have: those that it shares with others, and its own.
#[derive(Clone, Copy, Debug)]
struct Allowed {
    fields: [Fields; 3],
    /// The kind of the line, as it stands in the list. An event has none, and no line of the index.
    kind: Option<&'static str>,
}

impl Allowed {
    /// The fields of an event of the recorder.
    fn of_event(event: &Map<String, Value>) -> Option<Self> {
        // The name of a kind has no place in an event
        if event.contains_key("type") {
            return None;
        }
        let word = event.get("event")?.as_str()?;
        let (_, own) = kinds::EVENTS.iter().find(|(name, _)| *name == word)?;
        Some(Self {
            fields: [kinds::EVERY_EVENT, own, &[]],
            kind: None,
        })
    }

    /// The fields of a line that was added to a file.
    fn of_line(file: Option<&str>, line: &Value) -> Option<Self> {
        if file == Some(INDEX) {
            // One with a kind would be a line that nobody has seen there
            let has_kind = ["type", "payload"]
                .iter()
                .any(|field| line.get(field).is_some());
            return (!has_kind).then_some(Self {
                fields: [kinds::NAME, &[], &[]],
                kind: None,
            });
        }
        let kind = kind_of(line)?;
        let (name, shared, own) = kinds::KINDS.iter().find(|(name, ..)| *name == kind)?;
        Some(Self {
            fields: [kinds::EVERY_LINE, shared, own],
            kind: Some(name),
        })
    }

    fn all(self) -> impl Iterator<Item = &'static (&'static str, Rule)> {
        self.fields.into_iter().flatten()
    }

    /// The rule of a field, by the way to it.
    fn rule(self, place: &str) -> Option<Rule> {
        self.all()
            .find(|(name, _)| *name == place)
            .map(|(_, rule)| *rule)
    }

    /// The word that has to stand at this place, since it is a part of the kind that was found in the list.
    fn word_of_kind(self, place: &str) -> Option<&'static str> {
        let part = match place {
            "type" => 0,
            "payload.type" => 1,
            "payload.item.type" => 2,
            _ => return None,
        };
        self.kind?.split('/').nth(part)
    }

    /// Whether some field that may be there lies inside this one. A part of the kind of a line can stand in `payload` alone.
    fn has_inside(self, place: &str) -> bool {
        (place == "payload" && self.kind.is_some())
            || self.all().any(|(name, _)| {
                name.strip_prefix(place)
                    .is_some_and(|rest| rest.starts_with('.'))
            })
    }
}

fn inside(place: &str, field: &str) -> String {
    if place.is_empty() {
        field.to_owned()
    } else {
        format!("{place}.{field}")
    }
}

/// Stands before the folder where it is that of a command.
const ADDRESS: &str = "file://";
/// The file with the names of all threads.
const INDEX: &str = "session_index.jsonl";

/// Checks one line of a recording of Codex, against the closed list and against the patterns.
#[must_use]
pub fn check_line(line: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut refuse = |place: &str, what| {
        found.push(Finding {
            place: place.to_owned(),
            what,
        });
    };
    let Ok(Value::Object(mut event)) = serde_json::from_str(line) else {
        refuse("", "is no JSON object");
        return found;
    };
    // A field that is there twice, for example: only the last one is read, and the first one would be passed over
    if serde_json::to_string(&event).ok().as_deref() != Some(line) {
        refuse("", "is not written as the cleaner writes it");
    }
    let added = event.remove("line");
    let Some(allowed) = Allowed::of_event(&event) else {
        refuse("", "is an event that is not in the list");
        return found;
    };
    if added.is_some() != (event.get("event").and_then(Value::as_str) == Some("append")) {
        refuse(
            "",
            "has a line without being one that was added, or the other way round",
        );
    }
    if let Some(added) = &added {
        match Allowed::of_line(event.get("file").and_then(Value::as_str), added) {
            Some(allowed) if added.is_object() => check(allowed, added, "", &mut found),
            _ => refuse("", "is of a kind that is not in the list"),
        }
    }
    check(allowed, &Value::Object(event), "", &mut found);
    found
}

fn check(allowed: Allowed, value: &Value, place: &str, found: &mut Vec<Finding>) {
    let mut refuse = |what| {
        found.push(Finding {
            place: format!("/{place}"),
            what,
        });
    };
    let rule = allowed.rule(place);
    match value {
        Value::Null => {}
        Value::Array(items) => {
            for item in items {
                check(allowed, item, place, found);
            }
        }
        Value::Object(fields) => {
            for (field, value) in fields {
                let place = inside(place, field);
                if allowed.rule(&place).is_some()
                    || allowed.has_inside(&place)
                    || allowed.word_of_kind(&place).is_some()
                {
                    check(allowed, value, &place, found);
                } else {
                    // The name of an unknown field may be private too, such as a path that is used as a key
                    found.push(Finding {
                        place: "/?".to_owned(),
                        what: "is a field that is not in the list",
                    });
                }
            }
        }
        Value::Bool(_) => {
            if rule != Some(Rule::Flag) {
                refuse("is a yes or a no that must not be there");
            }
        }
        Value::Number(number) => {
            let fits = matches!(rule, Some(Rule::Number(least, most))
                if number.as_i64().is_some_and(|number| (least..=most).contains(&number)));
            if !fits {
                refuse("is a number that must not be there");
            }
        }
        Value::String(text) => {
            if allowed.word_of_kind(place) != Some(text)
                && !rule.is_some_and(|rule| fits(rule, text))
            {
                refuse("does not have the form of its field");
            }
            // Each word of the list was read by somebody. One is the path of a subagent, which looks like that of a person
            if !matches!(rule, Some(Rule::Word(words)) if words.contains(&text.as_str())) {
                for what in patterns::find(text) {
                    refuse(what);
                }
            }
        }
    }
}

/// Whether a text has the form that its rule asks for.
#[must_use]
pub fn fits(rule: Rule, text: &str) -> bool {
    match rule {
        Rule::Word(words) => words.contains(&text),
        Rule::Number(..) | Rule::Flag => false,
        Rule::Id => is_made_up_id(text),
        Rule::Text => text.is_empty() || text == REMOVED,
        Rule::Title => schema::fits(schema::Rule::Title, text),
        Rule::Folder => text
            .strip_prefix(ADDRESS)
            .unwrap_or(text)
            .strip_prefix("/work/")
            .is_some_and(|name| NAMES.contains(&name)),
        Rule::File => is_file(text),
        Rule::Time => is_time(text),
        Rule::Version => schema::fits(schema::Rule::Version, text),
    }
}

/// What Codex puts in front of its IDs. A UUID follows, or a run of letters and digits.
const PREFIXES: [&str; 13] = [
    "",
    // On a message that Codex adds itself, as in the second review of a chat
    "auto-compact-",
    "amsg_",
    "at_",
    "call_",
    "ctc_",
    "ctco_",
    "exec-",
    "fc_",
    "fco_",
    "msg_",
    "rs_",
    "subagent-completed-",
];
/// How many digits a made-up ID has that is no UUID.
const DIGITS: usize = 24;

fn is_made_up_id(text: &str) -> bool {
    PREFIXES.iter().any(|prefix| {
        text.strip_prefix(prefix).is_some_and(|rest| {
            is_made_up_uuid(rest)
                || (!prefix.is_empty()
                    && rest.len() == DIGITS
                    && rest.bytes().all(|byte| byte.is_ascii_digit())
                    && rest
                        .parse::<u64>()
                        .is_ok_and(|number| (1..=9999).contains(&number)))
        })
    })
}

fn is_made_up_uuid(text: &str) -> bool {
    text.starts_with(schema::UUID.0) && schema::is_made_up_id(text)
}

/// The form of [`crate::schema`], or the same with one to nine digits behind the second: Codex leaves out zeros at the end.
fn is_time(text: &str) -> bool {
    let short = text.strip_suffix('Z').and_then(|rest| {
        let (start, more) = rest.split_once('.')?;
        ((1..=9).contains(&more.len()) && more.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| format!("{start}.000Z"))
    });
    short.is_some_and(|short| schema::fits(schema::Rule::Time, &short))
}

fn is_file(text: &str) -> bool {
    match text.split('/').collect::<Vec<_>>().as_slice() {
        [INDEX] => true,
        ["thread-writer-locks", lock] => lock.strip_suffix(".lock").is_some_and(is_made_up_uuid),
        ["sessions", year, month, day, file] => file
            .strip_prefix("rollout-")
            .and_then(|rest| rest.strip_suffix(".jsonl"))
            .and_then(|rest| rest.split_at_checked(20))
            .is_some_and(|(moment, thread)| {
                // Such as `2026-12-30T10-20-17-`, in the time of the place
                let written = moment
                    .strip_prefix(&format!("{year}-{month}-{day}T"))
                    .and_then(|clock| clock.strip_suffix('-'))
                    .map(|clock| format!("{year}-{month}-{day}T{}.000Z", clock.replace('-', ":")));
                written.is_some_and(|moment| is_time(&moment)) && is_made_up_uuid(thread)
            }),
        _ => false,
    }
}

/// Checks the folder with the recordings of Codex.
///
/// # Errors
/// When a file or a folder cannot be read.
pub fn check_recordings(folder: &Path) -> io::Result<Vec<Finding>> {
    let mut found = Vec::new();
    for system in fs::read_dir(folder)? {
        let system = system?;
        if system.file_name() != "linux" || !system.file_type()?.is_dir() {
            found.push(schema::unknown_entry());
            continue;
        }
        for entry in fs::read_dir(system.path())? {
            let entry = entry?;
            let file = entry.file_name();
            let name = NAMES
                .iter()
                .find(|name| file.to_str() == Some(&format!("{name}.jsonl")));
            let Some(name) = name.filter(|_| entry.file_type().is_ok_and(schema::is_own)) else {
                found.push(schema::unknown_entry());
                continue;
            };
            for (at, line) in fs::read_to_string(entry.path())?.lines().enumerate() {
                found.extend(check_line(line).into_iter().map(|finding| Finding {
                    place: format!("{FOLDER}/{name}.jsonl:{}{}", at + 1, finding.place),
                    what: finding.what,
                }));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compressed_file_holds_what_was_put_in() {
        for length in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK + 7] {
            let plain: Vec<u8> = (0..=u8::MAX).cycle().take(length).collect();
            let file = frame(&plain).unwrap();
            assert_eq!(content(&file).as_ref(), Some(&plain), "{length}");
            assert_eq!(content(file.split_last().unwrap().1), None, "{length}");
        }
    }
}
