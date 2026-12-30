//! The closed list of what a recording may hold.
//!
//! A field that is not in the list MUST NOT be in a recording, and a listed field has to have the form of its rule. So text
//! that nobody thought of cannot slip through: it is refused for not being known, and not for looking private.

use crate::patterns;
use serde_json::{Number, Value};
use std::fs::{self, FileType};
use std::io;
use std::path::Path;

/// Stands for every text of a chat.
pub const REMOVED: &str = "Text removed";
/// Stands for the name of the computer.
pub const COMPUTER: &str = "computer";
/// The chats that there are recordings of.
pub const NAMES: [&str; 4] = ["alone", "subagents", "ended", "killed"];
/// The recordings that show who started whom. Each has more than one chat, and `launched` has no program.
pub const FAMILIES: [&str; 2] = ["launched", "cleared"];
/// The systems that they were made on, and so the only folders for them.
pub const SYSTEMS: [&str; 2] = ["windows", "linux"];
/// Every file of this crate, apart from the recordings. A new one has to be added here, so that no raw recording lies beside
/// them unseen.
const FILES: [&str; 15] = [
    "Cargo.toml",
    "README.md",
    "src/bin/clean.rs",
    "src/bin/record-codex.rs",
    "src/bin/record.rs",
    "src/clean.rs",
    "src/codex.rs",
    "src/codex/clean.rs",
    "src/codex/kinds.rs",
    "src/lib.rs",
    "src/patterns.rs",
    "src/schema.rs",
    "tests/codex.rs",
    "tests/private_data.rs",
    "tests/replay.rs",
];

/// The form that the value of a field has to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Holds other fields, or a list of such holders. A plain text in its place has to be [`REMOVED`].
    Fields,
    /// One of [`WORDS`].
    Word,
    /// One of [`SPEEDS`], or null. Nothing else, not even yes or no.
    Speed,
    /// A number from the first to the second. A wider one could hold a phone number, or the number of an account.
    Number(u64, u64),
    /// The start of a process, as a text of digits, in the way that Windows or Linux counts.
    ProcessStart,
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

/// The number of a process. Linux gives none above this.
const PID: Rule = Rule::Number(1, 1 << 22);
/// Milliseconds since 1970, from the start of 2026 to the end of 2030.
const MOMENT: Rule = Rule::Number(1_767_225_600_000, 1_924_991_999_999);

/// Every field that a recording may hold, wherever it stands.
const FIELDS: &[(&str, Rule)] = &[
    // The recording's own
    ("ms", Rule::Number(0, 3_600_000)),
    ("event", Rule::Word),
    ("how", Rule::Word),
    ("step", Rule::Word),
    ("file", Rule::File),
    ("json", Rule::Fields),
    ("line", Rule::Fields),
    ("sessions", Rule::Fields),
    // The status file, and `claude agents --json`
    ("pid", PID),
    ("sessionId", Rule::Id),
    ("hostSessionId", Rule::Id),
    ("cwd", Rule::Folder),
    ("startedAt", MOMENT),
    ("procStart", Rule::ProcessStart),
    ("version", Rule::Version),
    ("peerProtocol", Rule::Number(0, 99)),
    ("kind", Rule::Word),
    ("entrypoint", Rule::Word),
    ("pidDomain", Rule::Computer),
    ("name", Rule::Title),
    ("nameSource", Rule::Word),
    ("nameSince", MOMENT),
    ("formerNames", Rule::Title),
    ("status", Rule::Word),
    ("waitingFor", Rule::Word),
    ("updatedAt", MOMENT),
    ("statusUpdatedAt", MOMENT),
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
    // It holds counts and prices too, and of all that only the speed stays
    ("usage", Rule::Fields),
    ("speed", Rule::Speed),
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
    // Where a chat comes from. Its list is `sessions`
    ("v", Rule::Number(1, 9)),
    ("via", Rule::Word),
    ("started", Rule::Id),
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
    ("spawnDepth", Rule::Number(0, 9)),
    ("requestShape", Rule::Word),
    ("requestNonInteractive", Rule::Flag),
    ("launchedOnNamedModel", Rule::Flag),
    ("pickedEffortModel", Rule::Model),
    ("modelNotNamed", Rule::Flag),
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
    "unreadable",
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
    "claude-desktop",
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
    "xhigh",
    "max",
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
    // Where a chat comes from. `clear` is a step of the recorder too
    "derived-from",
    "claude_code_session",
    "unknown",
    "launch",
    "subprocess",
    "clear",
    "compact",
    "mode",
];

