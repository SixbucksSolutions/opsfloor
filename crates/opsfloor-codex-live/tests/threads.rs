//! What the crate says of real locks, on every system.
//!
//! The locks are those of a stand-in for Codex. It is a process of its own, so it can be killed, and it does what `writer_lock.rs` in the
//! source of Codex 0.180.0 does, one step after the other.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{
    collections::BTreeMap,
    env,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use notify as _;
#[cfg(unix)]
use opsfloor_codex_live::LOOKS_EVERY;
use opsfloor_codex_live::{
    Ending, Held, LiveThreads, Missing, OpenThread, Report, Seen, look_once,
};
#[cfg(target_os = "linux")]
use rustix as _;
use tempfile::TempDir;
use thiserror as _;
use tokio::time::timeout;
use tracing as _;
use uuid::Uuid;

const FIRST: Uuid = Uuid::from_u128(0x01a2_c77b_6110_7532_8069_9fe6_9b83_20c8);
const SECOND: Uuid = Uuid::from_u128(0x01a2_c77b_6115_73e3_9c40_836d_1dbb_e7f9);

/// GitHub's Windows is slow. What is waited for comes much sooner.
const COMES_WITHIN: Duration = Duration::from_secs(30);

/// How often is looked while the stand-in opens threads all the time.
const LOOKS: u32 = 1000;

/// Tells the test that is started as a stand-in where Codex's home is.
const HOME: &str = "OPSFLOOR_STAND_IN_HOME";

/// What the stand-in's answers begin with. The test program that it runs in prints lines of its own.
const ANSWER: &str = "Stand-in: ";

fn folder(home: &Path) -> PathBuf {
    home.join("thread-writer-locks")
}

fn lock_file(home: &Path, thread: Uuid) -> PathBuf {
    folder(home).join(format!("{thread}.lock"))
}

fn open_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

/// Opens a thread as Codex does. `None` when somebody else has it, and Codex would refuse it.
fn acquire(home: &Path, thread: Uuid) -> io::Result<Option<File>> {
    fs::create_dir_all(folder(home))?;
    let coordination = open_file(&folder(home).join(".coordination.lock"))?;
    coordination.lock_shared()?;
    let file = open_file(&lock_file(home, thread))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(why)) => Err(why),
    }
}

/// Closes a thread as Codex does.
fn release(home: &Path, thread: Uuid, file: File) -> io::Result<()> {
    let coordination = open_file(&folder(home).join(".coordination.lock"))?;
    coordination.lock()?;
    drop(file);
    fs::remove_file(lock_file(home, thread))
}

/// Opens and closes two threads until the file `stop` is there, and at least 1000 times. The file of the second one always stays, as
/// after a kill. Gives how often that was, and how often it did not work.
fn churn(home: &Path) -> (u32, u32) {
    let (mut rounds, mut failed) = (0, 0);
    while rounds < LOOKS || !home.join("stop").exists() {
        rounds += 1;
        match acquire(home, FIRST) {
            Ok(Some(file)) => failed += u32::from(release(home, FIRST, file).is_err()),
            Ok(None) | Err(_) => failed += 1,
        }
        failed += u32::from(!matches!(acquire(home, SECOND), Ok(Some(_))));
    }
    (rounds, failed)
}

/// Not a test: [`StandIn::start`] runs it in a process of its own.
#[test]
#[ignore = "It is the stand-in for Codex, and other tests start it"]
fn stand_in() {
    let Some(home) = env::var_os(HOME).map(PathBuf::from) else {
        return;
    };
    let mut open = BTreeMap::new();
    for line in io::stdin().lines() {
        let line = line.unwrap();
        let (order, thread) = line.split_once(' ').unwrap();
        let thread: Uuid = thread.parse().unwrap();
        let answer = match order {
            "open" => match acquire(&home, thread).unwrap() {
                Some(file) => {
                    open.insert(thread, file);
                    "open".to_owned()
                }
                None => "refused".to_owned(),
            },
            "close" => {
                release(&home, thread, open.remove(&thread).unwrap()).unwrap();
                "closed".to_owned()
            }
            // Codex does that when another Codex is busy with the folder.
            "leave" => {
                drop(open.remove(&thread).unwrap());
                "closed".to_owned()
            }
            "churn" => {
                let (rounds, failed) = churn(&home);
                format!("{rounds} {failed}")
            }
            _ => panic!("There is no such order"),
        };
        writeln!(io::stdout(), "\n{ANSWER}{answer}").unwrap();
    }
}

