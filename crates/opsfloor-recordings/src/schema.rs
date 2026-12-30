//! The closed list of what a recording may hold.
//!
//! A field that is not in the list MUST NOT be in a recording, and a listed field has to have the form of its rule. So text
//! that nobody thought of cannot slip through: it is refused for not being known, and not for looking private.

use crate::patterns;
use serde_json::Value;
use std::path::Path;
use std::{fs, io};

/// Stands for every text of a chat.
pub const REMOVED: &str = "Text removed";
/// Stands for the name of the computer.
pub const COMPUTER: &str = "computer";
/// The chats that there are recordings of.
pub const NAMES: [&str; 4] = ["alone", "subagents", "ended", "killed"];

/// The form that the value of a field has to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Holds other fields, or a list of such holders. A plain text in its place has to be [`REMOVED`].
    Fields,
    /// One of [`WORDS`].
    Word,
    /// A number, or a text of digits alone.
    Number,
    /// Yes or no.
    Flag,
    /// The name of a model.
    Model,
    /// A version, such as `2.1.358`.
    Version,
    /// A moment, such as `2026-12-29T10:00:00.000Z`.
    Time,
    /// An ID that we made up.
    Id,
    /// `Title` and a number, or the name of a tool.
    Title,
    /// [`REMOVED`], nothing, or the frame of a notification.
    Text,
    /// A folder that we made up.
    Folder,
    /// The system, and [`COMPUTER`].
    Computer,
    /// A file under `~/.claude`, with made-up names.
    File,
}

/// Every field that a recording may hold, wherever it stands.
const FIELDS: &[(&str, Rule)] = &[
    // The recording's own
    ("ms", Rule::Number),
    ("event", Rule::Word),
    ("how", Rule::Word),
    ("step", Rule::Word),
    ("file", Rule::File),
    ("json", Rule::Fields),
    ("line", Rule::Fields),
    ("sessions", Rule::Fields),
    // The status file, and `claude agents --json`
    ("pid", Rule::Number),
    ("sessionId", Rule::Id),
    ("cwd", Rule::Folder),
    ("startedAt", Rule::Number),
    ("procStart", Rule::Number),
    ("version", Rule::Version),
    ("peerProtocol", Rule::Number),
    ("kind", Rule::Word),
    ("entrypoint", Rule::Word),
    ("pidDomain", Rule::Computer),
    ("name", Rule::Title),
    ("nameSource", Rule::Word),
    ("nameSince", Rule::Number),
    ("formerNames", Rule::Title),
    ("status", Rule::Word),
    ("waitingFor", Rule::Word),
    ("updatedAt", Rule::Number),
    ("statusUpdatedAt", Rule::Number),
    // A line of a chat
    ("type", Rule::Word),
    ("operation", Rule::Word),
    ("timestamp", Rule::Time),
    ("uuid", Rule::Id),
    ("parentUuid", Rule::Id),
    ("promptId", Rule::Id),
    ("leafUuid", Rule::Id),
    ("isSidechain", Rule::Flag),
    ("isMeta", Rule::Flag),
    ("message", Rule::Fields),
    ("role", Rule::Word),
    ("content", Rule::Text),
    ("text", Rule::Text),
    ("thinking", Rule::Text),
    ("lastPrompt", Rule::Text),
    ("model", Rule::Model),
    ("requestedModel", Rule::Model),
    ("effort", Rule::Word),
    ("perTurnEffort", Rule::Word),
    ("stop_reason", Rule::Word),
    ("permissionMode", Rule::Word),
    ("promptSource", Rule::Word),
    ("turnOrigin", Rule::Word),
    ("origin", Rule::Fields),
    ("madeBy", Rule::Word),
    ("aiTitle", Rule::Title),
    ("customTitle", Rule::Title),
    ("agentName", Rule::Title),
    ("by", Rule::Word),
    ("at", Rule::Time),
    // The use of a tool, and its result
    ("id", Rule::Id),
    ("tool_use_id", Rule::Id),
    ("toolUseId", Rule::Id),
    ("sourceToolAssistantUUID", Rule::Id),
    ("input", Rule::Fields),
    ("command", Rule::Text),
    ("prompt", Rule::Text),
    ("run_in_background", Rule::Flag),
    ("subagent_type", Rule::Word),
    ("is_error", Rule::Flag),
    ("toolUseResult", Rule::Fields),
    ("interrupted", Rule::Flag),
    ("backgroundTaskId", Rule::Id),
    ("isAsync", Rule::Flag),
    ("resolvedModel", Rule::Model),
    // A subagent
    ("agentId", Rule::Id),
    ("parentAgentId", Rule::Id),
    ("agentType", Rule::Word),
    ("isBuiltIn", Rule::Flag),
    ("description", Rule::Title),
    ("spawnDepth", Rule::Number),
    ("requestShape", Rule::Word),
    ("requestNonInteractive", Rule::Flag),
    ("launchedOnNamedModel", Rule::Flag),
    ("pickedEffortModel", Rule::Model),
    ("finished", Rule::Flag),
];

