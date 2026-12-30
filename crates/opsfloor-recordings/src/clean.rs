//! Turns what the recorder saw into what may be public.
//!
//! It keeps the fields of the closed list and drops all others. Texts of a chat, titles, names and IDs become made-up ones, the
//! same one each time within a recording, so that links between files still hold. What it does not know stops it.

use crate::schema::{self, Rule};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Cleans one recording. `windows` says where it was made, and `name` which chat it is.
#[derive(Debug)]
pub struct Cleaner {
    windows: bool,
    name: String,
    real_folder: String,
    ids: HashMap<String, String>,
    counts: HashMap<&'static str, usize>,
    titles: Vec<String>,
}

impl Cleaner {
    /// `real_folder` is the folder where the chat ran.
    #[must_use]
    pub fn new(windows: bool, name: &str, real_folder: &str) -> Self {
        Self {
            windows,
            name: name.to_owned(),
            real_folder: real_folder.to_owned(),
            ids: HashMap::new(),
            counts: HashMap::new(),
            titles: Vec::new(),
        }
    }

    /// Cleans one event.
    ///
    /// # Errors
    /// When a field holds something that the cleaner does not know. The message names the field, and never the value.
    pub fn event(&mut self, event: &Value) -> Result<Value, String> {
        match event {
            Value::Object(fields) => self.fields(fields, ""),
            _ => Err("An event is no JSON object".to_owned()),
        }
    }

    fn fields(&mut self, fields: &Map<String, Value>, place: &str) -> Result<Value, String> {
        let kind = fields.get("type").and_then(Value::as_str);
        let is_tool = matches!(kind, Some("tool_use" | "call-started"));
        let mut kept = Map::new();
        for (field, value) in fields {
            let Some(rule) = schema::rule(field) else {
                continue;
            };
            let place = format!("{place}/{field}");
            // Only two kinds of lines hold a message of the chat. The others hold what was sent to the model, the
            // instructions included, and no field of an agent.
            if field == "message" && !matches!(kind, Some("user" | "assistant")) {
                continue;
            }
            // There it says how the user logged in. In all other places it says where a chat comes from
            if field == "via" && kind == Some("session-owner") {
                continue;
            }
            if is_tool
                && field == "name"
                && !value
                    .as_str()
                    .is_some_and(|tool| schema::TOOLS.contains(&tool))
            {
                return Err(format!("{place} is a tool that is not in the list"));
            }
            kept.insert(field.clone(), self.value(rule, value, &place)?);
        }
        Ok(Value::Object(kept))
    }

    fn value(&mut self, rule: Rule, value: &Value, place: &str) -> Result<Value, String> {
        match value {
            _ if !schema::fits_speed(rule, value) => {
                Err(format!("{place} is no speed that we know"))
            }
            Value::Object(fields) => self.fields(fields, place),
            Value::Array(items) => items
                .iter()
                .map(|item| self.value(rule, item, place))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array),
            Value::String(text) => self.text(rule, text, place).map(Value::String),
            Value::Number(number) if !schema::fits_number(rule, number) => {
                Err(format!("{place} is a number that must not be there"))
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => Ok(value.clone()),
        }
    }

    fn text(&mut self, rule: Rule, text: &str, place: &str) -> Result<String, String> {
        let unknown = || Err(format!("{place} holds something that is not in the list"));
        match rule {
            Rule::Id => self.id(text, place),
            Rule::Title if !schema::TOOLS.contains(&text) => Ok(self.title(text)),
            Rule::Text if text.is_empty() => Ok(String::new()),
            Rule::Text if text.starts_with("<task-notification>") => self.notification(text, place),
            Rule::Fields | Rule::Text => Ok(schema::REMOVED.to_owned()),
            Rule::Folder if text == self.real_folder => {
                Ok(schema::folder_of(self.windows, &self.name))
            }
            Rule::Computer => match text.split_once(':') {
                Some((system, _)) => Ok(format!("{system}:{}", schema::COMPUTER)),
                None => unknown(),
            },
            Rule::File => self.file(text, place),
            _ if schema::fits(rule, text) => Ok(text.to_owned()),
            _ => unknown(),
        }
    }

    fn title(&mut self, text: &str) -> String {
        let at = self
            .titles
            .iter()
            .position(|title| title == text)
            .unwrap_or_else(|| {
                self.titles.push(text.to_owned());
                self.titles.len() - 1
            });
        format!("Title {}", at + 1)
    }

