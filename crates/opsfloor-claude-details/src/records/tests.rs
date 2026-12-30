//! What the records say, change by change, with no waiting: each test says itself what the system would have noticed.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use notify::{NullWatcher, Watcher, WatcherKind};
use opsfloor_core::agent::Speed;
use opsfloor_recordings::{Change, Event, clean, load};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;

/// The one session of a recording.
const CHAT: &str = "00000000-0000-4000-8000-000000000001";

/// A made-up `~/.claude`, and what is known of it.
struct Desk {
    root: TempDir,
    alive: Arc<Mutex<BTreeSet<u32>>>,
    records: Records,
    /// What a floor would hold after all reports.
    floor: BTreeMap<AgentKey, Facts>,
}

impl Desk {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let alive = Arc::new(Mutex::new(BTreeSet::new()));
        let records = Self::records(root.path(), &alive);
        let mut desk = Self {
            root,
            alive,
            records,
            floor: BTreeMap::new(),
        };
        desk.look(Look::All);
        desk
    }

    fn records(root: &Path, alive: &Arc<Mutex<BTreeSet<u32>>>) -> Records {
        let alive = Arc::clone(alive);
        Records::new(
            root,
            // The folders of a recording do not exist, so their last name has to do
            Arc::new(|folder| {
                let folder = folder.to_string_lossy();
                folder.rsplit(['/', '\\']).next().map(str::to_owned)
            }),
            Arc::new(move |_programs| Some(alive.lock().unwrap().clone())),
            // A real one for each start would take what the system allows one user: 128 on many Linux machines
            Watches::by(Box::new(|| Ok(Box::new(NullWatcher)))),
        )
    }

    /// OpsFloor starts anew, with the same files.
    fn restart(&mut self) {
        self.records = Self::records(self.root.path(), &self.alive);
        self.look(Look::All);
    }

    fn look(&mut self, why: Look) -> Vec<Report> {
        let reports = self.records.look(why);
        for report in reports.clone() {
            match report {
                Report::Snapshot(all) => {
                    self.floor = all
                        .into_iter()
                        .map(|facts| (facts.key.clone(), facts))
                        .collect();
                }
                Report::Changed(facts) => {
                    self.floor.insert(facts.key.clone(), *facts);
                }
                Report::Gone(key) => {
                    self.floor.remove(&key).unwrap();
                }
                Report::Cards(_) | Report::Heartbeat => {}
            }
        }
        reports
    }

    /// The system noticed these files, by their names under the root.
    fn notice(&mut self, files: &[&str]) -> Vec<Report> {
        let paths: BTreeSet<PathBuf> = files
            .iter()
            .map(|file| self.root.path().join(file))
            .collect();
        let gone = paths
            .iter()
            .filter(|path| !path.exists())
            .cloned()
            .collect();
        self.look(Look::News(News {
            paths,
            gone,
            missed: false,
        }))
    }

    fn write(&mut self, file: &str, text: &str) -> Vec<Report> {
        let path = self.root.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self.notice(&[file])
    }

    fn append(&mut self, file: &str, line: &Value) -> Vec<Report> {
        let before = fs::read_to_string(self.root.path().join(file)).unwrap_or_default();
        self.write(file, &format!("{before}{line}\n"))
    }

    fn happen(&mut self, event: &Event) {
        event.apply(self.root.path()).unwrap();
        match &event.change {
            Change::Start { pid } => {
                self.alive
                    .lock()
                    .unwrap()
                    .insert(u32::try_from(*pid).unwrap());
            }
            Change::Exit { .. } => {
                self.alive.lock().unwrap().clear();
                self.look(Look::Tick);
            }
            Change::Write { file, .. }
            | Change::Append { file, .. }
            | Change::Remove { file }
            | Change::Unreadable { file } => {
                self.notice(&[file]);
            }
            Change::Step { .. } | Change::List { .. } => {}
        }
    }

    /// Every agent in one line each: who it is and under whom, its title, model, effort and commands.
    fn tree(&self) -> Vec<String> {
        self.floor
            .values()
            .map(|facts| {
                let short = |key: &AgentKey| {
                    let id = key.lab_id.replace(CHAT, "chat");
                    id.replace("a000000000000000", "")
                };
                let or = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".to_owned());
                let under = facts.parent.as_ref().map_or_else(String::new, |parent| {
                    if let AgentKind::Subagent { session } = &facts.kind {
                        assert_eq!(session.lab_id, facts.key.lab_id.split('/').next().unwrap());
                        assert_eq!(facts.state, Some(State::Working));
                    }
                    format!(" < {}", short(&parent.key))
                });
                format!(
                    "{}{under}: {}, {}, {}, {}, {}",
                    short(&facts.key),
                    or(&facts.title),
                    or(&facts.project),
                    or(&facts.model),
                    or(&facts.effort),
                    facts
                        .commands
                        .map_or_else(|| "-".to_owned(), |count| count.to_string()),
                )
            })
            .collect()
    }
}

/// The tree after each event that changed it.
fn trees(system: &str, name: &str) -> Vec<String> {
    let mut desk = Desk::new();
    let mut trees = Vec::new();
    for event in load(system, name).unwrap() {
        desk.happen(&event);
        trees.push(desk.tree().join(" | "));
    }
    trees.dedup();
    trees
}

/// What happens in a recording, on both systems the same.
fn assert_trees(name: &str, expected: &[&str]) {
    for system in ["linux", "windows"] {
        assert_eq!(trees(system, name), expected, "{system} {name}");
    }
}

#[test]
fn alone_changes_its_title_model_and_effort() {
    assert_trees(
        "alone",
        &[
            "",
            "chat: Title 1, alone, -, -, -",
            "chat: Title 1, alone, -, -, 0",
            // It waits for permission to run a command. Nobody can tell whether that runs yet
            "chat: Title 1, alone, claude-sonnet-5-6, low, -",
            "chat: Title 1, alone, claude-sonnet-5-6, low, 1",
            "chat: Title 1, alone, claude-sonnet-5-6, low, 0",
            "chat: Title 2, alone, claude-sonnet-5-6, low, 0",
            "chat: Title 3, alone, claude-sonnet-5-6, low, 0",
            "chat: Title 3, alone, claude-haiku-5-5, high, 0",
            "",
        ],
    );
}

#[test]
fn ended_runs_two_commands_one_after_the_other() {
    assert_trees(
        "ended",
        &[
            "",
            "chat: Title 1, ended, -, -, -",
            "chat: Title 1, ended, -, -, 0",
            "chat: Title 1, ended, claude-sonnet-5-6, low, 1",
            "chat: Title 1, ended, claude-sonnet-5-6, low, 0",
            "chat: Title 1, ended, claude-sonnet-5-6, low, 1",
            "chat: Title 1, ended, claude-sonnet-5-6, low, 0",
            "",
        ],
    );
}

#[test]
fn killed_takes_its_subagent_along() {
    let mut linux = trees("linux", "killed");
    let mut windows = trees("windows", "killed");
    // On Windows, the subagent thought first and called its command in a second line
    let thinks = "chat: Title 1, killed, claude-sonnet-5-6, low, 1 \
                  | chat/1 < chat: Title 2, killed, claude-haiku-5-5, medium, 0";
    assert_eq!(windows.remove(windows.len() - 3), thinks);
    assert_eq!(linux, windows);
    assert_eq!(linux.pop().unwrap(), "");
    assert_eq!(
        linux.pop().unwrap(),
        "chat: Title 1, killed, claude-sonnet-5-6, low, 1 \
         | chat/1 < chat: Title 2, killed, claude-haiku-5-5, medium, 1"
    );
}

