//! The programs that run a session each, as `sessions/<pid>.json` names them, and whether they still run.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use serde_json::Value;
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

/// A `claude` that runs a session, by its own file. The file stays when the program is killed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Program {
    /// The number of the process.
    pub pid: u32,
    /// When the process started, as Claude Code writes it. What it counts is different on each system.
    pub process_start: Option<String>,
    /// When the program started. Without it, nobody can tell which of the session's subagents are from an earlier program.
    pub started_at: Option<Timestamp>,
    /// The ID of the session that it runs.
    pub session: String,
    /// Where it works.
    pub folder: Option<PathBuf>,
    /// The title of its session.
    pub title: Option<String>,
    /// It has finished its turn.
    pub idle: bool,
    /// It waits for a person.
    pub waiting: bool,
}

impl Program {
    /// Reads the text of a file. `None` when it is not whole, or lacks the number of the process or the session.
    pub(crate) fn from_json(text: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(text).ok()?;
        let text = |key: &str| {
            let text = json.get(key)?.as_str()?;
            (!text.is_empty()).then(|| text.to_owned())
        };
        let status = json.get("status").and_then(Value::as_str);
        Some(Self {
            pid: u32::try_from(json.get("pid")?.as_u64()?).ok()?,
            process_start: text("procStart"),
            started_at: json
                .get("startedAt")
                .and_then(Value::as_i64)
                .and_then(|started| Timestamp::from_millisecond(started).ok()),
            session: text("sessionId")?,
            folder: text("cwd").map(PathBuf::from),
            title: text("name"),
            idle: status == Some("idle"),
            waiting: status == Some("waiting"),
        })
    }
}

/// Which of these programs still run, by their process numbers. `None` when the system does not say.
#[must_use]
pub fn running(programs: &[Program]) -> Option<BTreeSet<u32>> {
    if programs.is_empty() {
        return Some(BTreeSet::new());
    }
    let pids: Vec<Pid> = programs
        .iter()
        .map(|program| Pid::from_u32(program.pid))
        .collect();
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    let running = programs
        .iter()
        .filter(|program| {
            system
                .process(Pid::from_u32(program.pid))
                // A program that was killed stays as a zombie until its parent asks for it
                .filter(|process| {
                    !matches!(
                        process.status(),
                        ProcessStatus::Zombie | ProcessStatus::Dead
                    )
                })
                .is_some_and(|process| is_same(program, process.start_time()))
        })
        .map(|program| program.pid);
    Some(running.collect())
}

/// Whether the process is the one that wrote the file, and not a later one with the same number. `started` is in
/// seconds since 1970, and 0 when the system does not say.
fn is_same(program: &Program, started: u64) -> bool {
    let Some(noted) = program
        .process_start
        .as_deref()
        .and_then(|noted| noted.parse::<u64>().ok())
    else {
        // Then the number alone has to do
        return true;
    };
    if cfg!(target_os = "linux") {
        // Compared exactly, since the time in seconds moves when somebody sets the clock
        ticks(program.pid).is_none_or(|ticks| ticks == noted)
    } else if cfg!(windows) {
        started == 0 || since_1970(noted).is_none_or(|noted| noted.abs_diff(started) <= 1)
    } else {
        true
    }
}

/// Linux: when a process started, in clock ticks since the machine did. It is field 22 of its `stat`.
fn ticks(pid: u32) -> Option<u64> {
    let stat =
        std::fs::read_to_string(Path::new("/proc").join(pid.to_string()).join("stat")).ok()?;
    // The second field is a name in brackets, which can hold spaces and brackets itself
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name.split_whitespace().nth(19)?.parse().ok()
}

/// Windows: seconds since 1970, from 100 ns since 1601.
const fn since_1970(windows: u64) -> Option<u64> {
    (windows / 10_000_000).checked_sub(11_644_473_600)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test's own process, as Claude Code would write it down.
    fn myself() -> Program {
        let pid = std::process::id();
        let mut system = System::new().unwrap();
        let pids = [Pid::from_u32(pid)];
        system.refresh_processes(ProcessesToUpdate::Some(&pids), true);
        let started = system.process(pids[0]).unwrap().start_time();
        let process_start = if cfg!(windows) {
            Some((started + 11_644_473_600) * 10_000_000)
        } else {
            ticks(pid)
        };
        Program {
            process_start: process_start.map(|start| start.to_string()),
            ..Program::from_json(format!(r#"{{"pid":{pid},"sessionId":"made-up"}}"#).as_bytes())
                .unwrap()
        }
    }

    #[test]
    fn a_program_that_runs_is_found() {
        let me = myself();
        assert_eq!(
            running(std::slice::from_ref(&me)),
            Some(BTreeSet::from([me.pid]))
        );
        let without_start = Program {
            process_start: None,
            ..me
        };
        assert_eq!(running(&[without_start]).unwrap().len(), 1);
    }

    #[test]
    fn a_later_process_with_the_same_number_is_another_one() {
        let me = myself();
        let start: u64 = me.process_start.as_deref().unwrap().parse().unwrap();
        let another = Program {
            process_start: Some((start + 50_000_000).to_string()),
            ..me
        };
        if cfg!(any(windows, target_os = "linux")) {
            assert_eq!(running(&[another]), Some(BTreeSet::new()));
        }
    }

    #[test]
    fn a_program_that_ended_is_gone() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let program = Program {
            pid: child.id(),
            process_start: None,
            ..myself()
        };
        // On Linux it is a zombie now, since nobody waited for it
        std::thread::sleep(std::time::Duration::from_millis(500));
        let zombie = running(std::slice::from_ref(&program));
        child.wait().unwrap();
        if cfg!(target_os = "linux") {
            assert_eq!(zombie, Some(BTreeSet::new()));
        }
        assert_eq!(running(&[program]), Some(BTreeSet::new()));
    }

    #[test]
    fn a_time_of_windows_is_read_right() {
        // From a recording: the chat wrote its first status at 1798591061577 ms
        assert_eq!(since_1970(134_430_646_612_966_023), Some(1_798_591_061));
    }

    #[test]
    fn a_broken_file_is_no_program() {
        for text in ["", "{", "[]", "{}", r#"{"pid":7,"sessionId":""}"#] {
            assert_eq!(Program::from_json(text.as_bytes()), None);
        }
    }
}
