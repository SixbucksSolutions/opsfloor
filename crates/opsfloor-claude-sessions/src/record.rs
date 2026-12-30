//! What a status file and an entry of `claude agents --json` say. Each field is read by itself, so that a new version of Claude
//! Code that changes one does not take the others with it.

use std::{fs, io::ErrorKind, path::Path};

use opsfloor_core::{agent::WaitingFor, source::State};
use serde_json::Value;

/// The link to a session of the Claude app is this and its `hostSessionId`. Tried on 2026-12-30: Terry pasted one into the address
/// bar of Chrome on Windows, and the app jumped to that chat. A click on a page is not tried (docs/existing-tools.md).
const OPEN_IN_APP: &str = "claude://claude.ai/epitaxy/";

/// What Claude Code calls this system in a status file.
const THIS_SYSTEM: &str = if cfg!(windows) {
    "win32"
} else if cfg!(target_os = "macos") {
    "darwin"
} else {
    "linux"
};

/// What a status file says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Record {
    /// The ID of the session.
    pub(crate) session: String,
    /// When its process started, as Claude Code writes it. It tells the process from a later one with the same number.
    pub(crate) started: Option<u64>,
    /// `None` when the file has no status.
    pub(crate) state: Option<State>,
    pub(crate) folder: Option<String>,
    pub(crate) open_url: Option<String>,
    /// Whether the process runs on this system. The number of any other means nothing here.
    pub(crate) is_here: bool,
}

/// What came of reading a status file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Reading {
    /// There is no such file.
    Missing,
    /// It cannot be read, or does not name a session. It may be half written.
    Unclear,
    /// It names a session.
    Clear(Record),
}

/// Reads a status file.
pub(crate) fn read(file: &Path) -> Reading {
    match fs::read(file) {
        Ok(bytes) => parse(&bytes).map_or(Reading::Unclear, Reading::Clear),
        Err(why) if why.kind() == ErrorKind::NotFound => Reading::Missing,
        Err(_locked) => Reading::Unclear,
    }
}

fn parse(bytes: &[u8]) -> Option<Record> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    Some(Record {
        session: text(&value, "sessionId")?.to_owned(),
        started: value
            .get("procStart")
            .and_then(|start| start.as_u64().or_else(|| start.as_str()?.parse().ok())),
        state: state(&value),
        folder: text(&value, "cwd").map(str::to_owned),
        open_url: text(&value, "hostSessionId").and_then(open_url),
        is_here: text(&value, "pidDomain")
            .and_then(|domain| domain.split(':').next())
            .is_none_or(|system| system == THIS_SYSTEM),
    })
}

/// The status of a session, which has the same words in a status file and in the list. `None` when there is none.
pub(crate) fn state(value: &Value) -> Option<State> {
    Some(match value.get("status")?.as_str() {
        Some("busy") => State::Working,
        Some("idle") => State::Idle,
        Some("waiting") => {
            State::Waiting(value.get("waitingFor").map(|what| match what.as_str() {
                Some("permission prompt") => WaitingFor::Permission,
                Some("input needed") => WaitingFor::Answer,
                _ => WaitingFor::Other,
            }))
        }
        _ => State::Unknown,
    })
}

pub(crate) fn text<'value>(value: &'value Value, field: &str) -> Option<&'value str> {
    value
        .get(field)?
        .as_str()
        .filter(|written| !written.is_empty())
}

/// The ID becomes part of a link that a person follows, so it may hold nothing but what such an ID is made of.
fn open_url(host_session: &str) -> Option<String> {
    host_session
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-'))
        .then(|| format!("{OPEN_IN_APP}{host_session}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn record(value: &Value) -> Record {
        parse(value.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn each_documented_status_has_its_state() {
        let waits = |what| json!({"status": "waiting", "waitingFor": what});
        for (value, expected) in [
            (json!({"status": "busy"}), State::Working),
            (json!({"status": "idle"}), State::Idle),
            (
                waits("permission prompt"),
                State::Waiting(Some(WaitingFor::Permission)),
            ),
            (
                waits("input needed"),
                State::Waiting(Some(WaitingFor::Answer)),
            ),
            (
                waits("sandbox request"),
                State::Waiting(Some(WaitingFor::Other)),
            ),
            (json!({"status": "waiting"}), State::Waiting(None)),
        ] {
            assert_eq!(state(&value), Some(expected), "{value}");
        }
    }

    #[test]
    fn a_status_that_we_do_not_know_is_never_idle() {
        for value in [
            json!({"status": "dreaming"}),
            json!({"status": 7}),
            json!({"status": null}),
        ] {
            assert_eq!(state(&value), Some(State::Unknown), "{value}");
        }
        assert_eq!(state(&json!({})), None);
    }

    #[test]
    fn a_field_that_changed_does_not_take_the_others_with_it() {
        let read = record(&json!({
            "sessionId": "made-up", "status": "busy", "cwd": ["/work"], "procStart": {}, "hostSessionId": 5
        }));
        assert_eq!(read.state, Some(State::Working));
        assert_eq!(
            (read.folder, read.started, read.open_url),
            (None, None, None)
        );
        assert!(read.is_here);
    }

    #[test]
    fn a_file_without_a_session_is_unclear() {
        for text in ["", "{", "[]", "{}", r#"{"sessionId": ""}"#] {
            assert_eq!(parse(text.as_bytes()), None, "{text}");
        }
    }

    #[test]
    fn only_a_session_of_the_claude_app_has_a_link() {
        let link = |host| record(&json!({"sessionId": "made-up", "hostSessionId": host})).open_url;
        assert_eq!(
            link("local_00000000-0000-4000-8000-000000000001").as_deref(),
            Some("claude://claude.ai/epitaxy/local_00000000-0000-4000-8000-000000000001")
        );
        assert_eq!(link("../settings?x=1"), None);
        assert_eq!(link(""), None);
        assert_eq!(record(&json!({"sessionId": "made-up"})).open_url, None);
    }

    #[test]
    fn a_process_of_another_system_is_not_here() {
        for (domain, is_here) in [
            (format!("{THIS_SYSTEM}:computer"), true),
            ("another:computer".to_owned(), false),
        ] {
            let read = record(&json!({"sessionId": "made-up", "pidDomain": domain}));
            assert_eq!(read.is_here, is_here, "{domain}");
        }
    }
}