#[test]
fn subagents_make_the_right_tree() {
    // Each step without the title of the agents, which the two systems number differently
    let shape = |system: &str| {
        let mut shapes: Vec<String> = trees(system, "subagents")
            .iter()
            .map(|tree| {
                let agents = tree.split(" | ").map(|agent| {
                    let (who, _) = agent.split_once(": ").unwrap_or_default();
                    who
                });
                agents.collect::<Vec<_>>().join(" | ")
            })
            .collect();
        shapes.dedup();
        shapes
    };
    for system in ["linux", "windows"] {
        assert_eq!(
            shape(system),
            [
                "",
                "chat",
                "chat | chat/1 < chat",
                "chat | chat/1 < chat | chat/2 < chat",
                // The third one was started by the second one, and its session is the same
                "chat | chat/1 < chat | chat/2 < chat | chat/3 < chat/2",
                "chat | chat/2 < chat | chat/3 < chat/2",
                "chat | chat/2 < chat",
                "chat",
                "",
            ],
            "{system}"
        );
        let trees = trees(system, "subagents");
        let fullest: Vec<&str> = trees
            .iter()
            .rfind(|tree| tree.matches(" | ").count() == 3)
            .unwrap()
            .split(" | ")
            .collect();
        let after = |agent: &str| agent.split_once(", ").unwrap().1.to_owned();
        assert_eq!(
            fullest.into_iter().map(after).collect::<Vec<_>>(),
            [
                // Its command in the background runs on while the session itself is done
                "subagents, claude-sonnet-5-6, low, 1",
                "subagents, claude-haiku-5-5, medium, 0",
                "subagents, claude-sonnet-5-6, low, 0",
                "subagents, claude-haiku-5-5, medium, 1",
            ],
            "{system}"
        );
        let [.., last_command, done, gone] = trees.as_slice() else {
            panic!("There are more steps than that");
        };
        assert!(last_command.ends_with(", low, 1"), "{system}");
        assert!(done.ends_with(", low, 0"), "{system}");
        assert_eq!(gone, "", "{system}");
    }
}

#[test]
fn each_recording_gives_the_same_tree_when_opsfloor_starts_in_the_middle() {
    for system in ["linux", "windows"] {
        for name in ["alone", "subagents", "ended", "killed"] {
            let mut desk = Desk::new();
            for (at, event) in load(system, name).unwrap().iter().enumerate() {
                desk.happen(event);
                let seen = desk.tree();
                desk.restart();
                assert_eq!(desk.tree(), seen, "{system} {name}, event {at}");
            }
        }
    }
}

// What the recordings do not have. The lines are as Claude Code 2.1.358 wrote them in throwaway chats on 2026-12-29, unless it
// says otherwise.

const HOME: &str = "projects/-work-lamp";

/// Text that stands wherever a chat can have some.
const SECRET: &str = "SECRET-TEXT";

/// A time after now, or before it.
fn moment(seconds: i64) -> Timestamp {
    Timestamp::from_second(Timestamp::now().as_second() + seconds).unwrap()
}

impl Desk {
    /// The program `pid` runs this session, and has since `started`.
    fn open(&mut self, pid: u32, session: &str, status: &str, started: Timestamp) -> Vec<Report> {
        self.alive.lock().unwrap().insert(pid);
        self.write(
            &format!("sessions/{pid}.json"),
            &json!({"pid": pid, "sessionId": session, "cwd": "/work/lamp", "name": "Lamp", "status": status,
                "startedAt": started.as_millisecond()})
            .to_string(),
        )
    }

    /// A session that has run for a minute, with an empty chat.
    fn with_session() -> Self {
        let mut desk = Self::new();
        desk.open(7, "chat", "busy", moment(-60));
        desk.say("chat", &json!({"type": "mode"}));
        desk
    }

    fn say(&mut self, file: &str, line: &Value) -> Vec<Report> {
        self.append(&format!("{HOME}/{file}.jsonl"), line)
    }

    fn note(&mut self, session: &str, id: &str, note: &Value) -> Vec<Report> {
        self.write(
            &format!("{HOME}/{session}/subagents/agent-{id}.meta.json"),
            &note.to_string(),
        )
    }

    fn commands(&self, id: &str) -> Option<u32> {
        let facts = self.floor.values().find(|facts| facts.key.lab_id == id);
        facts.and_then(|facts| facts.commands)
    }

    fn agents(&self) -> Vec<&str> {
        self.floor.keys().map(|key| key.lab_id.as_str()).collect()
    }

    /// The model calls a tool.
    fn call(&mut self, file: &str, message: &str, id: &str, name: &str, input: &Value) {
        self.say(
            file,
            &json!({"type": "assistant", "timestamp": moment(0), "effort": "high", "message": {
                "id": message, "model": "claude-opus-5-6",
                "content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}),
        );
    }

    fn result(&mut self, file: &str, id: &str, content: &str, more: &Value) {
        let mut line = json!({"type": "user", "timestamp": moment(0), "message": {
            "content": [{"type": "tool_result", "tool_use_id": id, "content": content, "is_error": false}]}});
        if !more.is_null() {
            line["toolUseResult"] = more.clone();
        }
        self.say(file, &line);
    }

    /// Claude Code notes in the session's file that a task is over.
    fn notify(&mut self, session: &str, task: &str, status: &str) {
        self.say(
            session,
            &json!({"type": "queue-operation", "operation": "enqueue", "timestamp": moment(0), "content": format!(
                "<task-notification>\n<task-id>{task}</task-id>\n{status}<summary>{SECRET} <status>x</status></summary>\n\
                 </task-notification>")}),
        );
    }
}

fn on_background() -> Value {
    json!({"command": SECRET, "run_in_background": true})
}

fn plain() -> Value {
    json!({"command": SECRET})
}

#[test]
fn a_subagent_names_its_own_session_also_when_another_one_started_it() {
    let mut desk = Desk::with_session();
    desk.open(8, "other", "busy", moment(-60));
    desk.say("other", &json!({"type": "mode"}));
    // The same IDs in two sessions of one project
    for session in ["chat", "other"] {
        desk.note(session, "a1", &json!({"description": session}));
        desk.note(
            session,
            "a2",
            &json!({"parentAgentId": "a1", "description": session}),
        );
    }
    assert_eq!(
        desk.agents(),
        [
            "chat", "chat/a1", "chat/a2", "other", "other/a1", "other/a2"
        ]
    );
    for facts in desk.floor.values() {
        let Some(session) = facts.kind.session() else {
            continue;
        };
        assert_eq!(facts.title.as_ref(), Some(&session.lab_id));
        let parent = match facts.key.lab_id.split_once('/').unwrap() {
            (_, "a1") => session.clone(),
            _ => opsfloor_claude::subagent(&session.lab_id, "a1"),
        };
        assert_eq!(facts.parent.as_ref().unwrap().key, parent);
    }
    // The parent can end first
    desk.note("chat", "a1", &json!({"finished": true}));
    assert_eq!(
        desk.agents(),
        ["chat", "chat/a2", "other", "other/a1", "other/a2"]
    );
}

#[test]
fn a_subagent_of_a_killed_session_does_not_come_back_with_it() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({"description": "Old"}));
    assert_eq!(desk.agents(), ["chat", "chat/a1"]);

    desk.alive.lock().unwrap().clear();
    assert_eq!(
        desk.look(Look::Tick),
        [
            Report::Gone(opsfloor_claude::subagent("chat", "a1")),
            Report::Gone(opsfloor_claude::session("chat")),
        ]
    );
    // Neither when OpsFloor starts anew, nor when the session comes back in another program
    desk.restart();
    assert!(desk.agents().is_empty());
    desk.open(9, "chat", "idle", moment(5));
    assert_eq!(desk.agents(), ["chat"]);
    desk.restart();
    assert_eq!(desk.agents(), ["chat"]);
}

#[test]
fn a_subagent_is_never_reported_when_its_program_is_gone() {
    let mut desk = Desk::with_session();
    // Killed, and nobody has noticed yet
    desk.alive.lock().unwrap().clear();
    let reports = desk.note("chat", "a1", &json!({"description": "Late"}));
    assert_eq!(reports, [Report::Gone(opsfloor_claude::session("chat"))]);
}

#[test]
fn a_session_opened_again_in_the_same_program_leaves_its_old_subagents_behind() {
    // Claude Code notes such an end when a killed session comes back. Seen with `--resume`, where the program is a new one
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({"description": "Old"}));
    let end = json!({"type": "queue-operation", "operation": "enqueue", "timestamp": moment(5),
        "content": "<task-notification>\n<task-id>a1</task-id>\n<status>stopped</status>\n</task-notification>"});
    desk.say("chat", &end);
    assert_eq!(desk.agents(), ["chat"]);
}