/// The speeds of an answer, as the API's documentation names them (read on 2026-12-30). A recording may hold no other.
pub const SPEEDS: &[&str] = &["standard", "fast"];

/// The tools whose names a recording may hold.
pub const TOOLS: &[&str] = &["Agent", "AskUserQuestion", "Bash", "PowerShell"];

/// The names of all recordings.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    NAMES.into_iter().chain(FAMILIES)
}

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

/// Checks the whole crate: every recording, and that no file lies in it that is not known.
///
/// # Errors
/// When a file or a folder cannot be read.
pub fn check_crate(root: &Path) -> io::Result<Vec<Finding>> {
    let mut found = check_recordings(&root.join("recordings"))?;
    let mut folders = vec![(root.to_path_buf(), String::new())];
    while let Some((folder, place)) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let inside = format!("{place}{}", entry.file_name().to_string_lossy());
            // A link counts as unknown, wherever it leads
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if inside != "recordings" {
                    folders.push((entry.path(), format!("{inside}/")));
                }
            } else if !(is_own(kind) && FILES.contains(&inside.as_str())) {
                found.push(unknown_entry());
            }
        }
    }
    Ok(found)
}

/// Checks a folder that holds a folder for each system, with the recordings in it, and one for those of Codex.
///
/// # Errors
/// When a file or a folder cannot be read.
pub fn check_recordings(folder: &Path) -> io::Result<Vec<Finding>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        match SYSTEMS.iter().find(|system| name == **system) {
            Some(system) if entry.file_type()?.is_dir() => {
                check_system(&entry.path(), system, &mut found)?;
            }
            None if name == "codex" && entry.file_type()?.is_dir() => {
                found.extend(crate::codex::check_recordings(&entry.path())?);
            }
            _ => found.push(unknown_entry()),
        }
    }
    Ok(found)
}

fn check_system(folder: &Path, system: &str, found: &mut Vec<Finding>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file = entry.file_name();
        let known = all_names().find(|name| file.to_str() == Some(&format!("{name}.jsonl")));
        // A link is refused: what it leads to is not in the repository
        let is_file = is_own(entry.file_type()?);
        let Some(name) = known.filter(|_| is_file) else {
            found.push(unknown_entry());
            continue;
        };
        for (at, line) in fs::read_to_string(entry.path())?.lines().enumerate() {
            found.extend(check_line(line).into_iter().map(|finding| Finding {
                place: format!("{system}/{name}.jsonl:{}{}", at + 1, finding.place),
                what: finding.what,
            }));
        }
    }
    Ok(())
}

/// Whether it is a file that lies here itself, and no link to one.
pub(crate) fn is_own(kind: FileType) -> bool {
    !kind.is_symlink() && !kind.is_dir()
}

/// The name itself is left out, because it may be private.
pub(crate) fn unknown_entry() -> Finding {
    Finding {
        place: "A file or a folder".to_owned(),
        what: "does not belong here: compare what lies there with the lists in src/schema.rs",
    }
}

