//! The source with real files, real processes and the real clock, as the floor sees it.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt as _;
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    io::{Read as _, stdin},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

use opsfloor_claude_sessions::{
    CLOSES_WITHIN, ClaudeSessions, READS_WITHIN, SETTLES_WITHIN, STATES_WITHIN,
};
use opsfloor_core::{
    agent::{Agent, Status, WaitingFor},
    fake::laptop,
    floor::{Floor, Now},
    source::{HEARTBEAT_EVERY, Report, Reporter, Source as _, SourceReport, reports},
};
use opsfloor_recordings::{Change, Event, load, schema};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::{
    sync::mpsc::Receiver,
    task::{JoinHandle, JoinSet},
    time::{Instant, resume, timeout, timeout_at},
};

/// Much longer than a change takes, for a busy machine, and shorter than the time between two heartbeats. So a change that only a
/// heartbeat finds is too late.
const SOON: Duration = Duration::from_secs(8);

const PERMISSION: (Status, Option<WaitingFor>) = (Status::Waiting, Some(WaitingFor::Permission));
const WORKING: (Status, Option<WaitingFor>) = (Status::Working, None);
const IDLE: (Status, Option<WaitingFor>) = (Status::Idle, None);
const UNKNOWN: (Status, Option<WaitingFor>) = (Status::Unknown, None);

type Outcome = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// The source at work, and the floor that hears it.
struct Watching {
    floor: Floor,
    incoming: Receiver<SourceReport>,
    running: JoinHandle<Outcome>,
    snapshots: usize,
}

impl Watching {
    /// Starts it, and does not wait for anything.
    fn begin(source: ClaudeSessions) -> Self {
        let mut floor = Floor::new();
        floor.add_source(source.info(), Now::read());
        let (sender, incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        Self {
            floor,
            incoming,
            running: tokio::spawn(Box::new(source).run(reporter)),
            snapshots: 0,
        }
    }

    /// Starts it, and waits for its first report.
    async fn start(source: ClaudeSessions) -> Self {
        let mut watching = Self::begin(source);
        watching.next().await;
        assert_eq!(watching.snapshots, 1, "The first report is a snapshot");
        watching
    }

    async fn next(&mut self) {
        let report = self.incoming.recv().await.expect("The source goes on");
        self.snapshots += usize::from(matches!(report.report, Report::Snapshot(_)));
        self.floor.take(report, Now::read()).unwrap();
        for agent in self.floor.agents() {
            assert_eq!(
                (agent.title, agent.model, agent.effort, agent.project),
                (None, None, None, None),
                "The other source states these"
            );
        }
    }

    /// Whether the machine counts as one whose sources report.
    fn is_live(&self) -> bool {
        self.floor.sites()[0].reporting
    }

    /// Lets the floor hear the source until the machine counts as silent. The clock is to be paused: then the 45 seconds take no
    /// time, and only the news of the system does.
    async fn until_silent(&mut self) {
        let began = std::time::Instant::now();
        while self.is_live() {
            assert!(
                began.elapsed() < SOON,
                "It still says that it sees everything"
            );
            let silence = self.floor.next_silence().unwrap();
            if timeout_at(silence, self.next()).await.is_err() {
                self.floor.notice_silence(Now::read());
            }
        }
    }

    /// Every session by its ID, and what it does.
    fn all(&self) -> BTreeMap<String, (Status, Option<WaitingFor>)> {
        self.floor
            .agents()
            .into_iter()
            .map(|agent| (agent.lab_id, (agent.status, agent.waiting_for)))
            .collect()
    }

    fn agent(&self, session: &str) -> Agent {
        let mut agents = self.floor.agents().into_iter();
        agents.find(|agent| agent.lab_id == session).unwrap()
    }

    /// Waits until exactly these sessions are there and do this.
    async fn until(&mut self, expected: &[(&str, (Status, Option<WaitingFor>))]) {
        let expected = expected
            .iter()
            .map(|(session, does)| ((*session).to_owned(), *does))
            .collect();
        let end = Instant::now() + SOON;
        while self.all() != expected {
            let news = timeout_at(end, self.next()).await;
            assert!(news.is_ok(), "Not {expected:?}, but {:?}", self.all());
        }
    }

    /// Checks that nothing at all is reported for this long.
    async fn hears_nothing_for(&mut self, time: Duration) {
        assert!(
            timeout(time, self.next()).await.is_err(),
            "{:?}",
            self.all()
        );
    }
}

/// A folder like `~/.claude`.
struct Claude(TempDir);

impl Claude {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("sessions")).unwrap();
        Self(folder)
    }

    fn source(&self) -> ClaudeSessions {
        ClaudeSessions::new(laptop(), self.0.path()).without_list()
    }

    fn sessions(&self) -> PathBuf {
        self.0.path().join("sessions")
    }

    fn write(&self, program: &Program, text: &str) {
        fs::write(self.file(program), text).unwrap();
    }

    fn file(&self, program: &Program) -> PathBuf {
        self.sessions().join(format!("{}.json", program.child.id()))
    }
}

