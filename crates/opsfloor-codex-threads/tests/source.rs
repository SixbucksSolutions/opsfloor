//! The source with real files, real locks and the real clock, as the floor hears it.
//!
//! The threads' files are made up: each line is one word and what belongs to it, and [`MadeUp`] reads them. So nothing in here knows how Codex
//! writes, and nothing needs a Codex.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unwrap_in_result,
    clippy::indexing_slicing,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File, OpenOptions},
    io::{BufRead as _, BufReader, ErrorKind, Write as _, stdin},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
#[cfg(not(target_os = "linux"))]
use notify as _;
use opsfloor_codex::{
    read::{Open, Prompt, Reader, Unreadable},
    thread::{Sort, Thread},
};
use opsfloor_codex_hook::{Kind, Note, Notes};
use opsfloor_codex_live as _;
use opsfloor_codex_threads::{CodexThreads, READS_WITHIN};
use opsfloor_core::{
    agent::{Status, WaitingFor},
    fake::laptop,
    floor::{Floor, Now},
    source::{HEARTBEAT_EVERY, Report, Reporter, Source as _, SourceReport, reports},
};
use tempfile::TempDir;
use tokio::{
    sync::mpsc::Receiver,
    task::JoinHandle,
    time::{Instant, timeout, timeout_at},
};
use tracing as _;
use tracing_subscriber as _;
use uuid::Uuid;

/// GitHub's Windows is slow. What is waited for comes much sooner.
const COMES_WITHIN: Duration = Duration::from_secs(30);

/// Tells the test that is started as a stand-in for Codex which lock to hold.
const LOCK: &str = "OPSFLOOR_STAND_IN_LOCK";

const CALLS: (Status, Option<WaitingFor>) = (Status::Waiting, Some(WaitingFor::Permission));
const WORKS: (Status, Option<WaitingFor>) = (Status::Working, None);
const IDLE: (Status, Option<WaitingFor>) = (Status::Idle, None);
const UNKNOWN: (Status, Option<WaitingFor>) = (Status::Unknown, None);

type Does = (Status, Option<WaitingFor>);

/// Reads the made-up file of a thread from its beginning, each time.
struct MadeUp {
    file: PathBuf,
    over: Vec<Timestamp>,
}

impl Reader for MadeUp {
    fn read(&mut self) -> Result<Option<Thread>, Unreadable> {
        let text = fs::read_to_string(&self.file).map_err(|why| Unreadable(why.kind()))?;
        let whole = text.rsplit_once('\n').map_or("", |(whole, _)| whole);
        let mut thread = None;
        self.over.clear();
        for line in whole.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let Some(thread) = &mut thread else {
                let sort = match words[1] {
                    "chat" => Sort::Chat,
                    "subagent" => Sort::Subagent {
                        session: words[2].to_owned(),
                        parent: words[2].to_owned(),
                    },
                    "reviewer" => Sort::Reviewer {
                        of: words[2].to_owned(),
                    },
                    other => panic!("There is no {other}"),
                };
                thread = Some(Thread::new(words[0].to_owned(), sort));
                continue;
            };
            let at = words[1].parse().unwrap();
            match words[0] {
                "begin" => thread.begin_turn(words[2].to_owned(), at, true),
                "end" => thread.end_turn(words[2], at),
                "over" => self.over.push(at),
                other => panic!("There is no {other}"),
            }
        }
        Ok(thread)
    }

    fn is_over(&self, prompt: &Prompt) -> bool {
        self.over.contains(&prompt.asked_at)
    }
}

fn made_up(file: &Path) -> Box<dyn Reader> {
    Box::new(MadeUp {
        file: file.to_path_buf(),
        over: Vec::new(),
    })
}

/// Now, as exact as a note says it.
fn now() -> Timestamp {
    Timestamp::from_millisecond(Timestamp::now().as_millisecond()).unwrap()
}

/// The ID of a new thread that was made at this time.
fn id_from(made_at: Timestamp) -> Uuid {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let time = u128::try_from(made_at.as_millisecond()).unwrap() << 80;
    let number = u128::from(LAST.fetch_add(1, Ordering::Relaxed));
    Uuid::from_u128(time | 0x7000_8000_0000_0000_0000 | number)
}