#[test]
fn a_subagent_that_somebody_stopped_leaves_and_can_go_on() {
    for text in [
        "[Request interrupted by user]",
        "[Request interrupted by user for tool use]",
    ] {
        let mut desk = Desk::with_session();
        desk.note("chat", "a1", &json!({"description": "Reader"}));
        let line = |content: Value| json!({"type": "user", "timestamp": moment(0), "message": {"content": content}});
        let file = "chat/subagents/agent-a1";
        desk.say(file, &line(json!(SECRET)));
        assert_eq!(desk.agents(), ["chat", "chat/a1"]);
        // Its note never says `finished`
        desk.say(file, &line(json!([{"type": "text", "text": text}])));
        assert_eq!(desk.agents(), ["chat"]);
        desk.restart();
        assert_eq!(desk.agents(), ["chat"]);
        // Another agent can write to it, and then it works again
        desk.say(file, &line(json!(SECRET)));
        assert_eq!(desk.agents(), ["chat", "chat/a1"]);
    }
}

#[test]
fn a_subagent_that_finished_can_go_on() {
    let mut desk = Desk::with_session();
    for (finished, agents) in [(false, 2), (true, 1), (false, 2), (true, 1)] {
        let note = if finished {
            json!({"finished": true})
        } else {
            json!({})
        };
        desk.note("chat", "a1", &note);
        assert_eq!(desk.agents().len(), agents);
    }
}

#[test]
fn a_subagent_says_at_once_what_its_note_knows() {
    let mut desk = Desk::with_session();
    desk.note(
        "chat",
        "a1",
        &json!({"description": "Reader", "model": "claude-opus-5-6", "modelNotNamed": true, "effort": "high",
            "worktreePath": "/work/lamp/.claude/worktrees/reader"}),
    );
    assert_eq!(
        desk.tree()[1],
        "chat/a1 < chat: Reader, reader, claude-opus-5-6, high, -"
    );
    // Its answers know better
    desk.say(
        "chat/subagents/agent-a1",
        &json!({"type": "assistant", "cwd": "/work/other", "message": {"model": "claude-haiku-5-5", "content": []}}),
    );
    assert_eq!(
        desk.tree()[1],
        "chat/a1 < chat: Reader, other, claude-haiku-5-5, -, 0"
    );
}

#[test]
fn an_answer_that_claude_code_wrote_itself_changes_no_model() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Read", &json!({}));
    let before = desk.tree();
    assert_eq!(before, ["chat: Lamp, lamp, claude-opus-5-6, high, 0"]);
    desk.say(
        "chat",
        &json!({"type": "assistant", "message": {"model": "<synthetic>", "content": []}}),
    );
    assert_eq!(desk.tree(), before);
}

#[test]
fn a_command_in_the_background_counts_until_it_ends() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Bash", &on_background());
    desk.result("chat", "t1", SECRET, &json!({"backgroundTaskId": "b1"}));
    // One that takes too long goes to the background by itself
    desk.call("chat", "m2", "t2", "Bash", &plain());
    desk.result("chat", "t2", SECRET, &json!({"backgroundTaskId": "b2"}));
    assert_eq!(desk.commands("chat"), Some(2));
    // It runs on when the session has finished its turn
    desk.open(7, "chat", "idle", moment(-60));
    assert_eq!(desk.commands("chat"), Some(2));
    // Without a status, it says something else than an end
    desk.notify("chat", "b1", "");
    assert_eq!(desk.commands("chat"), Some(2));
    desk.notify("chat", "b1", "<status>completed</status>\n");
    assert_eq!(desk.commands("chat"), Some(1));
    // No notification comes for one that the model stops
    desk.call("chat", "m3", "t3", "TaskStop", &json!({"task_id": "b2"}));
    desk.result("chat", "t3", SECRET, &Value::Null);
    assert_eq!(desk.commands("chat"), Some(0));
}

#[test]
fn the_end_of_a_subagents_command_stands_in_the_sessions_file() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({}));
    let file = "chat/subagents/agent-a1";
    // A subagent's file has no `toolUseResult`, so only the sentence tells the number
    desk.call(file, "m1", "t1", "Bash", &on_background());
    desk.result(
        file,
        "t1",
        "Command running in background with ID: b1. Output is being written to: x",
        &Value::Null,
    );
    desk.call(file, "m2", "t2", "Bash", &plain());
    desk.result(
        file,
        "t2",
        "Command did not complete within its 2s timeout and was moved to the background (ID: b2). Output",
        &Value::Null,
    );
    // An ordinary result
    desk.call(file, "m3", "t3", "Bash", &plain());
    desk.result(file, "t3", "Command not found, ID: 7", &Value::Null);
    assert_eq!(desk.commands("chat/a1"), Some(2));
    assert_eq!(desk.commands("chat"), Some(0));
    desk.notify("chat", "b1", "<status>completed</status>\n");
    assert_eq!(desk.commands("chat/a1"), Some(1));
    desk.notify("chat", "b2", "<status>failed</status>\n");
    assert_eq!(desk.commands("chat/a1"), Some(0));
}

#[test]
fn a_count_that_is_not_sure_is_empty() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Bash", &plain());
    assert_eq!(desk.commands("chat"), Some(1));
    // The second one of the same message may wait for the first one
    desk.call("chat", "m1", "t2", "Bash", &plain());
    assert_eq!(desk.commands("chat"), None);
    desk.say("chat", &json!({"type": "call-started", "toolUseId": "t2"}));
    assert_eq!(desk.commands("chat"), Some(2));
    desk.result("chat", "t1", SECRET, &Value::Null);
    assert_eq!(desk.commands("chat"), Some(1));
    // The next answer shows that all calls before it are over
    desk.call("chat", "m2", "t3", "Read", &json!({}));
    assert_eq!(desk.commands("chat"), Some(0));

    // The line that a call runs can come before the call itself
    desk.open(7, "chat", "waiting", moment(-60));
    desk.call("chat", "m3", "t4", "Bash", &plain());
    assert_eq!(desk.commands("chat"), None);
    desk.say("chat", &json!({"type": "call-started", "toolUseId": "t5"}));
    desk.call("chat", "m4", "t5", "Bash", &plain());
    assert_eq!(desk.commands("chat"), Some(1));
}

#[test]
fn a_command_of_an_earlier_program_does_not_count() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Bash", &on_background());
    desk.result("chat", "t1", SECRET, &json!({"backgroundTaskId": "b1"}));
    assert_eq!(desk.commands("chat"), Some(1));
    desk.alive.lock().unwrap().clear();
    desk.open(9, "chat", "idle", moment(5));
    assert_eq!(desk.commands("chat"), Some(0));
}

#[test]
fn a_half_written_line_waits_for_its_end() {
    let mut desk = Desk::with_session();
    let file = format!("{HOME}/chat.jsonl");
    let line = json!({"type": "assistant", "timestamp": moment(0), "effort": "low", "message": {
        "id": "m1", "model": "claude-haiku-5-5", "content": []}})
    .to_string();
    let before = fs::read_to_string(desk.root.path().join(&file)).unwrap();
    let old = desk.tree();
    for end in (0..=line.len()).step_by(20) {
        desk.write(&file, &format!("{before}{}", line.get(..end).unwrap()));
        assert_eq!(desk.tree(), old);
    }
    desk.write(&file, &format!("{before}{line}\n"));
    assert_eq!(desk.tree(), ["chat: Lamp, lamp, claude-haiku-5-5, low, 0"]);
}