/// A process that stands for the `claude` of a session. It is killed when the test is done with it.
struct Program {
    child: Child,
    started: u64,
}

impl Program {
    /// This very test program, which runs [`stand_in`] alone.
    fn start() -> Self {
        let child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "stand_in", "--ignored"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let started = started(child.id());
        Self { child, started }
    }

    /// What Claude Code writes about a session that this process runs.
    fn status(&self, session: &str, status: &str) -> Value {
        let mut value = json!({
            "sessionId": session, "status": status, "cwd": "/work/made-up", "name": "A title",
        });
        self.sign(&mut value);
        value
    }

    fn waits_for(&self, session: &str, what: &str) -> Value {
        let mut value = self.status(session, "waiting");
        value["waitingFor"] = what.into();
        value
    }

    /// Makes this process the one that a status file is about.
    fn sign(&self, value: &mut Value) {
        let system = if cfg!(windows) { "win32" } else { "linux" };
        value["pid"] = self.child.id().into();
        value["pidDomain"] = format!("{system}:computer").into();
        value["procStart"] = self.started.to_string().into();
    }

    fn close(&mut self) {
        drop(self.child.stdin.take());
        self.child.wait().unwrap();
    }

    fn kill(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.kill();
    }
}

/// When a process started, as Claude Code writes it on this system.
#[cfg(target_os = "linux")]
fn started(pid: u32) -> u64 {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let (_, fields) = stat.rsplit_once(')').unwrap();
    fields.split_whitespace().nth(19).unwrap().parse().unwrap()
}

#[cfg(not(target_os = "linux"))]
fn started(pid: u32) -> u64 {
    use sysinfo::{Pid, ProcessesToUpdate, System};

    let pid = Pid::from_u32(pid);
    let mut system = System::new().unwrap();
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), false);
    (system.process(pid).unwrap().start_time() + 11_644_473_600) * 10_000_000
}

/// A command that prints this file, as `claude agents --json` prints its list.
fn prints(file: &Path) -> (&'static str, Vec<OsString>) {
    if cfg!(windows) {
        ("cmd", vec!["/c".into(), "type".into(), file.into()])
    } else {
        ("cat", vec![file.into()])
    }
}

#[test]
#[ignore = "It is no test: the others start it as a process that stands for a session's"]
fn stand_in() {
    let mut nothing = Vec::new();
    stdin().read_to_end(&mut nothing).unwrap();
}

/// What the recorded chat does by its status file.
fn does(status: &Value) -> Option<(Status, Option<WaitingFor>)> {
    Some(match status["status"].as_str()? {
        "busy" => WORKING,
        "idle" => IDLE,
        "waiting" if status["waitingFor"] == "permission prompt" => PERMISSION,
        "waiting" if status["waitingFor"] == "input needed" => {
            (Status::Waiting, Some(WaitingFor::Answer))
        }
        other => panic!("No recording has {other}"),
    })
}

