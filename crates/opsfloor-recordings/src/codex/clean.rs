//! Turns what the recorder saw of Codex into what may be public.
//!
//! It keeps the fields of the closed list and drops all others. Texts of a chat, names and IDs become made-up ones, the same one
//! each time within a recording, so that links between files still hold. A kind of line that it does not know stops it.

use super::kinds::Rule;
use super::{ADDRESS, Allowed, DIGITS, INDEX, PREFIXES, fits, inside};
use crate::schema::{REMOVED, UUID};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Cleans one recording.
#[derive(Debug)]
struct Cleaner {
    name: String,
    real_folder: String,
    ids: HashMap<String, String>,
    titles: Vec<String>,
}

impl Cleaner {
    fn event(&mut self, event: Value) -> Result<Value, String> {
        let Value::Object(mut event) = event else {
            return Err("An event is no JSON object".to_owned());
        };
        let added = event.remove("line");
        let allowed = Allowed::of_event(&event).ok_or("It is an event that we do not know")?;
        let file = event.get("file").and_then(Value::as_str).map(str::to_owned);
        let mut cleaned = self.fields(allowed, &event, "")?;
        if let Some(added) = added {
            // The kind itself is left out of the message, since nobody knows what stands there
            let allowed = Allowed::of_line(file.as_deref(), &added)
                .ok_or("It is a kind of line that we do not know")?;
            let line = self
                .value(allowed, &added, "")?
                .ok_or("The line holds nothing that we know")?;
            cleaned.insert("line".to_owned(), line);
        }
        Ok(Value::Object(cleaned))
    }

    fn fields(
        &mut self,
        allowed: Allowed,
        fields: &Map<String, Value>,
        place: &str,
    ) -> Result<Map<String, Value>, String> {
        let mut kept = Map::new();
        for (field, value) in fields {
            if let Some(value) = self.value(allowed, value, &inside(place, field))? {
                kept.insert(field.clone(), value);
            }
        }
        Ok(kept)
    }

    /// The cleaned value, or nothing when it is dropped.
    fn value(
        &mut self,
        allowed: Allowed,
        value: &Value,
        place: &str,
    ) -> Result<Option<Value>, String> {
        let rule = allowed.rule(place);
        let has_inside = place.is_empty() || allowed.has_inside(place);
        if rule.is_none() && !has_inside && allowed.word_of_kind(place).is_none() {
            return Ok(None);
        }
        let unknown = || Err(format!("{place} holds something that is not in the list"));
        Ok(Some(match value {
            Value::Null => Value::Null,
            // Empty fields stay, since a reader meets them too
            Value::Object(fields) if has_inside => {
                Value::Object(self.fields(allowed, fields, place)?)
            }
            Value::Array(items) => {
                let mut kept = Vec::new();
                for item in items {
                    kept.extend(self.value(allowed, item, place)?);
                }
                Value::Array(kept)
            }
            Value::String(text) => match rule {
                Some(rule) => Value::String(self.text(rule, text, place)?),
                // It is compared with the list once more, and not trusted for its place
                None if allowed.word_of_kind(place) == Some(text) => value.clone(),
                None => return unknown(),
            },
            Value::Bool(_) if rule == Some(Rule::Flag) => value.clone(),
            Value::Number(number) => match rule {
                Some(Rule::Number(least, most))
                    if number
                        .as_i64()
                        .is_some_and(|number| (least..=most).contains(&number)) =>
                {
                    value.clone()
                }
                _ => return unknown(),
            },
            Value::Object(_) | Value::Bool(_) => return unknown(),
        }))
    }

    fn text(&mut self, rule: Rule, text: &str, place: &str) -> Result<String, String> {
        let unknown = || Err(format!("{place} holds something that is not in the list"));
        match rule {
            Rule::Id => self.id(text, place),
            Rule::Text if text.is_empty() => Ok(String::new()),
            Rule::Text => Ok(REMOVED.to_owned()),
            Rule::Title => Ok(self.title(text)),
            Rule::Folder if text == self.real_folder => Ok(format!("/work/{}", self.name)),
            Rule::Folder if text.strip_prefix(ADDRESS) == Some(&self.real_folder) => {
                Ok(format!("{ADDRESS}/work/{}", self.name))
            }
            Rule::File => {
                let file = self.file(text, place)?;
                if fits(rule, &file) {
                    Ok(file)
                } else {
                    unknown()
                }
            }
            _ if fits(rule, text) => Ok(text.to_owned()),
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
        let unknown = || format!("{place} is an ID of a form that we do not know");
        // The longest one that fits. The empty one is for a UUID alone
        let prefix = PREFIXES
            .iter()
            .filter(|prefix| text.starts_with(**prefix))
            .max_by_key(|prefix| prefix.len())
            .ok_or_else(unknown)?;
        let rest = text.strip_prefix(prefix).ok_or_else(unknown)?;
        let is_uuid = rest.len() == 36 && rest.split('-').count() == 5;
        let is_run = !prefix.is_empty()
            && !rest.is_empty()
            && rest.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !is_uuid && !is_run {
            return Err(unknown());
        }
        let count = self.ids.len() + 1;
        let made_up = self.ids.entry(rest.to_owned()).or_insert_with(|| {
            if is_uuid {
                format!("{}{count:0length$}", UUID.0, length = UUID.1)
            } else {
                format!("{count:0DIGITS$}")
            }
        });
        Ok(format!("{prefix}{made_up}"))
    }

    fn file(&mut self, text: &str, place: &str) -> Result<String, String> {
        if text == INDEX {
            return Ok(text.to_owned());
        }
        // The ID of the thread stands right before the ending
        let unknown = || format!("{place} is a file that we do not know");
        let (start, ending) = text.rsplit_once('.').ok_or_else(unknown)?;
        let (start, thread) = start
            .len()
            .checked_sub(36)
            .and_then(|at| start.split_at_checked(at))
            .ok_or_else(unknown)?;
        Ok(format!("{start}{}.{ending}", self.id(thread, place)?))
    }
}

/// Cleans a whole recording of the chat `name`: the first line of the raw one says where the chat ran.
///
/// # Errors
/// When a line cannot be cleaned, or when the check finds something in the cleaned one. The message names the place, and never
/// the value.
pub fn recording(name: &str, raw: &str) -> Result<String, String> {
    let mut lines = raw.lines();
    let real_folder = lines
        .next()
        .and_then(|line| serde_json::from_str::<Value>(line).ok())
        .and_then(|head| head.get("folder")?.as_str().map(str::to_owned))
        .ok_or("The first line does not name the folder")?;
    let mut cleaner = Cleaner {
        name: name.to_owned(),
        real_folder,
        ids: HashMap::new(),
        titles: Vec::new(),
    };
    let mut cleaned = String::new();
    for (at, line) in lines.enumerate() {
        let at = at + 2;
        let event =
            serde_json::from_str(line).map_err(|why| format!("Line {at} is no JSON: {why}"))?;
        let line = cleaner
            .event(event)
            .map_err(|why| format!("Line {at}: {why}"))?
            .to_string();
        if let Some(finding) = super::check_line(&line).first() {
            return Err(format!("Line {at}: {} {}", finding.place, finding.what));
        }
        cleaned.push_str(&line);
        cleaned.push('\n');
    }
    Ok(cleaned)
}