#[test]
fn a_line_that_cannot_be_read_leaves_only_the_count_empty() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Read", &json!({}));
    let file = format!("{HOME}/chat.jsonl");
    let before = fs::read_to_string(desk.root.path().join(&file)).unwrap();
    desk.write(&file, &format!("{before}{{\"type\": broken\n"));
    assert_eq!(desk.tree(), ["chat: Lamp, lamp, claude-opus-5-6, high, -"]);
    // A file that is written anew is read anew
    desk.write(&file, &before);
    assert_eq!(desk.tree(), ["chat: Lamp, lamp, claude-opus-5-6, high, 0"]);
}

#[test]
fn a_small_file_that_is_half_written_is_read_again() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({"description": "Reader"}));
    let before = desk.tree();
    for file in [
        "sessions/7.json".to_owned(),
        format!("{HOME}/chat/subagents/agent-a1.meta.json"),
    ] {
        let whole = fs::read_to_string(desk.root.path().join(&file)).unwrap();
        for broken in ["", "{"] {
            assert_eq!(desk.write(&file, broken), []);
            assert!(desk.records.has_unread());
        }
        // The system need not notice it again
        fs::write(desk.root.path().join(&file), whole).unwrap();
        desk.look(Look::Again);
        assert!(!desk.records.has_unread());
        assert_eq!(desk.tree(), before);
    }
}

#[test]
fn a_chat_that_goes_to_another_folder_keeps_its_agents() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Read", &json!({}));
    desk.note("chat", "a1", &json!({"description": "Reader"}));
    let before = desk.agents().join(" ");
    let moved = "projects/-work-lamp--claude-worktrees-wick";
    let root = desk.root.path().to_owned();
    fs::create_dir_all(root.join(moved)).unwrap();
    for name in ["chat.jsonl", "chat"] {
        fs::rename(root.join(HOME).join(name), root.join(moved).join(name)).unwrap();
    }
    desk.notice(&[&format!("{HOME}/chat.jsonl"), &format!("{HOME}/chat")]);
    assert_eq!(desk.agents().join(" "), before);
    // What is new there is seen
    desk.write(
        &format!("{moved}/chat/subagents/agent-a1.meta.json"),
        r#"{"finished": true}"#,
    );
    assert_eq!(desk.tree(), ["chat: Lamp, lamp, claude-opus-5-6, high, 0"]);
}

#[test]
fn another_session_in_the_same_program_takes_the_place_of_the_first() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({}));
    desk.open(7, "next", "idle", moment(-60));
    assert_eq!(desk.agents(), ["next"]);
}

#[test]
fn a_killed_session_that_comes_into_a_running_program_leaves_its_old_subagents_behind() {
    let started = moment(-60);
    let mut desk = Desk::new();
    desk.open(7, "chat", "idle", started);
    // Another program had this one, and was killed after ours had started
    desk.say("killed", &json!({"type": "mode"}));
    desk.note("killed", "a1", &json!({"description": "Old"}));
    let note = desk
        .root
        .path()
        .join(HOME)
        .join("killed/subagents/agent-a1.meta.json");
    let file = fs::File::options().write(true).open(note).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(30))
        .unwrap();
    // `/resume` leaves `startedAt` as it is
    desk.open(7, "killed", "idle", started);
    assert_eq!(desk.agents(), ["killed"]);
    // It stays so with the next status, and new ones are shown
    desk.open(7, "killed", "busy", started);
    desk.note("killed", "a2", &json!({"description": "New"}));
    assert_eq!(desk.agents(), ["killed", "killed/a2"]);
}

#[test]
fn a_subagent_that_runs_on_after_clear_goes_to_the_new_session() {
    let started = moment(-60);
    let mut desk = Desk::new();
    desk.open(7, "chat", "busy", started);
    desk.say("chat", &json!({"type": "mode"}));
    desk.note("chat", "a1", &json!({"description": "Reader"}));
    // Its note is written to the new session's folder at the same moment as the new status
    desk.say("next", &json!({"type": "mode"}));
    desk.note("next", "a1", &json!({"description": "Reader"}));
    desk.open(7, "next", "idle", started);
    assert_eq!(desk.agents(), ["next", "next/a1"]);
}

#[test]
fn chats_that_do_not_run_are_neither_read_nor_watched() {
    let mut desk = Desk::with_session();
    for home in [HOME, "projects/-work-other"] {
        let old = json!({"type": "assistant", "message": {"model": "old"}});
        desk.append(&format!("{home}/old.jsonl"), &old);
        desk.write(
            &format!("{home}/old/subagents/agent-a9.meta.json"),
            &json!({}).to_string(),
        );
    }
    desk.look(Look::All);
    assert_eq!(desk.agents(), ["chat"]);
    assert_eq!(desk.records.chats.keys().collect::<Vec<_>>(), ["chat"]);
    if !cfg!(windows) {
        let watched: Vec<PathBuf> = desk.records.folders().into_keys().collect();
        assert_eq!(
            watched,
            [HOME, "sessions"].map(|folder| desk.root.path().join(folder))
        );
    }
}

#[test]
fn old_subagents_are_not_read() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({"finished": true}));
    desk.say(
        "chat/subagents/agent-a1",
        &json!({"type": "user", "cwd": "/work"}),
    );
    desk.look(Look::All);
    let subagent = &desk.records.chats["chat"].subagents["a1"];
    assert_eq!(subagent.file.said, crate::lines::Said::default());
}

#[test]
fn a_lost_event_makes_everything_new() {
    let mut desk = Desk::with_session();
    let note = desk.root.path().join(HOME).join("chat/subagents");
    fs::create_dir_all(&note).unwrap();
    fs::write(note.join("agent-a1.meta.json"), "{}").unwrap();
    let missed = News {
        missed: true,
        ..News::default()
    };
    let reports = desk.look(Look::News(missed));
    assert!(matches!(reports.as_slice(), [Report::Snapshot(all)] if all.len() == 2));
}

#[test]
fn a_session_states_only_what_is_for_this_source_to_say() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Read", &json!({}));
    let facts = desk.floor.values().next().unwrap();
    assert_eq!(
        *facts,
        Facts {
            project: Some("lamp".to_owned()),
            title: Some("Lamp".to_owned()),
            model: Some("claude-opus-5-6".to_owned()),
            effort: Some("high".to_owned()),
            commands: Some(0),
            ..Facts::new(opsfloor_claude::session("chat"), AgentKind::Session)
        }
    );
}

#[test]
fn no_text_of_a_chat_gets_out() {
    let mut desk = Desk::with_session();
    desk.note(
        "chat",
        "a1",
        &json!({"prompt": SECRET, "agentType": SECRET}),
    );
    let mut said = Vec::new();
    for file in ["chat", "chat/subagents/agent-a1"] {
        desk.call(file, "m1", "t1", "Bash", &on_background());
        desk.result(file, "t1", SECRET, &json!({"stdout": SECRET}));
        for line in [
            json!({"type": "user", "timestamp": moment(0), "message": {"content": SECRET}, "gitBranch": SECRET}),
            json!({"type": "assistant", "timestamp": moment(0), "message": {"id": "m2", "model": "claude-opus-5-6",
                "content": [{"type": "text", "text": SECRET}, {"type": "thinking", "thinking": SECRET}]}}),
            json!({"type": "queue-operation", "operation": "enqueue", "content": SECRET}),
            json!({"type": "last-prompt", "lastPrompt": SECRET}),
            json!({"type": SECRET}),
        ] {
            said.push(format!("{:?}", desk.say(file, &line)));
        }
    }
    desk.notify("chat", "b1", "<status>completed</status>\n");
    said.push(format!("{:?}", desk.look(Look::All)));
    // What is kept, too, so that no later change can let it out by accident
    said.push(format!("{:?}", desk.records.chats));
    let said = said.concat();
    assert!(said.contains("claude-opus-5-6"));
    assert!(!said.contains(SECRET));
}