/// Repeats a recording step by step, with a process that starts and ends when the recorded one did. After each step the list has to
/// be right, and it has to say the same as `claude agents --json` did.
async fn replay(events: Vec<Event>) {
    let claude = Claude::new();
    let mut watching = Watching::start(claude.source()).await;
    let mut program = None;
    let mut expected = BTreeMap::new();
    for mut event in events {
        match &mut event.change {
            Change::Start { .. } => program = Some(Program::start()),
            Change::Exit { how } => {
                let mut program = program.take().unwrap();
                if how == "killed" {
                    program.kill();
                } else {
                    program.close();
                }
                expected.clear();
            }
            Change::Write { file, json } if file.starts_with("sessions/") => {
                let program: &Program = program.as_ref().unwrap();
                *file = format!("sessions/{}.json", program.child.id());
                program.sign(json);
                if let Some(does) = does(json) {
                    expected.insert(json["sessionId"].as_str().unwrap().to_owned(), does);
                }
            }
            Change::Remove { file } if file.starts_with("sessions/") => {
                // After a kill, the process is gone before the file.
                let files = fs::read_dir(claude.sessions()).unwrap();
                let left = files.map(|file| file.unwrap().file_name()).next().unwrap();
                *file = format!("sessions/{}", left.to_str().unwrap());
            }
            Change::List { sessions } => {
                let listed: BTreeMap<_, _> = sessions
                    .iter()
                    .map(|one| (one["sessionId"].as_str().unwrap(), does(one).unwrap()))
                    .collect();
                let all = watching.all();
                assert!(all.iter().map(|(id, does)| (id.as_str(), *does)).eq(listed));
                for one in sessions {
                    let agent = watching.agent(one["sessionId"].as_str().unwrap());
                    assert_eq!(agent.folder.as_deref(), one["cwd"].as_str());
                }
            }
            _ => {}
        }
        event.apply(claude.0.path()).unwrap();
        let expected: Vec<_> = expected
            .iter()
            .map(|(session, does)| (session.as_str(), *does))
            .collect();
        watching.until(&expected).await;
    }
    assert_eq!(watching.all(), BTreeMap::new());
}

#[tokio::test]
async fn every_recording_gives_the_right_list() {
    let mut replays = JoinSet::new();
    for system in ["windows", "linux"] {
        for name in schema::NAMES {
            replays.spawn(replay(load(system, name).unwrap()));
        }
    }
    replays.join_all().await;
}

#[tokio::test]
async fn a_file_that_takes_the_place_of_another_is_read() {
    let claude = Claude::new();
    let program = Program::start();
    let mut watching = Watching::start(claude.source()).await;
    let beside = claude.sessions().join("made-up.tmp");
    for (status, does) in [
        (program.status("one", "busy"), WORKING),
        (program.waits_for("one", "permission prompt"), PERMISSION),
        (program.status("one", "idle"), IDLE),
    ] {
        fs::write(&beside, status.to_string()).unwrap();
        fs::rename(&beside, claude.file(&program)).unwrap();
        watching.until(&[("one", does)]).await;
    }
}

#[tokio::test]
async fn a_session_says_where_it_is_and_how_it_opens() {
    let claude = Claude::new();
    let program = Program::start();
    let mut status = program.status("one", "idle");
    status["hostSessionId"] = "local_made-up".into();
    claude.write(&program, &status.to_string());
    let watching = Watching::start(claude.source()).await;
    let agent = watching.agent("one");
    assert_eq!(agent.folder.as_deref(), Some("/work/made-up"));
    assert_eq!(
        agent.open_url.as_deref(),
        Some("claude://claude.ai/epitaxy/local_made-up")
    );
}

#[tokio::test]
async fn a_file_that_stays_half_written_is_unknown_and_never_gone() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    watching.until(&[("one", IDLE)]).await;
    claude.write(&program, "{\"sessionId\":\"one\",\"sta");
    watching.until(&[("one", UNKNOWN)]).await;
    claude.write(&program, &program.status("one", "busy").to_string());
    watching.until(&[("one", WORKING)]).await;
}

#[tokio::test]
async fn a_moment_of_half_a_file_does_not_interrupt_waiting() {
    let claude = Claude::new();
    let program = Program::start();
    let waits = program.waits_for("one", "permission prompt").to_string();
    claude.write(&program, &waits);
    let mut watching = Watching::start(claude.source()).await;
    let since = watching.agent("one").waiting_since.unwrap();
    let (half, _) = waits.split_at(waits.len() / 2);
    for _ in 0..20 {
        claude.write(&program, half);
        claude.write(&program, &waits);
    }
    watching.hears_nothing_for(SETTLES_WITHIN * 3).await;
    assert_eq!(watching.agent("one").waiting_since, Some(since));
    claude.write(&program, &program.status("one", "busy").to_string());
    watching.until(&[("one", WORKING)]).await;
}