/// The homes of Codex and of the hook's notes, and the locks that this process holds.
struct Codex {
    folder: TempDir,
    locks: BTreeMap<Uuid, File>,
}

impl Codex {
    fn new() -> Self {
        let codex = Self {
            folder: tempfile::tempdir().unwrap(),
            locks: BTreeMap::new(),
        };
        fs::create_dir_all(codex.home().join("thread-writer-locks")).unwrap();
        codex
    }

    fn home(&self) -> PathBuf {
        self.folder.path().join(".codex")
    }

    fn notes(&self) -> Notes {
        Notes::within(self.folder.path().join(".opsfloor").join("codex-hook"))
    }

    fn source(&self, open: Open) -> CodexThreads {
        CodexThreads::new(laptop(), self.home(), Some(self.notes()), open)
    }

    fn lock_file(&self, thread: Uuid) -> PathBuf {
        let folder = self.home().join("thread-writer-locks");
        folder.join(format!("{thread}.lock"))
    }

    fn open(&mut self, thread: Uuid) {
        self.locks.insert(thread, lock(&self.lock_file(thread)));
    }

    fn close(&mut self, thread: Uuid) {
        drop(self.locks.remove(&thread).unwrap());
        fs::remove_file(self.lock_file(thread)).unwrap();
    }

    /// The file of a thread that was made at this time.
    fn file(&self, thread: Uuid) -> PathBuf {
        let (seconds, nanoseconds) = thread.get_timestamp().unwrap().to_unix();
        let made_at = Timestamp::new(seconds.try_into().unwrap(), nanoseconds.try_into().unwrap());
        let made_at = made_at.unwrap().to_zoned_datetime(TimeZone::system());
        self.home()
            .join("sessions")
            .join(made_at.strftime("%Y").to_string())
            .join(made_at.strftime("%m").to_string())
            .join(made_at.strftime("%d").to_string())
            .join(format!(
                "rollout-{}-{thread}.jsonl",
                made_at.strftime("%Y-%m-%dT%H-%M-%S")
            ))
    }

    fn write(&self, thread: Uuid, line: &str) {
        let file = self.file(thread);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(file)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }

    fn note(&self, kind: Kind, chat: Uuid, at: Timestamp) {
        let note = Note {
            at,
            kind,
            chat,
            subagent: None,
            turn: None,
            process: 1,
        };
        self.notes().leave(&note).unwrap();
    }

    fn name(&self, thread: Uuid, name: &str) {
        let index = self.home().join("session_index.jsonl");
        let line = format!(
            r#"{{"id":"{thread}","thread_name":"{name}","updated_at":"2026-12-30T10:00:00Z"}}"#
        );
        let before = fs::read_to_string(&index).unwrap_or_default();
        // Codex puts another file in its place at times.
        let new = self.home().join("session_index.new");
        fs::write(&new, format!("{before}{line}\n")).unwrap();
        fs::rename(new, index).unwrap();
    }

    /// Opens a new chat in which somebody has just started a turn, and the hook spoke.
    fn new_chat(&mut self) -> Uuid {
        let thread = id_from(now());
        self.open(thread);
        self.write(thread, &format!("{thread} chat"));
        self.write(thread, &format!("begin {} 1", now()));
        self.note(Kind::Turn, thread, now());
        thread
    }
}

fn lock(path: &Path) -> File {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    let file = options.open(path).unwrap();
    file.lock().unwrap();
    file
}

/// Another program that has a thread open. It is killed when the test is done with it.
struct Program(Child);