#[test]
fn a_folder_is_named_as_claude_code_does() {
    for (folder, name) in [
        ("/work/alone", "-work-alone"),
        (r"C:\work\alone", "C--work-alone"),
        ("/work/.claude/a_b", "-work--claude-a-b"),
    ] {
        assert_eq!(folder_name(Path::new(folder)), name);
    }
}

#[test]
fn a_command_in_the_background_runs_on_after_clear() {
    let started = moment(-60);
    let mut desk = Desk::new();
    desk.open(7, "chat", "busy", started);
    for (call, task) in [("t1", "b1"), ("t2", "b2")] {
        desk.call("chat", call, call, "Bash", &on_background());
        desk.result("chat", call, SECRET, &json!({"backgroundTaskId": task}));
    }
    desk.notify("chat", "b2", "<status>completed</status>\n");
    assert_eq!(desk.commands("chat"), Some(1));
    for session in ["next", "third"] {
        desk.open(7, session, "idle", started);
        desk.say(session, &json!({"type": "mode"}));
        assert_eq!(desk.commands(session), Some(1), "{session}");
    }
    // Its end is told where the program is now
    desk.notify("third", "b1", "<status>completed</status>\n");
    assert_eq!(desk.commands("third"), Some(0));
}

/// A system that allows this many folders to be watched. The tests change it while it is in use.
struct Limited(Arc<AtomicUsize>);

impl Watcher for Limited {
    fn new<F>(_: F, _: notify::Config) -> notify::Result<Self>
    where
        F: notify::EventHandler,
    {
        Err(notify::Error::generic("Made by hand only"))
    }

    fn watch(&mut self, _: &Path, _: RecursiveMode) -> notify::Result<()> {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(1)
            })
            .map_err(|_none| notify::Error::new(notify::ErrorKind::MaxFilesWatch))?;
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) -> notify::Result<()> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn kind() -> WatcherKind {
        WatcherKind::NullWatcher
    }
}

#[test]
fn a_folder_that_the_system_does_not_watch_silences_everything_until_it_does() {
    let mut desk = Desk::with_session();
    let left = Arc::new(AtomicUsize::new(0));
    let limit = Arc::clone(&left);
    desk.records.watches = Watches::by(Box::new(move || Ok(Box::new(Limited(Arc::clone(&limit))))));
    assert_eq!(desk.look(Look::All), []);
    assert!(desk.records.is_blind());
    // What it finds by chance is not said either
    assert_eq!(desk.note("chat", "a1", &json!({})), []);
    left.store(100, Ordering::Relaxed);
    let reports = desk.look(Look::All);
    assert!(matches!(reports.as_slice(), [Report::Snapshot(all)] if all.len() == 2));
    assert!(!desk.records.is_blind());
}

#[test]
fn it_lets_go_of_old_folders_before_it_takes_new_ones() {
    let root = tempfile::tempdir().unwrap();
    let left = Arc::new(AtomicUsize::new(1));
    let limit = Arc::clone(&left);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let mut watches = Watches::by(Box::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Limited(Arc::clone(&limit))))
    }));
    // The last one that the system allows is enough for one folder after the other, and for one watcher
    for name in ["one", "two", "three"] {
        let folder = root.path().join(name);
        fs::create_dir_all(&folder).unwrap();
        let wanted = BTreeMap::from([(folder.clone(), RecursiveMode::NonRecursive)]);
        assert_eq!(watches.set(&wanted), BTreeSet::from([folder]));
        assert!(!watches.is_blind());
    }
    assert_eq!(asked.load(Ordering::Relaxed), 1);
}

/// What a stand-in was asked to watch and to let go, in this order.
type Asked = Arc<Mutex<Vec<(bool, PathBuf)>>>;

struct Noting(Asked);

impl Watcher for Noting {
    fn new<F>(_: F, _: notify::Config) -> notify::Result<Self>
    where
        F: notify::EventHandler,
    {
        Err(notify::Error::generic("Made by hand only"))
    }

    fn watch(&mut self, folder: &Path, _: RecursiveMode) -> notify::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((true, folder.to_owned()));
        Ok(())
    }

    fn unwatch(&mut self, folder: &Path) -> notify::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((false, folder.to_owned()));
        Ok(())
    }

    fn kind() -> WatcherKind {
        WatcherKind::NullWatcher
    }
}

impl Desk {
    /// From now on, what is asked of the system is noted.
    fn note_watches(&mut self) -> Asked {
        let asked = Asked::default();
        let notes = Arc::clone(&asked);
        self.records.watches =
            Watches::by(Box::new(move || Ok(Box::new(Noting(Arc::clone(&notes))))));
        self.look(Look::Tick);
        asked
    }
}

#[test]
fn after_lost_events_every_folder_is_watched_anew() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({}));
    let asked = desk.note_watches();
    let all: Vec<PathBuf> = desk.records.folders().into_keys().collect();
    asked.lock().unwrap().clear();
    let missed = News {
        missed: true,
        ..News::default()
    };
    desk.look(Look::News(missed));
    // Any of the watches may have died with the lost events
    let let_go = all.iter().map(|folder| (false, folder.clone()));
    let taken = all.iter().map(|folder| (true, folder.clone()));
    assert_eq!(
        *asked.lock().unwrap(),
        let_go.chain(taken).collect::<Vec<_>>()
    );
}

#[test]
fn a_folder_that_is_gone_takes_the_watches_below_it_along() {
    let root = tempfile::tempdir().unwrap();
    let below = root.path().join("chat/subagents");
    let beside = root.path().join("chat-2");
    fs::create_dir_all(&below).unwrap();
    fs::create_dir_all(&beside).unwrap();
    let asked = Asked::default();
    let notes = Arc::clone(&asked);
    let mut watches = Watches::by(Box::new(move || Ok(Box::new(Noting(Arc::clone(&notes))))));
    let wanted = BTreeMap::from(
        [&below, &beside].map(|folder| (folder.clone(), RecursiveMode::NonRecursive)),
    );
    watches.set(&wanted);
    watches.forget(&root.path().join("chat"));
    assert_eq!(watches.set(&wanted), BTreeSet::from([below]));
}