/// Checks one line of a recording, against the closed list and against the patterns.
#[must_use]
pub fn check_line(line: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut refuse = |what| {
        found.push(Finding {
            place: String::new(),
            what,
        });
    };
    let Ok(Value::Object(fields)) = serde_json::from_str(line) else {
        refuse("is no JSON object");
        return found;
    };
    // A field that is there twice, for example: only the last one is read, and the first one would be passed over
    let written = Value::Object(fields.clone()).to_string();
    if written != line {
        refuse("is not written as the cleaner writes it");
    }
    check_fields(&fields, "", &mut found);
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
        _ if !fits_speed(rule, value) => found.push(Finding {
            place: place.to_owned(),
            what: "is no speed that we know",
        }),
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
        Value::Number(number) => {
            if !fits_number(rule, number) {
                found.push(Finding {
                    place: place.to_owned(),
                    what: "is a number that must not be there",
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

/// Whether a value may stand where a speed is. For every other rule, this says yes.
#[must_use]
pub fn fits_speed(rule: Rule, value: &Value) -> bool {
    rule != Rule::Speed
        || value.is_null()
        || value.as_str().is_some_and(|word| SPEEDS.contains(&word))
}

/// Whether a number may stand where its rule is.
#[must_use]
pub fn fits_number(rule: Rule, number: &Number) -> bool {
    let Rule::Number(least, most) = rule else {
        return false;
    };
    number
        .as_u64()
        .is_some_and(|number| (least..=most).contains(&number))
}

/// Whether a text has the form that its rule asks for.
#[must_use]
pub fn fits(rule: Rule, text: &str) -> bool {
    match rule {
        Rule::Fields => text == REMOVED,
        Rule::Word => WORDS.contains(&text),
        Rule::Speed => SPEEDS.contains(&text),
        Rule::Number(..) | Rule::Flag => false,
        Rule::ProcessStart => is_process_start(text),
        Rule::Model => is_model(text),
        Rule::Version => {
            text.split('.').count() == 3
                && text
                    .split('.')
                    .all(|part| (1..=3).contains(&part.len()) && digits(part))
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
                && parts.all(|part| {
                    // A part of the version, or the day of the release
                    let day = part.len() == 8 && part.starts_with("202");
                    (day || (1..=2).contains(&part.len())) && digits(part)
                })
        })
}

fn is_time(text: &str) -> bool {
    let form = "0000-00-00T00:00:00.000Z";
    let formed = text.len() == form.len()
        && text.bytes().zip(form.bytes()).all(|(byte, wanted)| {
            if wanted == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == wanted
            }
        });
    // The numbers have to be a moment too, or a long number could hide in the form of one
    let numbers = text
        .split(['-', 'T', ':', '.', 'Z'])
        .filter_map(|part| part.parse::<u64>().ok());
    formed
        && numbers
            .zip([
                (2026, 2030),
                (1, 12),
                (1, 31),
                (0, 23),
                (0, 59),
                (0, 59),
                (0, 999),
            ])
            .all(|(number, (least, most))| (least..=most).contains(&number))
}

/// Whether a text is the start of a process. Windows counts 100 ns since the year 1601, and this allows the years 2026 to
/// 2030. Linux counts ticks since the machine started, a hundred in a second, and this allows seven digits, or 27 hours.
fn is_process_start(text: &str) -> bool {
    !text.starts_with('0')
        && digits(text)
        && text.parse::<u64>().is_ok_and(|start| {
            matches!(start, 1..=9_999_999 | 134_116_992_000_000_000..=135_694_655_999_999_999)
        })
}

/// How a made-up ID begins, and how many digits follow. They are a number up to 9999 with zeros in front, so no real ID and no
/// other number fits.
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
    // The Claude app puts this in front of the ID of its own session
    let text = text.strip_prefix("local_").unwrap_or(text);
    [UUID, TOOL_USE, MESSAGE, AGENT, COMMAND]
        .iter()
        .any(|(start, length)| {
            text.strip_prefix(start).is_some_and(|rest| {
                rest.len() == *length
                    && digits(rest)
                    && rest
                        .parse::<u64>()
                        .is_ok_and(|number| (1..=9999).contains(&number))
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
    all_names().flat_map(|name| [folder_of(true, name), folder_of(false, name)])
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
        ["sessions", file] => file.strip_suffix(".json").is_some_and(|pid| {
            !pid.starts_with('0')
                && digits(pid)
                && pid
                    .parse()
                    .is_ok_and(|pid: u64| fits_number(PID, &pid.into()))
        }),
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