    fn id(&mut self, text: &str, place: &str) -> Result<String, String> {
        if let Some(rest) = text.strip_prefix("local_") {
            return Ok(format!("local_{}", self.id(rest, place)?));
        }
        if let Some(known) = self.ids.get(text) {
            return Ok(known.clone());
        }
        let form = if text.len() == 36 && text.split('-').count() == 5 {
            schema::UUID
        } else if text.starts_with("toolu_") {
            schema::TOOL_USE
        } else if text.starts_with("msg_") {
            schema::MESSAGE
        } else if text.starts_with('a') && text.len() == 17 {
            schema::AGENT
        } else if text.starts_with('b') && text.len() == 9 {
            schema::COMMAND
        } else {
            return Err(format!("{place} is an ID of a form that we do not know"));
        };
        let (start, length) = form;
        let count = self.counts.entry(start).or_default();
        *count += 1;
        let made_up = format!("{start}{count:0length$}");
        self.ids.insert(text.to_owned(), made_up.clone());
        Ok(made_up)
    }

    fn notification(&mut self, text: &str, place: &str) -> Result<String, String> {
        let part = |tag| schema::between(text, tag).ok_or_else(|| format!("{place} has no {tag}"));
        let (task, tool, status) = (part("task-id")?, part("tool-use-id")?, part("status")?);
        if !schema::WORDS.contains(&status) {
            return Err(format!("{place} has a status that is not in the list"));
        }
        Ok(schema::notification(
            &self.id(task, place)?,
            &self.id(tool, place)?,
            status,
        ))
    }

    fn file(&mut self, text: &str, place: &str) -> Result<String, String> {
        let unknown = || format!("{place} is a file that we do not know");
        let made_up = match text.split('/').collect::<Vec<_>>().as_slice() {
            ["projects", _, rest @ ..] => {
                let project = schema::project_folder(&schema::folder_of(self.windows, &self.name));
                let rest = rest
                    .iter()
                    .map(|part| self.file_part(part, place))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("projects/{project}/{}", rest.join("/"))
            }
            _ => text.to_owned(),
        };
        if schema::fits(Rule::File, &made_up) {
            Ok(made_up)
        } else {
            Err(unknown())
        }
    }

    fn file_part(&mut self, part: &str, place: &str) -> Result<String, String> {
        if matches!(part, "subagents" | "custom-title.json") {
            return Ok(part.to_owned());
        }
        let (start, rest) = part
            .strip_prefix("agent-")
            .map_or(("", part), |rest| ("agent-", rest));
        let (id, end) = rest
            .split_once('.')
            .map_or((rest, ""), |(id, end)| (id, end));
        let end = match end.split_once(".tmp.") {
            Some((end, _)) => format!("{end}.tmp.00000000"),
            None => end.to_owned(),
        };
        let dot = if end.is_empty() { "" } else { "." };
        Ok(format!("{start}{}{dot}{end}", self.id(id, place)?))
    }
}

/// Cleans a whole recording: the first line of the raw one says where the chat ran.
///
/// # Errors
/// When a line cannot be cleaned, or when the check finds something in the cleaned one.
pub fn recording(windows: bool, name: &str, raw: &str) -> Result<String, String> {
    let mut lines = raw.lines();
    let head: Value = lines
        .next()
        .and_then(|line| serde_json::from_str(line).ok())
        .unwrap_or_else(|| json!({}));
    let real_folder = head
        .get("folder")
        .and_then(Value::as_str)
        .ok_or("The first line does not name the folder")?;
    let mut cleaner = Cleaner::new(windows, name, real_folder);
    let mut cleaned = String::new();
    for (at, line) in lines.enumerate() {
        let at = at + 2;
        let event =
            serde_json::from_str(line).map_err(|why| format!("Line {at} is no JSON: {why}"))?;
        let line = cleaner
            .event(&event)
            .map_err(|why| format!("Line {at}: {why}"))?
            .to_string();
        if let Some(finding) = schema::check_line(&line).first() {
            return Err(format!("Line {at}: {} {}", finding.place, finding.what));
        }
        cleaned.push_str(&line);
        cleaned.push('\n');
    }
    Ok(cleaned)
}
