//! Asks `claude agents --json`, which is documented, while the status files are not.

use std::{ffi::OsString, process::Stdio, time::Duration};

use opsfloor_core::source::State;
use serde_json::Value;
use tokio::{process::Command, time::timeout};
use tracing::{debug, warn};

use crate::record::{state, text};

/// It takes 0.2 to 0.5 s. A command that hangs must not hold the next question back for good.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

/// A session with a running process, as the list has it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Listed {
    pub(crate) pid: u32,
    pub(crate) session: String,
    pub(crate) folder: Option<String>,
    pub(crate) state: State,
}

/// The command that prints the list.
#[derive(Clone, Debug)]
pub(crate) struct ListCommand {
    program: OsString,
    args: Vec<OsString>,
}

impl ListCommand {
    pub(crate) const fn new(program: OsString, args: Vec<OsString>) -> Self {
        Self { program, args }
    }

    pub(crate) fn claude() -> Self {
        Self::new("claude".into(), vec!["agents".into(), "--json".into()])
    }

    /// Asks once. `None` when there is no answer: the files alone have to do then.
    pub(crate) async fn ask(self) -> Option<Vec<Listed>> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // Without this, a program without a window of its own opens one for the command.
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let output = match timeout(ANSWERS_WITHIN, command.output()).await {
            Ok(Ok(output)) if output.status.success() => output,
            Ok(Ok(output)) => {
                warn!(status = %output.status, "The command for the list of Claude's sessions failed");
                return None;
            }
            Ok(Err(why)) => {
                debug!(%why, "There is no command for the list of Claude's sessions");
                return None;
            }
            Err(_elapsed) => {
                warn!("The command for the list of Claude's sessions did not answer");
                return None;
            }
        };
        let listed = parse(&output.stdout);
        if listed.is_none() {
            warn!("The list of Claude's sessions cannot be understood");
        }
        listed
    }
}

/// `CREATE_NO_WINDOW` of Windows.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// An entry without a process or an ID is passed over: nothing could tell us when it changes.
fn parse(bytes: &[u8]) -> Option<Vec<Listed>> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let entry = |entry: &Value| {
        Some(Listed {
            pid: entry.get("pid")?.as_u64()?.try_into().ok()?,
            session: text(entry, "sessionId")?.to_owned(),
            folder: text(entry, "cwd").map(str::to_owned),
            state: state(entry).unwrap_or(State::Unknown),
        })
    };
    Some(value.as_array()?.iter().filter_map(entry).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_without_a_process_is_passed_over() {
        let listed = parse(
            br#"[
                {"kind": "background", "id": "made-up", "state": "blocked", "sessionId": "first"},
                {"kind": "interactive", "pid": 7, "status": "idle", "cwd": "/work", "sessionId": "second"},
                {"kind": "interactive", "pid": 8, "sessionId": "third"}
            ]"#,
        );
        let entry = |pid, session: &str, folder: Option<&str>, state| Listed {
            pid,
            session: session.to_owned(),
            folder: folder.map(str::to_owned),
            state,
        };
        assert_eq!(
            listed.unwrap(),
            [
                entry(7, "second", Some("/work"), State::Idle),
                entry(8, "third", None, State::Unknown)
            ]
        );
    }

    #[test]
    fn what_is_no_list_is_no_empty_list() {
        for text in ["", "{}", "Not signed in"] {
            assert_eq!(parse(text.as_bytes()), None, "{text}");
        }
    }

    #[tokio::test]
    async fn a_command_that_is_not_there_has_no_answer() {
        let command = ListCommand::new("opsfloor-no-such-command".into(), Vec::new());
        assert_eq!(command.ask().await, None);
    }
}