#[tokio::test]
async fn a_first_write_without_a_status_is_unknown_when_nothing_follows() {
    let claude = Claude::new();
    let program = Program::start();
    let mut watching = Watching::start(claude.source()).await;
    let mut status = program.status("one", "idle");
    status.as_object_mut().unwrap().remove("status");
    claude.write(&program, &status.to_string());
    // The light would turn gray for each chat that starts.
    watching.hears_nothing_for(STATES_WITHIN / 2).await;
    watching.until(&[("one", UNKNOWN)]).await;
}

#[tokio::test]
async fn a_status_that_nobody_knows_is_unknown() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    claude.write(&program, &program.status("one", "dreaming").to_string());
    watching.until(&[("one", UNKNOWN)]).await;
}

#[tokio::test]
async fn a_killed_session_leaves_though_its_file_stays() {
    let claude = Claude::new();
    let (mut first, second) = (Program::start(), Program::start());
    claude.write(&first, &first.status("one", "busy").to_string());
    claude.write(&second, &second.status("two", "busy").to_string());
    let mut watching = Watching::start(claude.source()).await;
    watching.until(&[("one", WORKING), ("two", WORKING)]).await;
    first.kill();
    watching.until(&[("two", WORKING)]).await;
    assert!(claude.file(&first).exists());
}

#[tokio::test]
async fn a_file_that_a_killed_session_left_is_no_session() {
    let claude = Claude::new();
    let mut program = Program::start();
    claude.write(&program, &program.status("killed", "busy").to_string());
    program.kill();
    let mut watching = Watching::start(claude.source()).await;
    assert_eq!(watching.all(), BTreeMap::new());
    claude.write(&program, &program.status("killed", "idle").to_string());
    watching.hears_nothing_for(SETTLES_WITHIN * 3).await;
}

#[tokio::test]
async fn a_process_that_got_the_number_of_a_killed_one_is_no_session() {
    let claude = Claude::new();
    let mut program = Program::start();
    let real = program.started;
    // Ten seconds on Windows, and one that no process has on Linux.
    program.started = real - 100_000_000.min(real);
    claude.write(&program, &program.status("killed", "busy").to_string());
    let mut watching = Watching::start(claude.source()).await;
    watching.until(&[]).await;
    program.started = real;
    claude.write(&program, &program.status("new", "idle").to_string());
    watching.until(&[("new", IDLE)]).await;
}

#[tokio::test]
async fn a_session_whose_file_is_gone_stays_until_its_process_ends() {
    let claude = Claude::new();
    let mut program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    fs::remove_file(claude.file(&program)).unwrap();
    watching.hears_nothing_for(CLOSES_WITHIN / 2).await;
    watching.until(&[("one", UNKNOWN)]).await;
    program.close();
    watching.until(&[]).await;
}

#[tokio::test]
async fn a_folder_that_goes_and_comes_back_is_read_again() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    fs::remove_dir_all(claude.sessions()).unwrap();
    // It is silent now, so nothing here can tell when it has seen that. Either way it has to go on.
    fs::create_dir_all(claude.sessions()).unwrap();
    for (status, does) in [("busy", WORKING), ("idle", IDLE), ("busy", WORKING)] {
        claude.write(&program, &program.status("one", status).to_string());
        watching.until(&[("one", does)]).await;
    }
    assert!(watching.snapshots > 1, "A new watch begins with a snapshot");
}

/// The folder that is watched is still there under another name, and says nothing on Windows. The one above it does.
#[tokio::test]
async fn another_folder_in_its_place_is_watched() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    fs::rename(claude.sessions(), claude.0.path().join("old")).unwrap();
    fs::create_dir_all(claude.sessions()).unwrap();
    for (status, does) in [("busy", WORKING), ("idle", IDLE)] {
        claude.write(&program, &program.status("one", status).to_string());
        watching.until(&[("one", does)]).await;
    }
}

