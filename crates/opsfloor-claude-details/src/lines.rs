//! What the lines of a chat's file say about its agent.
//!
//! These lines hold the whole chat. Only what is named in [`Said`] is kept, and none of it is text that somebody wrote.

use std::{borrow::Cow, collections::BTreeMap};

use jiff::Timestamp;
use opsfloor_core::agent::Speed;
use serde::Deserialize;
use serde_json::Value;

use crate::origin::Origin;

/// The tools that run a shell command.
const SHELLS: [&str; 2] = ["Bash", "PowerShell"];

/// How the last line of a subagent begins that somebody stopped. Nothing else records it: its note never says `finished` then.
const STOPPED: &str = "[Request interrupted by user";

/// A line that is no JSON.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Broken;

/// The one field that says whether a line has to be read whole.
#[derive(Deserialize)]
struct Head<'line> {
    #[serde(borrow, default, rename = "type")]
    kind: Option<Cow<'line, str>>,
}

/// A tool that was called, and has not ended as far as its result says.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Tool {
    id: String,
    /// The message that called it.
    message: Option<String>,
    at: Option<Timestamp>,
    /// Whether it runs a shell command.
    is_command: bool,
    /// Whether it was called to run in the background.
    background: bool,
    /// The number of its task, once it runs in the background.
    task: Option<String>,
    /// Whether it runs in the background now. Then its result came already, and a notification says when it ends.
    launched: bool,
    /// The task that it stops.
    stops: Option<String>,
}

/// What decides which commands count.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// Since when the agent has been in its program. What was called before that ran under another one.
    pub(crate) since: Timestamp,
    /// The agent has finished its turn, so only what is in the background can still run.
    pub(crate) idle: bool,
    /// Somebody has to allow something, and nobody can tell what.
    pub(crate) waiting: bool,
}

/// What a chat's file said so far.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Said {
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    /// How fast the last answer was made. `None` before the first one, and when its word is not known.
    pub(crate) speed: Option<Speed>,
    pub(crate) folder: Option<String>,
    /// Who started the chat, and what it was before a `/clear`. The last line that says so counts.
    pub(crate) origin: Origin,
    /// The time of the first line that has one.
    pub(crate) began: Option<Timestamp>,
    /// Whether the last thing that happened is that somebody stopped the agent. It can go on after that.
    pub(crate) stopped: bool,
    /// When each task ended, by its own number and by the ID of the call that began it. A session's file has those of its subagents.
    ended: BTreeMap<String, Timestamp>,
    tools: Vec<Tool>,
    /// Calls that surely run. The line that says so can come before the one with the call.
    started: Vec<String>,
    /// The time of the last line that has one.
    last: Option<Timestamp>,
    /// A line could not be read, and this was the time of the one before it.
    lost: Option<Timestamp>,
}