#[test]
fn a_command_in_the_background_is_not_lost_with_the_events() {
    let started = moment(-60);
    let mut desk = Desk::new();
    desk.open(7, "chat", "busy", started);
    desk.say("chat", &json!({"type": "mode"}));
    // Nobody hears of all this: the command, and then `/clear`
    let lines = [
        json!({"type": "assistant", "timestamp": moment(0), "message": {"id": "m1", "model": "claude-opus-5-6", "content": [
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": on_background()}]}}),
        json!({"type": "user", "timestamp": moment(0), "toolUseResult": {"backgroundTaskId": "b1"}, "message": {
            "content": [{"type": "tool_result", "tool_use_id": "t1", "content": SECRET}]}}),
    ];
    let home = desk.root.path().join(HOME);
    fs::write(
        home.join("chat.jsonl"),
        lines.map(|line| format!("{line}\n")).concat(),
    )
    .unwrap();
    fs::write(home.join("next.jsonl"), "{}\n").unwrap();
    let status = json!({"pid": 7, "sessionId": "next", "status": "idle", "startedAt": started.as_millisecond()});
    fs::write(desk.root.path().join("sessions/7.json"), status.to_string()).unwrap();
    desk.look(Look::News(News {
        missed: true,
        ..News::default()
    }));
    assert_eq!(desk.agents(), ["next"]);
    assert_eq!(desk.commands("next"), Some(1));
}

#[test]
fn a_session_in_two_programs_is_there_until_both_are_gone() {
    // The files are read in the order of their names, and the older program can be either
    for (older, newer) in [(7, 8), (8, 7)] {
        let mut desk = Desk::new();
        desk.open(older, "chat", "busy", moment(-60));
        desk.say("chat", &json!({"type": "mode"}));
        desk.note("chat", "a1", &json!({}));
        desk.call("chat", "m1", "t1", "Bash", &plain());
        // The newer one is idle, and has another title
        desk.alive.lock().unwrap().insert(newer);
        desk.write(
            &format!("sessions/{newer}.json"),
            &json!({"pid": newer, "sessionId": "chat", "cwd": "/work/buoy", "name": "Buoy", "status": "idle",
                "startedAt": moment(5).as_millisecond()})
            .to_string(),
        );
        // It gives the title and the folder. What the older one runs still counts
        assert_eq!(desk.tree()[0], "chat: Buoy, buoy, claude-opus-5-6, high, 1");
        assert_eq!(desk.agents(), ["chat", "chat/a1"]);
        desk.alive.lock().unwrap().remove(&older);
        desk.look(Look::Tick);
        // The subagent was the older one's, and so was the command
        assert_eq!(desk.tree(), ["chat: Buoy, buoy, claude-opus-5-6, high, 0"]);
        desk.alive.lock().unwrap().clear();
        desk.look(Look::Tick);
        assert!(desk.agents().is_empty());
    }
}

#[test]
fn a_chat_is_found_in_its_new_folder_by_its_status_alone() {
    let mut desk = Desk::with_session();
    desk.call("chat", "m1", "t1", "Read", &json!({}));
    let moved = "projects/-work-lamp-wick";
    let root = desk.root.path().to_owned();
    fs::create_dir_all(root.join(moved).join("chat/subagents")).unwrap();
    fs::rename(
        root.join(HOME).join("chat.jsonl"),
        root.join(moved).join("chat.jsonl"),
    )
    .unwrap();
    fs::write(
        root.join(moved).join("chat/subagents/agent-a1.meta.json"),
        "{}",
    )
    .unwrap();
    let status = json!({"pid": 7, "sessionId": "chat", "cwd": "/work/lamp/wick", "name": "Lamp", "status": "busy",
        "startedAt": moment(-60).as_millisecond()});
    desk.write("sessions/7.json", &status.to_string());
    assert_eq!(desk.agents(), ["chat", "chat/a1"]);
    assert_eq!(
        desk.records.chats["chat"].home.as_ref(),
        Some(&root.join(moved))
    );
    if !cfg!(windows) {
        assert!(desk.records.folders().contains_key(&root.join(moved)));
    }
}

#[test]
fn what_was_written_just_before_clear_belongs_to_the_new_session() {
    for (milliseconds, agents) in [
        (600, ["next", "next/a1"].as_slice()),
        (3000, ["next"].as_slice()),
    ] {
        let started = moment(-60);
        let mut desk = Desk::new();
        desk.open(7, "chat", "busy", started);
        desk.say("next", &json!({"type": "mode"}));
        desk.note("next", "a1", &json!({}));
        let note = format!("{HOME}/next/subagents/agent-a1.meta.json");
        let note = desk.root.path().join(note);
        let file = fs::File::options().write(true).open(note).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_millis(milliseconds))
            .unwrap();
        desk.open(7, "next", "idle", started);
        assert_eq!(desk.agents(), agents);
    }
}

#[test]
fn a_subagent_that_runs_on_after_clear_keeps_its_commands() {
    let started = moment(-60);
    let mut desk = Desk::new();
    desk.open(7, "chat", "busy", started);
    desk.say("next", &json!({"type": "mode"}));
    desk.note("next", "a1", &json!({}));
    // Called 30 seconds before `/clear`
    desk.say(
        "next/subagents/agent-a1",
        &json!({"type": "assistant", "timestamp": moment(-30), "message": {"id": "m1", "model": "claude-haiku-5-5",
            "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": plain()}]}}),
    );
    desk.open(7, "next", "idle", started);
    assert_eq!(desk.commands("next/a1"), Some(1));
}

#[test]
fn a_project_is_looked_up_again_from_time_to_time() {
    let mut desk = Desk::with_session();
    let name = Arc::new(Mutex::new("before"));
    let now = Arc::clone(&name);
    desk.records.project_of = Arc::new(move |_folder| Some((*now.lock().unwrap()).to_owned()));
    desk.look(Look::Tick);
    assert_eq!(desk.tree(), ["chat: Lamp, before, -, -, 0"]);
    // Somebody makes a repository of the folder, and nothing tells us
    *name.lock().unwrap() = "after";
    desk.look(Look::Tick);
    assert_eq!(desk.tree(), ["chat: Lamp, after, -, -, 0"]);
}

#[test]
fn a_note_that_did_not_change_is_not_read_again() {
    let mut desk = Desk::with_session();
    desk.note("chat", "a1", &json!({"description": "One"}));
    let folder = format!("{HOME}/chat/subagents");
    let path = desk.root.path().join(&folder).join("agent-a1.meta.json");
    let when = fs::metadata(&path).unwrap().modified().unwrap();
    // As long as before, and with the same time. Nothing real does that, so it shows whether the file is read
    fs::write(&path, json!({"description": "Two"}).to_string()).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(when).unwrap();
    assert_eq!(desk.notice(&[&folder]), []);
    file.set_modified(when + Duration::from_secs(1)).unwrap();
    desk.notice(&[&folder]);
    assert!(desk.tree()[1].contains("Two"));
}

#[test]
fn an_empty_model_is_no_model() {
    let mut desk = Desk::with_session();
    desk.say(
        "chat",
        &json!({"type": "assistant", "message": {"model": "", "content": []}}),
    );
    assert_eq!(desk.tree(), ["chat: Lamp, lamp, -, -, 0"]);
}

// The speed. Fast mode was never tried: it costs usage credits. That it writes `fast` is read in the documentation of the API on
// 2026-12-30. The lines have the form of real ones with `standard`, of Claude Code 2.1.358.

/// The speed of each agent, by its lab's ID.
fn speeds(desk: &Desk) -> Vec<(&str, Option<Speed>)> {
    desk.floor
        .values()
        .map(|facts| (facts.key.lab_id.as_str(), facts.speed))
        .collect()
}

/// One line of an answer, with all that Claude Code writes about its use.
fn answer(id: &str, model: &str, block: &Value, speed: &Value) -> Value {
    json!({"type": "assistant", "timestamp": "2026-12-30T12:00:00.000Z", "effort": "low", "message": {
        "id": id, "model": model, "role": "assistant", "content": [block], "usage": {
            "input_tokens": 3, "output_tokens": 12_025_550_143_u64, "cache_read_input_tokens": 0,
            "cache_creation_input_tokens": 9, "cache_creation": {"ephemeral_5m_input_tokens": 9, "ephemeral_1h_input_tokens": 0},
            "iterations": [{"type": "message", "input_tokens": 3, "output_tokens": 7}], "service_tier": "standard",
            "server_tool_use": {"web_search_requests": 0, "web_fetch_requests": 0}, "inference_geo": SECRET,
            "speed": speed}}})
}

/// A made-up recording, as the cleaner gives it: a session in fast mode with a subagent that has none, which then goes on without.
fn cleaned_speeds() -> Vec<Event> {
    let chat = "3f2b8c1e-5a4d-4e6f-9b7a-1c2d3e4f5a6b";
    let home = format!("projects/-home-mquill-lamp/{chat}");
    let file = format!("{home}.jsonl");
    let agent = format!("{home}/subagents/agent-a1c2e3f4b5d6a7980");
    let (first, second, third) = ("msg_01", "msg_02", "msg_03");
    let (opus, haiku) = ("claude-opus-5-5", "claude-haiku-5-5");
    let (fast, standard) = (json!("fast"), json!("standard"));
    let said = json!({"type": "text", "text": SECRET});
    let thought = json!({"type": "thinking", "thinking": SECRET});
    let call =
        json!({"type": "tool_use", "id": "toolu_01", "name": "Agent", "input": {"prompt": SECRET}});
    let line = |line: Value| json!({"event": "append", "file": file, "line": line});
    let events = [
        json!({"event": "start", "pid": 12}),
        json!({"event": "write", "file": "sessions/12.json", "json": {"pid": 12, "sessionId": chat, "cwd": "/home/mquill/lamp",
            "name": SECRET, "status": "busy", "startedAt": 1_798_632_000_000_u64}}),
        line(json!({"type": "user", "message": {"role": "user", "content": SECRET}})),
        // One answer in two lines
        line(answer(first, opus, &thought, &fast)),
        line(answer(first, opus, &call, &fast)),
        json!({"event": "write", "file": format!("{agent}.meta.json"), "json": {"description": SECRET, "model": "haiku"}}),
        json!({"event": "append", "file": format!("{agent}.jsonl"), "line": answer(second, haiku, &said, &standard)}),
        json!({"event": "write", "file": format!("{agent}.meta.json"), "json": {"description": SECRET, "finished": true}}),
        // Here the speed is the subagent's, and it is no answer of the session
        line(
            json!({"type": "user", "toolUseResult": {"usage": {"speed": "standard"}}, "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "toolu_01", "content": SECRET}]}}),
        ),
        line(answer(third, opus, &said, &standard)),
        line(answer("msg_04", opus, &said, &fast)),
    ];
    let mut raw = json!({"folder": "/home/mquill/lamp"}).to_string();
    for (at, mut event) in events.into_iter().enumerate() {
        event["ms"] = json!(at);
        raw.push('\n');
        raw.push_str(&event.to_string());
    }
    let cleaned = clean::recording(false, "alone", &raw).unwrap();
    for private in [SECRET, "mquill", "12025550143"] {
        assert!(!cleaned.contains(private), "Still there: {private}");
    }
    cleaned
        .lines()
        .map(|line| Event::from_json(&serde_json::from_str(line).unwrap()).unwrap())
        .collect()
}

#[test]
fn each_agent_has_the_speed_of_its_own_last_answer() {
    let (fast, standard) = (Some(Speed::Fast), Some(Speed::Standard));
    let mut desk = Desk::new();
    let mut steps = Vec::new();
    for event in cleaned_speeds() {
        desk.happen(&event);
        let now: Vec<Option<Speed>> = speeds(&desk).into_iter().map(|(_, speed)| speed).collect();
        desk.restart();
        let anew: Vec<Option<Speed>> = speeds(&desk).into_iter().map(|(_, speed)| speed).collect();
        assert_eq!(now, anew, "When OpsFloor starts in the middle");
        steps.push(now);
    }
    steps.dedup();
    assert_eq!(
        steps,
        [
            vec![],
            vec![None],
            vec![fast],
            // The subagent has none until it answers itself
            vec![fast, None],
            vec![fast, standard],
            vec![fast],
            vec![standard],
            vec![fast],
        ]
    );
}

#[test]
fn a_speed_that_nobody_knows_is_none_and_never_standard() {
    let said = json!({"type": "text", "text": SECRET});
    let mut desk = Desk::with_session();
    for known in ["standard", "fast"] {
        for strange in [
            json!("warp"),
            json!("Fast"),
            json!("priority"),
            json!("ultrafast"),
            json!(""),
            json!(null),
            json!(1),
            json!({"fast": true}),
        ] {
            desk.say(
                "chat",
                &answer("m1", "claude-opus-5-5", &said, &json!(known)),
            );
            assert!(speeds(&desk)[0].1.is_some());
            let reports = desk.say("chat", &answer("m2", "claude-opus-5-5", &said, &strange));
            assert_eq!(speeds(&desk), [("chat", None)], "{strange}");
            assert!(!format!("{reports:?}").contains("warp"));
        }
    }
    // An older Claude Code may write no speed at all
    desk.say(
        "chat",
        &answer("m3", "claude-opus-5-5", &said, &json!("fast")),
    );
    desk.call("chat", "m4", "t1", "Read", &json!({}));
    assert_eq!(speeds(&desk), [("chat", None)]);
}

#[test]
fn an_answer_that_claude_code_wrote_itself_changes_no_speed() {
    let said = json!({"type": "text", "text": SECRET});
    let mut desk = Desk::with_session();
    // Not before the first real answer either
    desk.say(
        "chat",
        &answer("m0", "<synthetic>", &said, &json!("standard")),
    );
    assert_eq!(speeds(&desk), [("chat", None)]);
    desk.say(
        "chat",
        &answer("m1", "claude-opus-5-5", &said, &json!("fast")),
    );
    for speed in [json!(null), json!("standard"), json!("warp")] {
        let reports = desk.say("chat", &answer("m2", "<synthetic>", &said, &speed));
        assert_eq!(reports, [], "{speed}");
        assert_eq!(speeds(&desk), [("chat", Some(Speed::Fast))]);
    }
}

#[test]
fn a_new_speed_comes_in_one_report_with_the_model_and_the_effort() {
    let said = json!({"type": "text", "text": SECRET});
    let mut desk = Desk::with_session();
    let mut reports = |id: &str, model: &str, speed: &str| {
        let line = answer(id, model, &said, &json!(speed));
        // The answer goes on in more lines, and those bring no news
        let first = desk.say("chat", &line);
        assert_eq!(desk.say("chat", &line), []);
        first
    };
    let first = reports("m1", "claude-opus-5-5", "fast");
    let [Report::Changed(facts)] = first.as_slice() else {
        panic!("Not one report: {first:?}");
    };
    assert_eq!(facts.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(facts.effort.as_deref(), Some("low"));
    assert_eq!(facts.speed, Some(Speed::Fast));
    assert_eq!(reports("m2", "claude-opus-5-5", "fast"), []);
    assert_eq!(reports("m3", "claude-opus-5-5", "standard").len(), 1);
    assert_eq!(reports("m4", "claude-opus-5-6", "fast").len(), 1);
}

// Who started whom. The lines are real ones of 2026-12-30, or have their form.

fn made_up(number: usize) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

fn started_by(starter: &str, child: &str) -> Value {
    json!({"type": "derived-from", "v": 1, "sessionId": child, "sessions": [
        {"type": "claude_code_session", "id": starter, "via": "launch", "started": child},
        {"type": "unknown", "id": null, "via": "launch", "started": child}]})
}

/// What a chat outside of the app says after a `/clear`.
fn cleared_from(earlier: &str) -> Value {
    json!({"type": "derived-from", "v": 1, "sessions": [
        {"type": "claude_code_session", "id": earlier, "via": "clear"}]})
}

impl Desk {
    /// `child < parent` for each session that has one, by the ends of their IDs.
    fn sessions(&self) -> Vec<String> {
        let short = |key: &AgentKey| {
            let end = key.lab_id.rsplit('-').next().unwrap();
            end.trim_start_matches('0').to_owned()
        };
        self.floor
            .values()
            .filter(|facts| facts.kind == AgentKind::Session)
            .filter_map(|facts| {
                let parent = facts.parent.as_ref()?;
                assert_eq!(parent.from, ParentFrom::Lab);
                Some(format!("{} < {}", short(&facts.key), short(&parent.key)))
            })
            .collect()
    }

    /// The same, and that OpsFloor sees it so too when it starts now.
    fn sessions_now_and_anew(&mut self) -> Vec<String> {
        let seen = self.sessions();
        self.restart();
        assert_eq!(self.sessions(), seen);
        seen
    }

    /// These lines of the recording `launched` are written: those of the chats with these numbers.
    fn launch(&mut self, system: &str, chats: std::ops::RangeInclusive<usize>) {
        let files: Vec<String> = chats
            .map(|chat| format!("{}.jsonl", made_up(chat)))
            .collect();
        for event in load(system, "launched").unwrap() {
            if let Change::Append { file, .. } = &event.change
                && files.iter().any(|name| file.ends_with(name.as_str()))
            {
                self.happen(&event);
            }
        }
    }
}

#[test]
fn on_linux_each_dev_lead_stands_under_the_architect_as_it_is_now() {
    let mut desk = Desk::new();
    // Sprint 01: the architect, in program 1, and its three dev leads
    for chat in 1..=4 {
        desk.open(
            u32::try_from(chat).unwrap(),
            &made_up(chat),
            "busy",
            moment(-60),
        );
    }
    assert_eq!(desk.sessions(), Vec::<String>::new());
    desk.launch("linux", 1..=4);
    assert_eq!(desk.sessions_now_and_anew(), ["2 < 1", "3 < 1", "4 < 1"]);

    // The architect is cleared, and nobody else has news
    desk.open(1, &made_up(5), "busy", moment(-60));
    desk.launch("linux", 5..=5);
    assert_eq!(desk.sessions_now_and_anew(), ["2 < 5", "3 < 5", "4 < 5"]);

    // It is cleared again, and starts the five dev leads of sprint 02
    desk.open(1, &made_up(6), "busy", moment(-60));
    desk.launch("linux", 6..=6);
    assert_eq!(desk.sessions_now_and_anew(), ["2 < 6", "3 < 6", "4 < 6"]);
    for chat in 7..=11 {
        desk.open(
            u32::try_from(chat).unwrap(),
            &made_up(chat),
            "busy",
            moment(-60),
        );
    }
    desk.launch("linux", 7..=11);
    assert_eq!(
        desk.sessions_now_and_anew(),
        [
            "2 < 6", "3 < 6", "4 < 6", "7 < 6", "8 < 6", "9 < 6", "10 < 6", "11 < 6"
        ]
    );
}

#[test]
fn on_windows_each_dev_lead_stands_under_the_keeper_as_it_is_now() {
    let mut desk = Desk::new();
    // The keeper was cleared, from 1 to 2, before it started its two dev leads. Both name both
    desk.open(1, &made_up(1), "busy", moment(-60));
    desk.launch("windows", 1..=1);
    assert_eq!(desk.sessions_now_and_anew(), Vec::<String>::new());
    desk.open(1, &made_up(2), "busy", moment(-60));
    desk.launch("windows", 2..=2);
    assert_eq!(desk.sessions_now_and_anew(), Vec::<String>::new());
    desk.open(3, &made_up(3), "busy", moment(-60));
    desk.open(4, &made_up(4), "busy", moment(-60));
    desk.launch("windows", 3..=4);
    assert_eq!(desk.sessions_now_and_anew(), ["3 < 2", "4 < 2"]);
}

/// Who stands under whom after each event of the recording `cleared`. The chats are counted in the order in which they came.
fn cleared(system: &str, anew: bool) -> Vec<String> {
    let events = load(system, "cleared").unwrap();
    let mut chats: Vec<&str> = Vec::new();
    for event in &events {
        if let Change::Write { json, .. } | Change::Append { line: json, .. } = &event.change
            && let Some(chat) = json["sessionId"].as_str()
            && !chats.contains(&chat)
        {
            chats.push(chat);
        }
    }
    let number = |key: &AgentKey| 1 + chats.iter().position(|chat| *chat == key.lab_id).unwrap();
    let mut desk = Desk::new();
    let mut seen = Vec::new();
    for event in &events {
        if let Change::Append { line, .. } = &event.change
            && line["sessions"][0]["via"] == "subprocess"
        {
            // The recorder did not see the program of a chat that was started by the other one, so it gets a number of ours
            let child = line["sessionId"].as_str().unwrap();
            let pid = u32::try_from(chats.iter().position(|chat| *chat == child).unwrap());
            desk.open(pid.unwrap(), child, "busy", moment(-60));
        }
        desk.happen(event);
        if anew {
            desk.restart();
        }
        let parents = desk.floor.values().filter_map(|facts| {
            let parent = facts.parent.as_ref()?;
            let AgentKind::Session = facts.kind else {
                return None;
            };
            Some(format!("{} < {}", number(&facts.key), number(&parent.key)))
        });
        seen.push(parents.collect::<Vec<_>>().join(" | "));
    }
    seen.dedup();
    seen
}

#[test]
fn a_chat_stays_under_its_starter_while_that_one_is_cleared_twice() {
    for system in ["linux", "windows"] {
        // The starter is 1, then 3, then 4. It starts 2 at first, and 5 when it is 4. Once it is closed, only its old names are known
        let seen = cleared(system, false);
        assert_eq!(
            seen,
            [
                "",
                "2 < 1",
                "2 < 3",
                "2 < 4",
                "2 < 4 | 5 < 4",
                "2 < 1 | 5 < 4",
                ""
            ],
            "{system}"
        );
        // When OpsFloor starts between the first two files of a new session, it cannot know yet who that was before. Then it says
        // the first name once more
        let but_first = |mut seen: Vec<String>| {
            seen.retain(|now| now != "2 < 1");
            seen.dedup();
            seen
        };
        assert_eq!(
            but_first(cleared(system, true)),
            but_first(seen),
            "{system}"
        );
    }
}

#[test]
fn a_line_that_is_missing_broken_or_new_costs_only_the_link() {
    let mut desk = Desk::with_session();
    desk.open(8, "lead", "busy", moment(-60));
    let answer = json!({"type": "assistant", "timestamp": moment(0), "effort": "high",
        "message": {"id": "m1", "model": "claude-opus-5-6", "content": []}});
    desk.say("chat", &answer);
    let without = desk.floor.clone();
    assert_eq!(without.len(), 2);
    let good = started_by("lead", "chat");
    let mut newer = good.clone();
    newer["v"] = json!(2);
    let mut other = good.clone();
    other["sessions"] = json!({"starter": "lead"});
    for bad in [newer, other, json!({"type": "derived-from"})] {
        // It comes late, and the last one counts
        desk.say("chat", &good);
        assert_eq!(desk.sessions(), ["chat < lead"]);
        desk.say("chat", &bad);
        assert_eq!(desk.floor, without);
    }
    desk.say("chat", &good);
    let with = desk.floor.clone();
    assert_eq!(desk.say("chat", &good), []);
    // A line that is no JSON at all leaves what was known, apart from the count
    let chat = format!("{HOME}/chat.jsonl");
    let text = fs::read_to_string(desk.root.path().join(&chat)).unwrap();
    let half = good.to_string();
    let (start, end) = half.split_at(40);
    desk.write(&chat, &format!("{text}{start}"));
    assert_eq!(desk.floor, with);
    desk.write(&chat, &format!("{text}{start}\n{end}\n"));
    assert_eq!(desk.sessions(), ["chat < lead"]);
    assert_eq!(desk.agents(), ["chat", "lead"]);
}

#[test]
fn what_a_session_was_before_is_read_once_and_looked_for_again() {
    let mut desk = Desk::new();
    desk.open(1, "new", "busy", moment(-60));
    desk.open(2, "child", "busy", moment(-60));
    desk.say("new", &cleared_from("middle"));
    desk.say("child", &started_by("old", "child"));
    assert_eq!(desk.sessions(), ["child < old"]);
    // The file of the one in between lies in another folder, and is there only now. Nobody tells of it
    let file = desk.root.path().join("projects/-work-other/middle.jsonl");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, format!("{}\n", cleared_from("old"))).unwrap();
    desk.look(Look::Tick);
    assert_eq!(desk.sessions(), ["child < new"]);
    // It is not read again
    fs::write(&file, "").unwrap();
    desk.look(Look::Tick);
    assert_eq!(desk.sessions(), ["child < new"]);
    assert_eq!(desk.agents(), ["child", "new"]);
    // And forgotten with the session that it became
    desk.alive.lock().unwrap().remove(&1);
    desk.look(Look::Tick);
    assert_eq!(desk.sessions(), ["child < old"]);
    assert!(desk.records.earlier.is_empty());
}

#[test]
fn a_session_that_a_program_opens_again_was_not_the_one_before() {
    let mut desk = Desk::new();
    desk.say(
        "other",
        &json!({"type": "user", "timestamp": moment(-600), "message": {"content": []}}),
    );
    desk.open(1, "lead", "busy", moment(-60));
    desk.open(2, "child", "busy", moment(-60));
    desk.say("child", &started_by("lead", "child"));
    // `/resume` in the terminal
    desk.open(1, "other", "busy", moment(-60));
    assert_eq!(desk.agents(), ["child", "other"]);
    assert_eq!(desk.sessions(), ["child < lead"]);
}