/// Windows refuses to rename a folder while something in it is watched.
#[cfg(unix)]
#[tokio::test]
async fn another_folder_of_claude_in_its_place_is_watched() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join(".claude");
    let program = Program::start();
    let file = folder
        .join("sessions")
        .join(format!("{}.json", program.child.id()));
    fs::create_dir_all(folder.join("sessions")).unwrap();
    fs::write(&file, program.status("one", "idle").to_string()).unwrap();
    let source = ClaudeSessions::new(laptop(), &folder).without_list();
    let mut watching = Watching::start(source).await;
    watching.until(&[("one", IDLE)]).await;
    fs::rename(&folder, home.path().join("old")).unwrap();
    fs::create_dir_all(folder.join("sessions")).unwrap();
    for (status, does) in [("busy", WORKING), ("idle", IDLE)] {
        fs::write(&file, program.status("one", status).to_string()).unwrap();
        watching.until(&[("one", does)]).await;
    }
}

#[tokio::test]
async fn a_folder_that_is_not_there_yet_is_waited_for() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("not").join("yet");
    let program = Program::start();
    let source = ClaudeSessions::new(laptop(), &folder).without_list();
    let mut watching = Watching::begin(source);
    let sessions = folder.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let file = sessions.join(format!("{}.json", program.child.id()));
    fs::write(&file, program.status("one", "idle").to_string()).unwrap();
    watching.until(&[("one", IDLE)]).await;
    fs::write(&file, program.status("one", "busy").to_string()).unwrap();
    watching.until(&[("one", WORKING)]).await;
}