/// Every word that a [`Rule::Word`] may be. They are Claude Code's own, or the recorder's.
pub const WORDS: &[&str] = &[
    // The recorder's
    "start",
    "exit",
    "step",
    "write",
    "append",
    "remove",
    "list",
    "closed",
    "killed",
    "prompt",
    "allow",
    "answer",
    "model",
    "effort",
    "title",
    "rename",
    "close",
    "kill",
    // Status, and what it waits for
    "idle",
    "busy",
    "waiting",
    "shell",
    "permission prompt",
    "input needed",
    "interactive",
    "sdk-cli",
    "derived",
    "auto",
    "user",
    // Kinds of lines
    "assistant",
    "attachment",
    "queue-operation",
    "last-prompt",
    "tools-used",
    "call-started",
    "cost-state",
    "ai-title",
    "custom-title",
    "agent-name",
    "session-owner",
    "atis-latch",
    "api-request",
    "api-request-blob",
    "api-request-shape",
    "api-request-route",
    "data-flow-records",
    "message",
    "text",
    "thinking",
    "tool_use",
    "tool_result",
    // Values in them
    "enqueue",
    "dequeue",
    "default",
    "sdk",
    "remote",
    "low",
    "medium",
    "high",
    "end_turn",
    "general-purpose",
    "foreground",
    "background",
    "async_launched",
    "completed",
    "failed",
    "stopped",
    "task-notification",
    "task_notification",
    "system",
    "human",
];

/// The tools whose names a recording may hold.
pub const TOOLS: &[&str] = &["Agent", "AskUserQuestion", "Bash", "PowerShell"];

/// The rule of a field, or nothing when a recording may not hold that field.
#[must_use]
pub fn rule(field: &str) -> Option<Rule> {
    FIELDS
        .iter()
        .find(|(name, _)| *name == field)
        .map(|(_, rule)| *rule)
}

/// Something that a recording must not hold. It names the place and never the value, because the value may be private.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The file, its line, and the way to the field.
    pub place: String,
    /// What is wrong there.
    pub what: &'static str,
}

/// Checks every file in a folder of recordings, and in the folders inside it. A place starts with the file and its line.
///
/// # Errors
/// When a file cannot be read.
pub fn check_folder(folder: &Path) -> io::Result<Vec<Finding>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(check_folder(&path)?);
            continue;
        }
        let short = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !NAMES.iter().any(|name| short == format!("{name}.jsonl")) {
            // The name itself is left out, because it may be private
            found.push(Finding {
                place: "A file".to_owned(),
                what: "is no recording",
            });
            continue;
        }
        for (at, line) in fs::read_to_string(&path)?.lines().enumerate() {
            found.extend(check_line(line).into_iter().map(|finding| Finding {
                place: format!("{short}:{}{}", at + 1, finding.place),
                what: finding.what,
            }));
        }
    }
    Ok(found)
}

/// Checks one line of a recording, against the closed list and against the patterns.
#[must_use]
pub fn check_line(line: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Object(fields)) => check_fields(&fields, "", &mut found),
        _ => found.push(Finding {
            place: String::new(),
            what: "is no JSON object",
        }),
    }
    found
}

fn check_fields(fields: &serde_json::Map<String, Value>, place: &str, found: &mut Vec<Finding>) {
    for (field, value) in fields {
        match rule(field) {
            Some(rule) => check_value(rule, value, &format!("{place}/{field}"), found),
            // The name of an unknown field may be private too, such as a path that is used as a key
            None => found.push(Finding {
                place: format!("{place}/?"),
                what: "is a field that is not in the list",
            }),
        }
    }
}

fn check_value(rule: Rule, value: &Value, place: &str, found: &mut Vec<Finding>) {
    match value {
        Value::Null | Value::Bool(_) => {}
        Value::Object(fields) => {
            if matches!(rule, Rule::Fields | Rule::Text) {
                check_fields(fields, place, found);
            } else {
                found.push(Finding {
                    place: place.to_owned(),
                    what: "holds fields, and must not",
                });
            }
        }
        Value::Array(items) => {
            for item in items {
                check_value(rule, item, place, found);
            }
        }
        Value::Number(_) => {
            if rule != Rule::Number {
                found.push(Finding {
                    place: place.to_owned(),
                    what: "is a number, and must not be",
                });
            }
        }
        Value::String(text) => {
            if !fits(rule, text) {
                found.push(Finding {
                    place: place.to_owned(),
                    what: "does not have the form of its field",
                });
            }
            for what in patterns::find(text) {
                found.push(Finding {
                    place: place.to_owned(),
                    what,
                });
            }
        }
    }
}

/// Whether a text has the form that its rule asks for.
#[must_use]
pub fn fits(rule: Rule, text: &str) -> bool {
    match rule {
        Rule::Fields => text == REMOVED,
        Rule::Word => WORDS.contains(&text),
        Rule::Number => !text.is_empty() && digits(text),
        Rule::Flag => false,
        Rule::Model => is_model(text),
        Rule::Version => {
            text.split('.').count() == 3
                && text.split('.').all(|part| !part.is_empty() && digits(part))
        }
        Rule::Time => is_time(text),
        Rule::Id => is_made_up_id(text),
        Rule::Title => {
            TOOLS.contains(&text)
                || text
                    .strip_prefix("Title ")
                    .is_some_and(|number| (1..=3).contains(&number.len()) && digits(number))
        }
        Rule::Text => text.is_empty() || text == REMOVED || is_notification(text),
        Rule::Folder => folders().any(|folder| folder == text),
        Rule::Computer => ["win32", "linux"]
            .iter()
            .any(|system| text == format!("{system}:{COMPUTER}")),
        Rule::File => is_file(text),
    }
}

fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_model(text: &str) -> bool {
    let families = ["haiku", "sonnet", "opus", "fable"];
    families.contains(&text)
        || text.strip_prefix("claude-").is_some_and(|rest| {
            let mut parts = rest.split('-');
            parts
                .next()
                .is_some_and(|family| families.contains(&family))
                && parts.clone().count() <= 3
                && parts.all(|part| (1..=8).contains(&part.len()) && digits(part))
        })
}

fn is_time(text: &str) -> bool {
    let form = "0000-00-00T00:00:00.000Z";
    text.len() == form.len()
        && text.bytes().zip(form.bytes()).all(|(byte, wanted)| {
            if wanted == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == wanted
            }
        })
}

/// How a made-up ID begins, and how many digits follow. No real one has only digits there: the first form is no random UUID,
/// and the others have at least five zeros in front.
pub type IdForm = (&'static str, usize);
/// The ID of a chat, of a line in it, or of a prompt.
pub const UUID: IdForm = ("00000000-0000-4000-8000-", 12);
/// The ID of one use of a tool.
pub const TOOL_USE: IdForm = ("toolu_", 24);
/// The ID of an answer of the model.
pub const MESSAGE: IdForm = ("msg_", 24);
/// The ID of a subagent.
pub const AGENT: IdForm = ("a", 16);
/// The ID of a shell command in the background.
pub const COMMAND: IdForm = ("b", 8);

/// Whether an ID is one that the cleaner made.
#[must_use]
pub fn is_made_up_id(text: &str) -> bool {
    [UUID, TOOL_USE, MESSAGE, AGENT, COMMAND]
        .iter()
        .any(|(start, length)| {
            text.strip_prefix(start).is_some_and(|rest| {
                rest.len() == *length && digits(rest) && rest.starts_with("00000")
            })
        })
}

/// The folder that stands for the one where the chat ran.
#[must_use]
pub fn folder_of(windows: bool, name: &str) -> String {
    if windows {
        format!(r"C:\work\{name}")
    } else {
        format!("/work/{name}")
    }
}

fn folders() -> impl Iterator<Item = String> {
    NAMES
        .iter()
        .flat_map(|name| [folder_of(true, name), folder_of(false, name)])
}

/// The name that Claude Code gives the folder of a project: every character but letters and digits becomes `-`.
#[must_use]
pub fn project_folder(folder: &str) -> String {
    folder
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect()
}

fn is_file(text: &str) -> bool {
    let parts: Vec<&str> = text.split('/').collect();
    match parts.as_slice() {
        ["sessions", file] => file.strip_suffix(".json").is_some_and(digits),
        ["projects", project, rest @ ..] => {
            folders().any(|folder| project_folder(&folder) == *project) && is_chat_file(rest)
        }
        _ => false,
    }
}

fn is_chat_file(parts: &[&str]) -> bool {
    match parts {
        [chat] => chat.strip_suffix(".jsonl").is_some_and(is_made_up_id),
        [chat, "custom-title.json"] => is_made_up_id(chat),
        [chat, "subagents", file] => {
            // While Claude Code replaces the file, it stands there under a second name for a moment
            let file = file.strip_suffix(".tmp.00000000").unwrap_or(file);
            is_made_up_id(chat)
                && file.strip_prefix("agent-").is_some_and(|rest| {
                    rest.strip_suffix(".meta.json")
                        .or_else(|| rest.strip_suffix(".jsonl"))
                        .is_some_and(is_made_up_id)
                })
        }
        _ => false,
    }
}

/// The frame of the message with which Claude Code tells a chat that a background task has ended.
#[must_use]
pub fn notification(task: &str, tool: &str, status: &str) -> String {
    format!(
        "<task-notification>\n<task-id>{task}</task-id>\n<tool-use-id>{tool}</tool-use-id>\n<status>{status}</status>\n</task-notification>"
    )
}

/// The text between a tag and its end.
#[must_use]
pub fn between<'text>(text: &'text str, tag: &str) -> Option<&'text str> {
    let (_, rest) = text.split_once(&format!("<{tag}>"))?;
    rest.split_once(&format!("</{tag}>"))
        .map(|(inner, _)| inner)
}

fn is_notification(text: &str) -> bool {
    let parts = (
        between(text, "task-id"),
        between(text, "tool-use-id"),
        between(text, "status"),
    );
    let (Some(task), Some(tool), Some(status)) = parts else {
        return false;
    };
    is_made_up_id(task)
        && is_made_up_id(tool)
        && WORDS.contains(&status)
        && text == notification(task, tool, status)
}