struct StandIn {
    process: Child,
    orders: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl StandIn {
    fn start(home: &Path) -> Self {
        let mut process = Command::new(env::current_exe().unwrap())
            .args(["stand_in", "--exact", "--ignored", "--nocapture"])
            .env(HOME, home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            orders: process.stdin.take().unwrap(),
            answers: BufReader::new(process.stdout.take().unwrap()),
            process,
        }
    }

    fn order(&mut self, order: &str, thread: Uuid) {
        writeln!(self.orders, "{order} {thread}").unwrap();
    }

    fn answer(&mut self) -> String {
        loop {
            let mut line = String::new();
            assert_ne!(
                self.answers.read_line(&mut line).unwrap(),
                0,
                "It has ended"
            );
            if let Some(answer) = line.trim_end().strip_prefix(ANSWER) {
                return answer.to_owned();
            }
        }
    }

    fn ask(&mut self, order: &str, thread: Uuid) -> String {
        self.order(order, thread);
        self.answer()
    }

    fn open(&mut self, thread: Uuid) -> OpenThread {
        assert_eq!(self.ask("open", thread), "open");
        OpenThread {
            thread,
            process: cfg!(target_os = "linux").then_some(self.process.id()),
        }
    }

    fn kill(&mut self) {
        self.process.kill().unwrap();
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.process.kill().unwrap();
        self.process.wait().unwrap();
    }
}

/// The next report that says something new.
async fn next(threads: &mut LiveThreads) -> Report {
    loop {
        let report = timeout(COMES_WITHIN, threads.next()).await;
        match report.expect("A report comes") {
            Some(Report::Same) => {}
            Some(report) => return report,
            None => panic!("The watching broke"),
        }
    }
}

/// A home where Codex has been before.
fn home() -> TempDir {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder(home.path())).unwrap();
    home
}

#[tokio::test]
async fn a_thread_opens_and_closes() {
    let home = home();
    let mut codex = StandIn::start(home.path());
    let first = codex.open(FIRST);
    let mut threads = LiveThreads::watch(home.path());
    assert_eq!(next(&mut threads).await, Report::Snapshot(vec![first]));
    let second = codex.open(SECOND);
    assert_eq!(next(&mut threads).await, Report::Opened(second));
    for thread in [FIRST, SECOND] {
        assert_eq!(codex.ask("close", thread), "closed");
        let ending = Ending::LetGo;
        assert_eq!(next(&mut threads).await, Report::Closed { thread, ending });
    }
}

#[tokio::test]
async fn a_thread_whose_file_stays_is_closed_too_and_opens_again() {
    let home = home();
    let mut codex = StandIn::start(home.path());
    let mut threads = LiveThreads::watch(home.path());
    assert_eq!(next(&mut threads).await, Report::Snapshot(vec![]));
    for _ in 0..3 {
        let first = codex.open(FIRST);
        assert_eq!(next(&mut threads).await, Report::Opened(first));
        assert_eq!(codex.ask("leave", FIRST), "closed");
        let ending = if cfg!(windows) {
            Ending::Unknown
        } else {
            Ending::LetGo
        };
        let closed = Report::Closed {
            thread: FIRST,
            ending,
        };
        assert_eq!(next(&mut threads).await, closed);
        assert!(lock_file(home.path(), FIRST).exists());
    }
}

#[tokio::test]
async fn a_killed_program_closes_its_threads_and_another_one_opens_them_again() {
    let home = home();
    let mut codex = StandIn::start(home.path());
    let mut threads = LiveThreads::watch(home.path());
    assert_eq!(next(&mut threads).await, Report::Snapshot(vec![]));
    for thread in [FIRST, SECOND] {
        let opened = codex.open(thread);
        assert_eq!(next(&mut threads).await, Report::Opened(opened));
    }
    codex.kill();
    let ending = if cfg!(windows) {
        Ending::Unknown
    } else {
        Ending::ProgramEnded
    };
    let mut closed = Vec::new();
    for _ in 0..2 {
        match next(&mut threads).await {
            Report::Closed {
                thread,
                ending: how,
            } if how == ending => closed.push(thread),
            other => panic!("It said {other:?}"),
        }
    }
    closed.sort_unstable();
    assert_eq!(closed, [FIRST, SECOND]);
    assert!(lock_file(home.path(), FIRST).exists());
    let mut codex = StandIn::start(home.path());
    let first = codex.open(FIRST);
    assert_eq!(next(&mut threads).await, Report::Opened(first));
}