/// Without its folder the source sees nothing. So the page has to say so, and must not look calm.
#[tokio::test(start_paused = true)]
async fn a_folder_that_goes_turns_the_machine_silent_and_live_again_when_it_is_back() {
    let claude = Claude::new();
    let (stays, mut dies) = (Program::start(), Program::start());
    let waits = |program: &Program, session| {
        let status = program.waits_for(session, "permission prompt");
        claude.write(program, &status.to_string());
    };
    waits(&stays, "stays");
    waits(&dies, "dies");
    let mut watching = Watching::start(claude.source()).await;
    assert!(watching.is_live());
    assert_eq!(watching.all()["dies"], PERMISSION);

    fs::remove_dir_all(claude.sessions()).unwrap();
    watching.until_silent().await;
    assert_eq!(
        watching.all(),
        [("dies", UNKNOWN), ("stays", UNKNOWN)]
            .map(|(session, does)| (session.to_owned(), does))
            .into()
    );
    assert_eq!(watching.snapshots, 1, "It said nothing meanwhile");

    dies.kill();
    resume();
    let beside = claude.0.path().join("beside");
    fs::create_dir_all(&beside).unwrap();
    for (program, session) in [(&stays, "stays"), (&dies, "dies")] {
        let status = program.waits_for(session, "permission prompt");
        let name = claude.file(program);
        fs::write(beside.join(name.file_name().unwrap()), status.to_string()).unwrap();
    }
    fs::rename(&beside, claude.sessions()).unwrap();
    // The very first report is right: the one that died is not in it.
    timeout(SOON, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(watching.snapshots, 2);
    assert_eq!(watching.all(), [("stays".to_owned(), PERMISSION)].into());
    claude.write(&stays, &stays.status("stays", "busy").to_string());
    watching.until(&[("stays", WORKING)]).await;
}

#[tokio::test(start_paused = true)]
async fn without_its_folder_it_does_not_count_as_reporting() {
    let home = tempfile::tempdir().unwrap();
    for folder in [home.path().to_path_buf(), home.path().join("not/yet")] {
        let source = ClaudeSessions::new(laptop(), folder).without_list();
        let mut watching = Watching::begin(source);
        let hour = Duration::from_hours(1);
        assert!(timeout(hour, watching.next()).await.is_err());
        assert!(!watching.is_live());
        assert!(!watching.running.is_finished());
    }
}

/// Not even the root of its path is there, such as when a drive is taken away.
#[cfg(windows)]
#[tokio::test(start_paused = true)]
async fn a_drive_that_is_not_there_does_not_end_it() {
    let mut drives = ('D'..='Z').rev().map(|letter| format!("{letter}:\\"));
    let drive = drives.find(|drive| !Path::new(drive).exists()).unwrap();
    let source = ClaudeSessions::new(laptop(), Path::new(&drive).join("claude")).without_list();
    let mut watching = Watching::begin(source);
    let hour = Duration::from_hours(1);
    assert!(timeout(hour, watching.next()).await.is_err());
    assert!(!watching.is_live());
    assert!(!watching.running.is_finished());
}

#[tokio::test]
async fn the_list_is_asked_about_a_file_that_nobody_understands() {
    let claude = Claude::new();
    let program = Program::start();
    let listed = json!([{
        "pid": program.child.id(), "sessionId": "one", "cwd": "/work/made-up", "kind": "interactive",
        "status": "waiting", "waitingFor": "permission prompt",
    }]);
    let list = claude.0.path().join("list.json");
    fs::write(&list, listed.to_string()).unwrap();
    claude.write(&program, &program.status("one", "idle").to_string());
    let (command, args) = prints(&list);
    let mut watching = Watching::start(claude.source().with_list(command, args)).await;
    for nothing in [
        "{".to_owned(),
        program.status("one", "dreaming").to_string(),
    ] {
        claude.write(&program, &nothing);
        watching.until(&[("one", PERMISSION)]).await;
        claude.write(&program, &program.status("one", "busy").to_string());
        watching.until(&[("one", WORKING)]).await;
    }
}

/// So a new way to write the start does not make every session disappear, which would look calm.
#[tokio::test]
async fn the_list_can_vouch_for_a_process_whose_start_does_not_fit() {
    let claude = Claude::new();
    let mut program = Program::start();
    program.started = 1;
    let list = claude.0.path().join("list.json");
    let listed = json!([{"pid": program.child.id(), "sessionId": "one", "status": "idle"}]);
    fs::write(&list, listed.to_string()).unwrap();
    let (command, args) = prints(&list);
    let mut watching = Watching::start(claude.source().with_list(command, args)).await;
    for (status, does) in [
        (program.status("one", "idle"), IDLE),
        (program.waits_for("one", "permission prompt"), PERMISSION),
        (program.status("one", "busy"), WORKING),
    ] {
        claude.write(&program, &status.to_string());
        watching.until(&[("one", does)]).await;
    }
    program.kill();
    watching.until(&[]).await;
}

#[tokio::test]
async fn a_session_that_only_the_list_knows_is_unknown() {
    let claude = Claude::new();
    let mut program = Program::start();
    let list = claude.0.path().join("list.json");
    let listed = json!([{"pid": program.child.id(), "sessionId": "one", "status": "idle"}]);
    fs::write(&list, listed.to_string()).unwrap();
    let (command, args) = prints(&list);
    let mut watching = Watching::start(claude.source().with_list(command, args)).await;
    // Nothing would tell when it is not idle anymore.
    watching.until(&[("one", UNKNOWN)]).await;
    program.kill();
    watching.until(&[]).await;
}

#[tokio::test]
async fn the_files_are_enough_without_the_command() {
    let claude = Claude::new();
    let program = Program::start();
    let source = claude
        .source()
        .with_list("opsfloor-no-such-command", Vec::new());
    let mut watching = Watching::start(source).await;
    claude.write(&program, "{");
    claude.write(&program, &program.status("one", "idle").to_string());
    watching.until(&[("one", IDLE)]).await;
    claude.write(&program, "{");
    watching.until(&[("one", UNKNOWN)]).await;
}

/// Seen with `/clear`, which goes on with a new session in the same process.
#[tokio::test]
async fn a_new_session_in_the_same_process_ends_the_old_one() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "busy").to_string());
    let mut watching = Watching::start(claude.source()).await;
    claude.write(&program, &program.status("two", "idle").to_string());
    watching.until(&[("two", IDLE)]).await;
}

