//! The source with real files, the real notices of the system and the real clock. What the files mean is tested beside the code.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use jiff::Timestamp;
use opsfloor_claude_details::ClaudeDetails;
use opsfloor_core::{
    agent::{Agent, AgentId, AgentKey, Status},
    event::Event,
    fake::{FakeSource, Step, laptop, record},
    floor::{Floor, Now},
    source::{
        AgentKind, Facts, Report, Reporter, Source as _, SourceInfo, SourceReport, State, reports,
    },
};
use opsfloor_recordings::{Change, load};
use serde_json::json;
use tempfile::TempDir;
use tokio::{
    sync::mpsc::Receiver,
    time::{sleep, timeout},
};

/// What Terry was promised for a subagent.
const PROMISED: Duration = Duration::from_secs(1);

/// Enough for a slow machine that runs many tests at once.
const PATIENCE: Duration = Duration::from_secs(20);

/// The source at work, and a floor that takes in what it says.
struct Watching {
    incoming: Receiver<SourceReport>,
    floor: Floor,
}

impl Watching {
    fn start(source: ClaudeDetails) -> Self {
        let (sender, incoming) = reports();
        let mut floor = Floor::new();
        floor.add_source(source.info(), Now::read());
        let reporter = Reporter::new(source.info().id, sender);
        tokio::spawn(Box::new(source).run(reporter));
        Self { incoming, floor }
    }

    /// Says what the other source would say of a session: that it is there.
    fn session_works(&mut self, session: &str) {
        let info = SourceInfo::new("claude-sessions", laptop());
        self.floor.add_source(info.clone(), Now::read());
        let facts = Facts {
            state: Some(State::Working),
            ..Facts::new(opsfloor_claude::session(session), AgentKind::Session)
        };
        let report = SourceReport {
            source: info.id,
            report: Report::Snapshot(vec![facts]),
        };
        self.floor.take(report, Now::read()).unwrap();
    }

    fn agent(&self, key: &AgentKey) -> Option<Agent> {
        let id = AgentId::of(key);
        self.floor.agents().into_iter().find(|agent| agent.id == id)
    }

    /// Waits until the floor is as it should be, and says how long that took.
    async fn until(&mut self, what: &str, reached: impl Fn(&Self) -> bool) -> Duration {
        let began = Instant::now();
        while !reached(self) {
            let left = PATIENCE.saturating_sub(began.elapsed());
            let report = timeout(left, self.incoming.recv()).await;
            let report = report.unwrap_or_else(|_late| panic!("In vain: {what}"));
            self.floor.take(report.unwrap(), Now::read()).unwrap();
        }
        began.elapsed()
    }
}