impl Program {
    /// This very test program, which runs [`stand_in`] alone. It has the lock when this is back.
    fn start(lock_file: &Path) -> Self {
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "stand_in", "--ignored", "--nocapture"])
            .env(LOCK, lock_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(lines.any(|line| line.unwrap().ends_with("Holds it")));
        Self(child)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

/// Not a test: [`Program::start`] runs it in a process of its own.
#[test]
#[ignore = "It is the stand-in for Codex, and other tests start it"]
fn stand_in() {
    let Some(file) = env::var_os(LOCK) else {
        return;
    };
    let lock = lock(Path::new(&file));
    println!("Holds it");
    let mut line = String::new();
    stdin().read_line(&mut line).unwrap();
    drop(lock);
}

type Outcome = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// The source at work, and the floor that hears it.
struct Watching {
    floor: Floor,
    incoming: Receiver<SourceReport>,
    running: JoinHandle<Outcome>,
    snapshots: usize,
    heartbeats: usize,
}

impl Watching {
    fn begin(source: CodexThreads) -> Self {
        let mut floor = Floor::new();
        floor.add_source(source.info(), Now::read());
        let (sender, incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        Self {
            floor,
            incoming,
            running: tokio::spawn(Box::new(source).run(reporter)),
            snapshots: 0,
            heartbeats: 0,
        }
    }

    /// Starts it, and waits for its first report.
    async fn start(source: CodexThreads) -> Self {
        let mut watching = Self::begin(source);
        let first = timeout(COMES_WITHIN, watching.next()).await;
        first.expect("A first report comes");
        assert_eq!(watching.snapshots, 1, "The first report is a snapshot");
        watching
    }

    async fn next(&mut self) {
        let report = self.incoming.recv().await.expect("The source goes on");
        self.snapshots += usize::from(matches!(report.report, Report::Snapshot(_)));
        self.heartbeats += usize::from(matches!(report.report, Report::Heartbeat));
        self.floor.take(report, Now::read()).unwrap();
    }

    fn all(&self) -> BTreeMap<String, Does> {
        let agents = self.floor.agents().into_iter();
        agents
            .map(|agent| (agent.lab_id, (agent.status, agent.waiting_for)))
            .collect()
    }

    fn title(&self, thread: Uuid) -> Option<String> {
        let mut agents = self.floor.agents().into_iter();
        let id = thread.to_string();
        agents.find(|agent| agent.lab_id == id).unwrap().title
    }

    /// Waits until exactly these agents are there and do this.
    async fn until(&mut self, expected: &[(Uuid, Does)]) {
        let expected = expected
            .iter()
            .map(|(thread, does)| (thread.to_string(), *does))
            .collect();
        self.wait(|watching| watching.all() == expected).await;
    }

    async fn wait(&mut self, is_it: impl Fn(&Self) -> bool) {
        let end = Instant::now() + COMES_WITHIN;
        while !is_it(self) {
            let news = timeout_at(end, self.next()).await;
            assert!(news.is_ok(), "It stays at {:?}", self.all());
        }
    }
}

#[tokio::test]
async fn a_chat_from_its_first_moment_to_its_end() {
    let folder = tempfile::tempdir().unwrap();
    let mut codex = Codex {
        folder,
        locks: BTreeMap::new(),
    };
    // Nobody has ever used Codex here, and that is no silence.
    let mut watching = Watching::start(codex.source(Box::new(made_up))).await;
    assert!(watching.all().is_empty());

    fs::create_dir_all(codex.home().join("thread-writer-locks")).unwrap();
    let chat = codex.new_chat();
    watching.until(&[(chat, WORKS)]).await;
    let asked_at = now();
    codex.note(Kind::Asks, chat, asked_at);
    watching.until(&[(chat, CALLS)]).await;
    assert!(now().duration_since(asked_at) >= SignedDuration::from_secs(1));
    codex.write(chat, &format!("over {asked_at}"));
    watching.until(&[(chat, WORKS)]).await;

    codex.name(chat, "First");
    watching
        .wait(|watching| watching.title(chat).as_deref() == Some("First"))
        .await;
    codex.name(chat, "Second");
    watching
        .wait(|watching| watching.title(chat).as_deref() == Some("Second"))
        .await;

    let subagent = id_from(now());
    codex.open(subagent);
    codex.write(subagent, &format!("{subagent} subagent {chat}"));
    codex.write(subagent, &format!("begin {} 1", now()));
    watching.until(&[(chat, WORKS), (subagent, WORKS)]).await;
    codex.write(subagent, &format!("end {} 1", now()));
    codex.write(chat, &format!("end {} 1", now()));
    watching.until(&[(chat, IDLE)]).await;
    codex.close(subagent);
    codex.close(chat);
    watching.until(&[]).await;
    assert_eq!(watching.snapshots, 1, "Nothing of that was silence");

    drop(watching.incoming);
    let ended = timeout(COMES_WITHIN, watching.running).await;
    assert!(ended.unwrap().unwrap().is_ok(), "It ends with the floor");
}

#[tokio::test]
async fn a_kill_while_a_prompt_waits_and_a_new_opening() {
    let codex = Codex::new();
    let long_ago = now() - SignedDuration::from_secs(10);
    let chat = id_from(long_ago);
    let program = Program::start(&codex.lock_file(chat));
    codex.write(chat, &format!("{chat} chat"));
    // A program cannot have begun a turn before it was there itself.
    let turn = if cfg!(target_os = "linux") {
        now()
    } else {
        long_ago
    };
    codex.write(chat, &format!("begin {turn} 1"));
    codex.note(Kind::Asks, chat, now());

    // OpsFloor starts in the middle of it.
    let mut watching = Watching::start(codex.source(Box::new(made_up))).await;
    watching.until(&[(chat, CALLS)]).await;
    drop(program);
    watching.until(&[]).await;
    let _program = Program::start(&codex.lock_file(chat));
    watching.until(&[(chat, IDLE)]).await;

    // Another OpsFloor knows nothing of the kill. On Windows nobody tells it who has the chat open, and how old that program is.
    if cfg!(target_os = "linux") {
        let watching = Watching::start(codex.source(Box::new(made_up))).await;
        assert_eq!(watching.all(), BTreeMap::from([(chat.to_string(), IDLE)]));
    }
}

/// Waits for somebody who never lets it go on, in the file that it is told to.
struct Hangs {
    until: mpsc::Receiver<()>,
}

impl Reader for Hangs {
    fn read(&mut self) -> Result<Option<Thread>, Unreadable> {
        let _ended = self.until.recv();
        Err(Unreadable(ErrorKind::TimedOut))
    }

    fn is_over(&self, _prompt: &Prompt) -> bool {
        false
    }
}

#[tokio::test]
async fn a_disk_that_does_not_answer_holds_up_nothing_else() {
    let mut codex = Codex::new();
    let stuck = codex.new_chat();
    let chat = codex.new_chat();
    let (_let_go, until) = mpsc::channel();
    let hangs = Mutex::new(Some(Hangs { until }));
    let its_file = codex.file(stuck);
    let open = move |file: &Path| -> Box<dyn Reader> {
        if file == its_file
            && let Some(hangs) = hangs.lock().unwrap().take()
        {
            return Box::new(hangs);
        }
        made_up(file)
    };
    let began = Instant::now();
    let mut watching = Watching::start(codex.source(Box::new(open))).await;
    assert!(began.elapsed() >= READS_WITHIN, "It waited for the disk");
    watching.until(&[(stuck, UNKNOWN), (chat, WORKS)]).await;
    codex.note(Kind::Asks, chat, now());
    watching.until(&[(stuck, UNKNOWN), (chat, CALLS)]).await;
    let another = codex.new_chat();
    watching
        .until(&[(stuck, UNKNOWN), (chat, CALLS), (another, WORKS)])
        .await;
    let before = watching.heartbeats;
    let heartbeat = watching.wait(|watching| watching.heartbeats > before);
    timeout(HEARTBEAT_EVERY, heartbeat).await.unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_cannot_be_read_is_silence_and_not_calm() {
    let mut codex = Codex::new();
    let chat = codex.new_chat();
    let mut watching = Watching::start(codex.source(Box::new(made_up))).await;
    watching.until(&[(chat, WORKS)]).await;
    let sessions = codex.home().join("sessions");
    let allow = |mode| fs::set_permissions(&sessions, fs::Permissions::from_mode(mode)).unwrap();

    allow(0o000);
    // It looks at everything every 10 seconds, and a heartbeat would come in that time.
    let silent = async { while timeout(HEARTBEAT_EVERY, watching.next()).await.is_ok() {} };
    timeout(COMES_WITHIN, silent).await.unwrap();
    let before = watching.snapshots;
    codex.note(Kind::Asks, chat, now());
    allow(0o700);
    watching.until(&[(chat, CALLS)]).await;
    assert_eq!(watching.snapshots, before + 1, "It tells everything again");
}

#[tokio::test]
async fn threads_that_are_taken_away_and_come_back() {
    let mut codex = Codex::new();
    let chat = codex.new_chat();
    let mut watching = Watching::start(codex.source(Box::new(made_up))).await;
    watching.until(&[(chat, WORKS)]).await;
    let (sessions, away) = (codex.home().join("sessions"), codex.home().join("away"));
    // Windows does not let a folder be moved in which somebody watches or reads.
    match fs::rename(&sessions, &away) {
        Err(_) if cfg!(windows) => return,
        moved => moved.unwrap(),
    }
    watching.until(&[]).await;
    fs::rename(&away, &sessions).unwrap();
    watching.until(&[(chat, WORKS)]).await;
    codex.write(chat, &format!("end {} 1", now()));
    watching.until(&[(chat, IDLE)]).await;
}

/// It opens the file of the open chat, that of its reviewer and the one with the names, and nothing else. It changes nothing.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn it_opens_only_what_it_needs_and_writes_nothing() {
    use std::{collections::BTreeSet, sync::Arc};

    use notify::{
        Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
        event::AccessKind,
    };

    let mut codex = Codex::new();
    let auth = codex.home().join("auth.json");
    fs::write(&auth, "A secret").unwrap();
    for other in ["config.toml", "history.jsonl", "state_5.sqlite"] {
        fs::write(codex.home().join(other), "").unwrap();
    }
    // Threads that nobody has open: from long ago, and from this very day.
    for hours in [0, 1, 24 * 40] {
        let old = id_from(now() - SignedDuration::from_hours(hours));
        codex.write(old, &format!("{old} chat"));
    }
    let chat = codex.new_chat();
    codex.name(chat, "A name");
    let asked_at = now();
    codex.note(Kind::Asks, chat, asked_at);
    let reviewer = id_from(now());
    codex.open(reviewer);
    codex.write(reviewer, &format!("{reviewer} reviewer {chat}"));
    codex.write(reviewer, &format!("begin {asked_at} 1"));

    let (opened, changed) = (Arc::<Mutex<BTreeSet<PathBuf>>>::default(), Arc::default());
    let (put_opened, put_changed) = (Arc::clone(&opened), Arc::clone(&changed));
    let put = move |event: notify::Result<Event>| {
        let event = event.unwrap();
        let set: &Mutex<BTreeSet<PathBuf>> = match event.kind {
            EventKind::Access(AccessKind::Open(_)) => &put_opened,
            EventKind::Access(_) => return,
            _ => &put_changed,
        };
        let files = event.paths.into_iter().filter(|path| !path.is_dir());
        set.lock().unwrap().extend(files);
    };
    let all = EventKindMask::CORE | EventKindMask::ACCESS_OPEN;
    let config = Config::default().with_event_kinds(all);
    let mut watcher = RecommendedWatcher::new(put, config).unwrap();
    watcher
        .watch(codex.folder.path(), RecursiveMode::Recursive)
        .unwrap();

    let mut watching = Watching::start(codex.source(Box::new(made_up))).await;
    // By the first heartbeat it has looked at everything twice, and the prompt's second is over.
    watching.wait(|watching| watching.heartbeats > 0).await;
    assert_eq!(watching.all(), BTreeMap::from([(chat.to_string(), WORKS)]));
    assert_eq!(watching.title(chat).as_deref(), Some("A name"));

    // This is how a file shows that somebody opens.
    fs::read(&auth).unwrap();
    let end = Instant::now() + COMES_WITHIN;
    while !opened.lock().unwrap().contains(&auth) {
        assert!(Instant::now() < end, "Nobody would notice who opens it");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let mine = [
        auth,
        codex.home().join("session_index.jsonl"),
        codex.file(chat),
        codex.file(reviewer),
    ];
    assert_eq!(*opened.lock().unwrap(), BTreeSet::from(mine));
    assert_eq!(*changed.lock().unwrap(), BTreeSet::new());
}