#[tokio::test]
async fn of_two_programs_in_one_session_the_one_that_waits_counts() {
    let claude = Claude::new();
    let (first, mut second) = (Program::start(), Program::start());
    claude.write(&first, &first.status("one", "busy").to_string());
    claude.write(&second, &second.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    watching.until(&[("one", WORKING)]).await;
    let waits = second.waits_for("one", "permission prompt");
    claude.write(&second, &waits.to_string());
    watching.until(&[("one", PERMISSION)]).await;
    second.kill();
    watching.until(&[("one", WORKING)]).await;
}

#[tokio::test(start_paused = true)]
async fn a_quiet_source_sends_its_heartbeat() {
    let claude = Claude::new();
    let mut watching = Watching::start(claude.source()).await;
    for _ in 0..3 {
        let before = Instant::now();
        let report = watching.incoming.recv().await.unwrap().report;
        assert_eq!(report, Report::Heartbeat);
        assert!(before.elapsed() <= HEARTBEAT_EVERY + Duration::from_millis(10));
    }
}

#[tokio::test]
async fn it_ends_when_nobody_reads_its_reports() {
    let claude = Claude::new();
    let watching = Watching::start(claude.source()).await;
    drop(watching.incoming);
    let ended = timeout(SOON, watching.running).await.unwrap().unwrap();
    ended.unwrap();
}

/// Windows has no such permission in Rust's library.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_folder_that_cannot_be_read_does_not_end_it_and_is_seen_again_once_it_can_be() {
    let claude = Claude::new();
    let program = Program::start();
    claude.write(&program, &program.status("one", "idle").to_string());
    let mut watching = Watching::start(claude.source()).await;
    fs::rename(claude.sessions(), claude.0.path().join("old")).unwrap();
    fs::create_dir_all(claude.sessions()).unwrap();
    claude.write(&program, &program.status("one", "busy").to_string());
    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o000)).unwrap();
    watching.until_silent().await;
    assert_eq!(watching.all(), [("one".to_owned(), UNKNOWN)].into());
    let hour = Duration::from_hours(1);
    assert!(timeout(hour, watching.next()).await.is_err());
    assert!(!watching.running.is_finished());

    // The system does not say this, so it is found by trying again.
    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o700)).unwrap();
    timeout(HEARTBEAT_EVERY, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(watching.all(), [("one".to_owned(), WORKING)].into());
}

/// Another program holds a file, so that nobody can read it until this is dropped.
struct Locked {
    #[cfg(unix)]
    file: PathBuf,
    #[cfg(windows)]
    _held: fs::File,
}

#[cfg(unix)]
impl Locked {
    fn lock(file: &Path) -> Self {
        fs::set_permissions(file, fs::Permissions::from_mode(0o000)).unwrap();
        Self {
            file: file.to_path_buf(),
        }
    }

    /// A new file that nobody could read for even a moment.
    fn create(file: PathBuf, text: &str) -> Self {
        let beside = file.with_extension("made-up");
        fs::write(&beside, text).unwrap();
        fs::set_permissions(&beside, fs::Permissions::from_mode(0o000)).unwrap();
        fs::rename(&beside, &file).unwrap();
        Self { file }
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        // It can fail when a test has failed already and its folder is still closed.
        drop(fs::set_permissions(
            &self.file,
            fs::Permissions::from_mode(0o600),
        ));
    }
}

#[cfg(windows)]
impl Locked {
    /// Windows refuses this while the source reads the file, so it is tried again.
    fn lock(file: &Path) -> Self {
        let began = std::time::Instant::now();
        loop {
            match fs::OpenOptions::new().read(true).share_mode(0).open(file) {
                Ok(held) => return Self { _held: held },
                Err(why) => assert!(began.elapsed() < SOON, "{why}"),
            }
        }
    }

    /// A new file that nobody could read for even a moment.
    fn create(file: PathBuf, text: &str) -> Self {
        use std::io::Write as _;

        let mut held = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(file)
            .unwrap();
        held.write_all(text.as_bytes()).unwrap();
        Self { _held: held }
    }
}

/// How long it can take until a lock is noticed that the system does not tell of, and until it counts.
const COUNTS_WITHIN: Duration = HEARTBEAT_EVERY.saturating_add(READS_WITHIN);

#[tokio::test(start_paused = true)]
async fn a_known_file_that_stays_locked_is_unknown_and_all_others_stay_true() {
    let claude = Claude::new();
    let (held, other) = (Program::start(), Program::start());
    let waits = held.waits_for("held", "permission prompt").to_string();
    claude.write(&held, &waits);
    claude.write(&other, &other.status("other", "busy").to_string());
    let mut watching = Watching::start(claude.source()).await;
    assert_eq!(watching.all()["held"], PERMISSION);

    let locked = Locked::lock(&claude.file(&held));
    let end = Instant::now() + COUNTS_WITHIN + SETTLES_WITHIN;
    while watching.all()["held"] != UNKNOWN {
        timeout_at(end, watching.next()).await.unwrap();
        assert_eq!(watching.all()["other"], WORKING);
    }
    for _ in 0..5 {
        timeout(HEARTBEAT_EVERY * 2, watching.next()).await.unwrap();
        assert!(watching.is_live());
        assert_eq!(watching.all()["held"], UNKNOWN);
        assert_eq!(watching.all()["other"], WORKING);
    }

    drop(locked);
    let end = Instant::now() + HEARTBEAT_EVERY + SETTLES_WITHIN;
    while watching.all()["held"] != PERMISSION {
        timeout_at(end, watching.next()).await.unwrap();
    }
    assert_eq!(watching.snapshots, 1, "It needed no new start");
}