impl Said {
    /// Takes in one line.
    pub(crate) fn take(&mut self, line: &[u8]) -> Result<(), Broken> {
        if line.trim_ascii().is_empty() {
            return Ok(());
        }
        let head: Head<'_> = serde_json::from_slice(line).map_err(|_text| Broken)?;
        match head.kind.as_deref() {
            Some("assistant") => self.answer(&whole(line)?),
            Some("user") => self.input(&whole(line)?),
            Some("derived-from") => self.origin = Origin::from_line(&whole(line)?),
            Some("call-started") => {
                self.started
                    .extend(text(&whole(line)?, "toolUseId").map(str::to_owned));
            }
            Some("queue-operation") => {
                let line = whole(line)?;
                if text(&line, "operation") == Some("enqueue") {
                    self.notice(&line, text(&line, "content"));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A line was lost for good.
    pub(crate) fn lose(&mut self) {
        self.lost = self.last;
    }

    /// When a task ended, by its number or by the call that began it.
    pub(crate) fn ended(&self, id: &str) -> Option<Timestamp> {
        self.ended.get(id).copied()
    }

    /// The tasks of all commands that went to the background since then.
    pub(crate) fn in_background(&self, since: Option<Timestamp>) -> impl Iterator<Item = &str> {
        self.tools
            .iter()
            .filter(move |tool| tool.is_command && tool.launched && tool.at >= since)
            .filter(|tool| self.ended(&tool.id).is_none())
            .filter_map(|tool| tool.task.as_deref())
    }

    /// How many shell commands run now. `ended` says of a call or a task whether it is over. `None` when that is not sure.
    pub(crate) fn commands(&self, now: Moment, ended: impl Fn(&str) -> bool) -> Option<u32> {
        if self.lost.is_some_and(|lost| lost >= now.since) {
            return None;
        }
        let mut count: u32 = 0;
        let mut first = true;
        for tool in &self.tools {
            if tool.at? < now.since {
                continue;
            }
            if tool.launched {
                let over = ended(&tool.id) || tool.task.as_deref().is_some_and(&ended);
                count += u32::from(tool.is_command && !over);
                continue;
            }
            // Several calls of one message can wait for each other, and the file does not say so. Only the first one surely runs.
            let is_first = std::mem::replace(&mut first, false);
            if now.idle || !tool.is_command {
                continue;
            }
            if self.started.contains(&tool.id) || (is_first && !now.waiting) {
                count += 1;
            } else {
                return None;
            }
        }
        Some(count)
    }

    /// A line in which the model answers.
    fn answer(&mut self, line: &Value) {
        self.note(line);
        self.stopped = false;
        let Some(message) = line.get("message") else {
            return;
        };
        // Claude Code writes some answers itself, such as one about an error. They name no real model.
        if let Some(model) =
            text(message, "model").filter(|model| !model.is_empty() && !model.starts_with('<'))
        {
            self.model = Some(model.to_owned());
            self.effort = text(line, "effort")
                .filter(|effort| !effort.is_empty())
                .map(str::to_owned);
            self.speed = speed(message);
        }
        let id = text(message, "id");
        // The model answers again only when it has the result of each call, so the earlier ones are over
        let (open, over): (Vec<Tool>, Vec<Tool>) = std::mem::take(&mut self.tools)
            .into_iter()
            .partition(|tool| tool.launched || tool.message.as_deref() == id);
        self.tools = open;
        self.started
            .retain(|started| over.iter().all(|tool| tool.id != *started));
        for block in blocks(message) {
            if text(block, "type") != Some("tool_use") {
                continue;
            }
            let Some(call) = text(block, "id") else {
                continue;
            };
            let input = block.get("input");
            let name = text(block, "name").unwrap_or_default();
            self.tools.push(Tool {
                id: call.to_owned(),
                message: id.map(str::to_owned),
                at: time(line),
                is_command: SHELLS.contains(&name),
                background: input
                    .and_then(|input| input.get("run_in_background"))
                    .and_then(Value::as_bool)
                    .unwrap_or_default(),
                task: None,
                launched: false,
                stops: input
                    .filter(|_| name == "TaskStop")
                    .and_then(|input| text(input, "task_id"))
                    .map(str::to_owned),
            });
        }
    }

    /// A line in which the model gets something: the results of its calls, or what a person or Claude Code tells it.
    fn input(&mut self, line: &Value) {
        self.note(line);
        self.stopped = false;
        let Some(message) = line.get("message") else {
            return;
        };
        if line.get("origin").and_then(|origin| text(origin, "kind")) == Some("task-notification") {
            self.notice(line, text(message, "content"));
        }
        for block in blocks(message) {
            match text(block, "type") {
                Some("tool_result") => self.result(line, block),
                Some("text") => {
                    self.stopped =
                        text(block, "text").is_some_and(|text| text.starts_with(STOPPED));
                }
                _ => {}
            }
        }
    }

    /// The result of one call.
    fn result(&mut self, line: &Value, block: &Value) {
        let id = text(block, "tool_use_id");
        let Some(at) = self
            .tools
            .iter()
            .position(|tool| Some(tool.id.as_str()) == id)
        else {
            return;
        };
        let mut tool = self.tools.remove(at);
        self.started.retain(|started| *started != tool.id);
        if block.get("is_error").and_then(Value::as_bool) == Some(true) {
            return;
        }
        if let (Some(task), Some(when)) = (tool.stops.take(), time(line)) {
            // No notification comes for a command that the model stopped
            self.ended.insert(task, when);
            return;
        }
        tool.task = line
            .get("toolUseResult")
            .and_then(|result| text(result, "backgroundTaskId"))
            // A subagent's file does not have that field
            .or_else(|| background_task(block))
            .map(str::to_owned);
        if tool.is_command && (tool.background || tool.task.is_some()) {
            tool.launched = true;
            self.tools.insert(at, tool);
        }
    }

    /// Claude Code tells the model that a task ended.
    fn notice(&mut self, line: &Value, content: Option<&str>) {
        // What comes after the summary is text of the chat
        let Some(head) = content
            .and_then(|content| content.strip_prefix("<task-notification>"))
            .and_then(|content| content.split("<summary>").next())
        else {
            return;
        };
        // Without a status it says something else about a task that goes on
        if let (Some(when), Some(_status)) = (time(line), tag(head, "status")) {
            for name in ["task-id", "tool-use-id"] {
                if let Some(id) = tag(head, name) {
                    self.ended.insert(id.to_owned(), when);
                }
            }
        }
    }

    /// What every line of the chat itself has.
    fn note(&mut self, line: &Value) {
        self.last = time(line).or(self.last);
        self.began = self.began.or(self.last);
        if let Some(folder) = text(line, "cwd") {
            self.folder = Some(folder.to_owned());
        }
    }
}

fn whole(line: &[u8]) -> Result<Value, Broken> {
    serde_json::from_slice(line).map_err(|_text| Broken)
}

fn text<'value>(value: &'value Value, key: &str) -> Option<&'value str> {
    value.get(key)?.as_str()
}

/// The speed of an answer. Every line of one answer says the same. A word that we do not know gives none, and never the usual speed.
fn speed(message: &Value) -> Option<Speed> {
    match text(message.get("usage")?, "speed")? {
        "standard" => Some(Speed::Standard),
        "fast" => Some(Speed::Fast),
        _ => None,
    }
}

fn time(line: &Value) -> Option<Timestamp> {
    text(line, "timestamp")?.parse().ok()
}

fn blocks(message: &Value) -> impl Iterator<Item = &Value> {
    message
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// What stands in `<name>` in a notification.
fn tag<'text>(notification: &'text str, name: &str) -> Option<&'text str> {
    let (_, after) = notification.split_once(&format!("<{name}>"))?;
    let (inside, _) = after.split_once(&format!("</{name}>"))?;
    Some(inside.trim())
}

/// The number of the task that a command became, from the sentence that Claude Code gives as its result. Seen with 2.1.358 are
/// `Command running in background with ID: b77qic2ph.` and `Command did not complete … moved to the background (ID: b8nj9vnbw).`.
fn background_task(block: &Value) -> Option<&str> {
    let content = block.get("content")?;
    let said = content
        .as_str()
        .or_else(|| text(content.as_array()?.first()?, "text"))?;
    let (sentence, after) = said.strip_prefix("Command ")?.split_once("ID: ")?;
    if sentence.len() > 120 || !sentence.contains("background") {
        return None;
    }
    let end = after
        .find(|letter: char| !letter.is_ascii_alphanumeric())
        .unwrap_or(after.len());
    after.get(..end).filter(|task| !task.is_empty())
}