#[tokio::test]
async fn a_computer_without_codex_is_told_from_one_that_cannot_be_read() {
    let above = tempfile::tempdir().unwrap();
    let home = above.path().join(".codex");
    let mut threads = LiveThreads::watch(&home);
    assert_eq!(next(&mut threads).await, Report::Missing(Missing::Home));
    fs::create_dir_all(&home).unwrap();
    assert_eq!(next(&mut threads).await, Report::Missing(Missing::Locks));
    // Something is there that cannot be listed.
    fs::write(folder(&home), "").unwrap();
    let Report::CannotSee(why) = next(&mut threads).await else {
        panic!("It cannot see");
    };
    assert!(!why.to_string().contains("codex-live"), "{why}");
    fs::remove_file(folder(&home)).unwrap();
    assert_eq!(next(&mut threads).await, Report::Missing(Missing::Locks));
    let mut codex = StandIn::start(&home);
    let first = codex.open(FIRST);
    let mut told = next(&mut threads).await;
    if told == Report::Snapshot(vec![]) {
        // The folder came a moment before the thread did.
        told = next(&mut threads).await;
        assert_eq!(told, Report::Opened(first));
    } else {
        assert_eq!(told, Report::Snapshot(vec![first]));
    }
}

/// The system refuses the watch too then, and does so for a while longer. So the thread at the end is found by a look alone.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_may_not_be_read_is_silence_until_it_may() {
    use std::os::unix::fs::PermissionsExt as _;

    let home = home();
    let may = |mode| fs::set_permissions(folder(home.path()), fs::Permissions::from_mode(mode));
    let mut codex = StandIn::start(home.path());
    let first = codex.open(FIRST);
    may(0o000).unwrap();
    let mut threads = LiveThreads::watch(home.path());
    assert!(matches!(next(&mut threads).await, Report::CannotSee(_)));
    let more = timeout(2 * LOOKS_EVERY, threads.next()).await;
    assert!(more.is_err(), "It says {more:?} and sees nothing");
    may(0o700).unwrap();
    assert_eq!(next(&mut threads).await, Report::Snapshot(vec![first]));
    let second = codex.open(SECOND);
    assert_eq!(next(&mut threads).await, Report::Opened(second));
}

/// A program that lets nobody else at a file, as a virus scanner may for a moment.
#[cfg(windows)]
#[test]
fn a_file_that_another_program_keeps_to_itself_refuses_the_look() {
    use std::os::windows::fs::OpenOptionsExt as _;

    let home = home();
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(lock_file(home.path(), FIRST))
        .unwrap();
    look_once(home.path()).unwrap_err();
    drop(file);
    let free = Seen::Locks([(FIRST, Held::Nobody)].into());
    assert_eq!(look_once(home.path()), Ok(free));
}

/// Does `meanwhile` at least 1000 times while the stand-in opens and closes threads. Gives how often one could not be opened or closed.
fn failed_while(home: &Path, mut meanwhile: impl FnMut()) -> u32 {
    let mut codex = StandIn::start(home);
    // From here on, both files have been there.
    codex.open(FIRST);
    codex.open(SECOND);
    assert_eq!(codex.ask("close", FIRST), "closed");
    assert_eq!(codex.ask("leave", SECOND), "closed");
    codex.order("churn", FIRST);
    let (tell, told) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| tell.send(codex.answer()).unwrap());
        for _ in 0..LOOKS {
            meanwhile();
        }
        fs::write(home.join("stop"), "").unwrap();
        loop {
            match told.try_recv() {
                Ok(answer) => {
                    let (rounds, failed) = answer.split_once(' ').unwrap();
                    assert!(rounds.parse::<u32>().unwrap() >= LOOKS);
                    return failed.parse().unwrap();
                }
                Err(_not_yet) => meanwhile(),
            }
        }
    })
}

#[test]
fn codex_can_open_a_thread_at_any_moment_while_we_look() {
    let home = home();
    let mut held = 0;
    let failed = failed_while(home.path(), || {
        // On Windows, a file that is just being removed can refuse us. It MUST NOT be the other way around.
        if let Ok(Seen::Locks(locks)) = look_once(home.path()) {
            held += locks.values().filter(|held| **held != Held::Nobody).count();
        }
    });
    assert_eq!(failed, 0);
    assert_ne!(held, 0, "It looked while a lock was held");
}

/// Shows that the test above can fail: this one looks in the way that is forbidden.
#[test]
fn a_reader_that_takes_the_lock_would_get_in_the_way() {
    let home = home();
    let failed = failed_while(home.path(), || {
        for thread in [FIRST, SECOND] {
            if let Ok(file) = File::open(lock_file(home.path(), thread)) {
                // Closing the file lets go of the lock.
                let _is_free = file.try_lock_shared();
            }
        }
    });
    assert_ne!(failed, 0);
}