/// Nobody can say which session it is, and it may wait. So the machine must not look calm.
#[tokio::test(start_paused = true)]
async fn a_new_file_that_stays_locked_turns_the_machine_silent_until_it_can_be_read() {
    let claude = Claude::new();
    let (new, other) = (Program::start(), Program::start());
    claude.write(&other, &other.status("other", "busy").to_string());
    let mut watching = Watching::start(claude.source()).await;
    let waits = new.waits_for("new", "permission prompt").to_string();
    let locked = Locked::create(claude.file(&new), &waits);
    watching.until_silent().await;
    let hour = Duration::from_hours(1);
    assert!(timeout(hour, watching.next()).await.is_err());

    drop(locked);
    let within = HEARTBEAT_EVERY + SETTLES_WITHIN;
    timeout(within, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(
        watching.all(),
        [("new", PERMISSION), ("other", WORKING)]
            .map(|(session, does)| (session.to_owned(), does))
            .into()
    );
}

/// The same from the start: the first report must not lack a session.
#[tokio::test(start_paused = true)]
async fn it_does_not_begin_to_report_while_a_file_is_locked_that_nobody_can_name() {
    let claude = Claude::new();
    let program = Program::start();
    let waits = program.waits_for("one", "permission prompt").to_string();
    let locked = Locked::create(claude.file(&program), &waits);
    let mut watching = Watching::begin(claude.source());
    let hour = Duration::from_hours(1);
    assert!(timeout(hour, watching.next()).await.is_err());
    assert!(!watching.is_live());
    drop(locked);
    let within = HEARTBEAT_EVERY + SETTLES_WITHIN;
    timeout(within, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(watching.all(), [("one".to_owned(), PERMISSION)].into());
}

#[tokio::test]
async fn the_list_can_name_the_session_of_a_locked_file() {
    let claude = Claude::new();
    let program = Program::start();
    let listed = json!([{
        "pid": program.child.id(), "sessionId": "one", "status": "waiting", "waitingFor": "permission prompt",
    }]);
    let list = claude.0.path().join("list.json");
    fs::write(&list, listed.to_string()).unwrap();
    let _locked = Locked::create(claude.file(&program), "{}");
    let (command, args) = prints(&list);
    let watching = Watching::start(claude.source().with_list(command, args)).await;
    assert!(watching.is_live());
    assert_eq!(watching.all(), [("one".to_owned(), PERMISSION)].into());
}

/// The first case of the review: the folder and the file of a new session cannot be read anymore, and the watch lives on.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_new_session_in_a_folder_that_cannot_be_read_anymore_does_not_look_calm() {
    let claude = Claude::new();
    let new = Program::start();
    let mut watching = Watching::start(claude.source()).await;
    let waits = new.waits_for("new", "permission prompt").to_string();
    let file = Locked::create(claude.file(&new), &waits);
    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o000)).unwrap();
    watching.until_silent().await;

    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o700)).unwrap();
    drop(file);
    timeout(HEARTBEAT_EVERY, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(watching.all(), [("new".to_owned(), PERMISSION)].into());
}

/// The third case of the review. The session may have gone on since, and nobody could tell.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_session_that_waited_does_not_go_on_waiting_when_its_folder_cannot_be_read_anymore() {
    let claude = Claude::new();
    let program = Program::start();
    let waits = program.waits_for("one", "permission prompt").to_string();
    claude.write(&program, &waits);
    let mut watching = Watching::start(claude.source()).await;
    assert_eq!(watching.all()["one"], PERMISSION);
    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o000)).unwrap();
    watching.until_silent().await;
    assert_eq!(watching.all()["one"], UNKNOWN);

    fs::set_permissions(claude.sessions(), fs::Permissions::from_mode(0o700)).unwrap();
    timeout(HEARTBEAT_EVERY, watching.next()).await.unwrap();
    assert!(watching.is_live());
    assert_eq!(watching.all()["one"], PERMISSION);
}