fn write(root: &Path, file: &str, text: &str) -> PathBuf {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

/// The status file of a session that this test's own process runs, so that the source finds a real program.
fn status(root: &Path, session: &str, title: &str) {
    let text = json!({"pid": std::process::id(), "sessionId": session, "cwd": root, "name": title, "status": "busy",
        "startedAt": Timestamp::now().as_millisecond() - 1000});
    write(root, "sessions/7.json", &text.to_string());
}

/// Writes a note as Claude Code does: whole under another name, and then in its place.
fn note(root: &Path, session: &str, id: &str, text: &str) {
    let name = format!("projects/-work/{session}/subagents/agent-{id}.meta.json");
    let whole = write(root, &format!("{name}.tmp.00000000"), text);
    fs::rename(whole, root.join(name)).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_comes_and_leaves_within_a_second() {
    let root = tempfile::tempdir().unwrap();
    status(root.path(), "chat", "Lamp");
    write(root.path(), "projects/-work/chat.jsonl", "");
    let mut watching = Watching::start(ClaudeDetails::new(root.path().to_owned(), laptop()));
    watching.session_works("chat");
    let session = opsfloor_claude::session("chat");
    watching
        .until("The title", |now| {
            now.agent(&session).unwrap().title.is_some()
        })
        .await;

    // The first one also makes the folder that all of them are in
    for id in ["a1", "a2", "a3"] {
        let key = opsfloor_claude::subagent("chat", id);
        note(root.path(), "chat", id, r#"{"description":"Reader"}"#);
        let came = watching
            .until("A subagent", |now| now.agent(&key).is_some())
            .await;
        let agent = watching.agent(&key).unwrap();
        assert_eq!(agent.status, Status::Working);
        assert_eq!(agent.session, Some(AgentId::of(&session)));
        assert_eq!(agent.parent, Some(AgentId::of(&session)));

        note(root.path(), "chat", id, r#"{"finished":true}"#);
        let left = watching
            .until("Its end", |now| now.agent(&key).is_none())
            .await;
        assert!(came < PROMISED && left < PROMISED, "{came:?}, {left:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn records_that_are_not_there_yet_are_waited_for() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("later/.claude");
    let mut watching = Watching::start(ClaudeDetails::new(root.clone(), laptop()));
    watching.session_works("chat");
    let session = opsfloor_claude::session("chat");
    let key = opsfloor_claude::subagent("chat", "a1");
    // Each step once the source has seen the one before, so that each folder is new to it
    let title = |now: &Watching| now.agent(&session).unwrap().title;
    sleep(Duration::from_millis(200)).await;
    status(&root, "chat", "Lamp");
    watching
        .until("The title", |now| title(now).is_some())
        .await;
    let answer = json!({"type": "assistant", "message": {"model": "claude-opus-5-6"}});
    write(&root, "projects/-work/chat.jsonl", &format!("{answer}\n"));
    watching
        .until("The model", |now| {
            now.agent(&session).unwrap().model.is_some()
        })
        .await;
    note(&root, "chat", "a1", "{}");
    watching
        .until("A subagent", |now| now.agent(&key).is_some())
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_folder_that_is_made_anew_is_watched_again() {
    let root = tempfile::tempdir().unwrap();
    status(root.path(), "chat", "Lamp");
    write(root.path(), "projects/-work/chat.jsonl", "");
    note(root.path(), "chat", "a1", "{}");
    let mut watching = Watching::start(ClaudeDetails::new(root.path().to_owned(), laptop()));
    watching.session_works("chat");
    let [first, second, third] = ["a1", "a2", "a3"].map(|id| opsfloor_claude::subagent("chat", id));
    watching
        .until("The first", |now| now.agent(&first).is_some())
        .await;
    let folder = root.path().join("projects/-work/chat");
    fs::rename(&folder, root.path().join("projects/-work/old")).unwrap();
    note(root.path(), "chat", "a2", "{}");
    watching
        .until("The second", |now| now.agent(&second).is_some())
        .await;
    // Only a watch on the new folder can tell of this one
    sleep(Duration::from_millis(200)).await;
    note(root.path(), "chat", "a3", "{}");
    let came = watching
        .until("The third", |now| now.agent(&third).is_some())
        .await;
    assert!(came < PROMISED, "{came:?}");
}

/// The tree of a recording at one moment: who is there, and under whom.
fn tree(floor: &Floor) -> BTreeSet<(String, Option<AgentId>, Option<AgentId>)> {
    let agents = floor.agents().into_iter();
    agents
        .map(|agent| (agent.lab_id, agent.parent, agent.session))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recording_that_happens_live_gives_the_right_tree() {
    const CHAT: &str = "00000000-0000-4000-8000-000000000001";
    let session = opsfloor_claude::session(CHAT);
    let [first, second, third] = [1, 2, 3]
        .map(|number| opsfloor_claude::subagent(CHAT, &format!("a000000000000000{number}")));
    let expect = |agents: &[(&AgentKey, Option<&AgentKey>)]| -> BTreeSet<_> {
        let agents = agents.iter().map(|(key, parent)| {
            let session = parent.map(|_| AgentId::of(&session));
            (key.lab_id.clone(), parent.map(AgentId::of), session)
        });
        agents.collect()
    };
    let chat = (&session, None);
    let steps = [
        expect(&[chat, (&first, Some(&session))]),
        expect(&[chat, (&first, Some(&session)), (&second, Some(&session))]),
        expect(&[
            chat,
            (&first, Some(&session)),
            (&second, Some(&session)),
            (&third, Some(&second)),
        ]),
        expect(&[chat, (&second, Some(&session)), (&third, Some(&second))]),
        expect(&[chat, (&second, Some(&session))]),
        expect(&[chat]),
    ];

    for system in ["linux", "windows"] {
        let root = tempfile::tempdir().unwrap();
        let runs = Arc::new(AtomicBool::new(true));
        let still = Arc::clone(&runs);
        let source = ClaudeDetails::new(root.path().to_owned(), laptop()).with_running(Arc::new(
            move |programs| {
                let runs = still.load(Ordering::Relaxed);
                let programs = programs.iter().filter(|_| runs);
                Some(programs.map(|program| program.pid).collect())
            },
        ));
        let mut watching = Watching::start(source);
        watching.session_works(CHAT);
        let mut steps = steps.iter();
        for event in load(system, "subagents").unwrap() {
            event.apply(root.path()).unwrap();
            if let Change::Write { file, .. } = &event.change
                && file.ends_with(".meta.json")
            {
                let step = steps.next().unwrap();
                watching
                    .until("The next step", |now| tree(&now.floor) == *step)
                    .await;
            }
        }
        assert!(steps.next().is_none(), "{system}");
        runs.store(false, Ordering::Relaxed);
    }
}

#[tokio::test(start_paused = true)]
async fn it_says_all_it_knows_first_and_never_falls_silent() {
    let root = tempfile::tempdir().unwrap();
    status(root.path(), "chat", "Lamp");
    write(root.path(), "projects/-work/chat.jsonl", "");
    note(root.path(), "chat", "a1", r#"{"description":"Reader"}"#);
    let session = opsfloor_claude::session("chat");
    let works = Facts {
        state: Some(State::Working),
        ..Facts::new(session.clone(), AgentKind::Session)
    };
    let sessions = FakeSource::scripted(
        SourceInfo::new("claude-sessions", laptop()),
        vec![Step::Say(Report::Snapshot(vec![works]))],
    );
    let details = ClaudeDetails::new(root.path().to_owned(), laptop());
    let events = record(
        vec![Box::new(sessions), Box::new(details)],
        "2026-01-01T12:00:00Z".parse().unwrap(),
        Duration::from_mins(5),
    )
    .await;
    let mut last_site = None;
    let mut titles = BTreeSet::new();
    for event in events {
        match event.event {
            Event::Site { site } => last_site = Some(site),
            Event::Agent { agent } => {
                titles.extend(agent.title);
                assert_ne!(agent.status, Status::Unknown);
            }
            Event::AgentLeft { .. } => panic!("Nobody left"),
            Event::Snapshot { .. } | Event::Light { .. } | Event::Heartbeat { .. } => {}
        }
    }
    assert!(last_site.unwrap().reporting);
    assert_eq!(
        titles,
        BTreeSet::from(["Lamp".to_owned(), "Reader".to_owned()])
    );
}

#[tokio::test]
async fn it_ends_when_nobody_listens() {
    let root: TempDir = tempfile::tempdir().unwrap();
    let source = Box::new(ClaudeDetails::new(root.path().to_owned(), laptop()));
    let (sender, mut incoming) = reports();
    let running = tokio::spawn(source.clone().run(Reporter::new(source.info().id, sender)));
    let first = incoming.recv().await.unwrap();
    assert_eq!(first.report, Report::Snapshot(Vec::new()));
    drop(incoming);
    timeout(PATIENCE, running).await.unwrap().unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_stands_under_its_starter_also_after_that_one_is_cleared() {
    let root = tempfile::tempdir().unwrap();
    let program = |number: u32, session: &str| {
        let text = json!({"pid": std::process::id(), "sessionId": session, "cwd": "/work", "status": "busy",
            "startedAt": Timestamp::now().as_millisecond() - 1000});
        write(
            root.path(),
            &format!("sessions/{number}.json"),
            &text.to_string(),
        );
    };
    let chat = |session: &str, entry: serde_json::Value| {
        let line = json!({"type": "derived-from", "v": 1, "sessions": [entry]});
        write(
            root.path(),
            &format!("projects/-work/{session}.jsonl"),
            &format!("{line}\n"),
        );
    };
    program(1, "lead");
    write(root.path(), "projects/-work/lead.jsonl", "");
    let mut watching = Watching::start(ClaudeDetails::new(root.path().to_owned(), laptop()));
    watching.session_works("child");
    let child = opsfloor_claude::session("child");
    let under = |starter: &str| {
        let starter = AgentId::of(&opsfloor_claude::session(starter));
        let child = child.clone();
        move |watching: &Watching| {
            watching.agent(&child).and_then(|agent| agent.parent) == Some(starter)
        }
    };

    program(2, "child");
    chat(
        "child",
        json!({"type": "claude_code_session", "id": "lead", "via": "launch", "started": "child"}),
    );
    let took = watching.until("the starter", under("lead")).await;
    assert!(took < PROMISED, "It took {took:?}");

    program(1, "cleared");
    chat(
        "cleared",
        json!({"type": "claude_code_session", "id": "lead", "via": "clear"}),
    );
    let took = watching
        .until("what the starter is now", under("cleared"))
        .await;
    assert!(took < PROMISED, "It took {took:?}");
}
