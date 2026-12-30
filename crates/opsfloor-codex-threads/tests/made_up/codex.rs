//! A Codex that is made up: its homes, its locks, and files of threads in which each line is one word and what belongs to it.

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use jiff::{Timestamp, tz::TimeZone};
use opsfloor_codex::{
    read::{Open, Prompt, Reader, Unreadable},
    thread::{Sort, Thread},
};
use opsfloor_codex_hook::{Kind, Note, Notes};
use opsfloor_codex_threads::CodexThreads;
use opsfloor_core::fake::laptop;
use tempfile::TempDir;
use uuid::Uuid;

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

pub(crate) fn made_up(file: &Path) -> Box<dyn Reader> {
    Box::new(MadeUp {
        file: file.to_path_buf(),
        over: Vec::new(),
    })
}

/// Now, as exact as a note says it.
pub(crate) fn now() -> Timestamp {
    Timestamp::from_millisecond(Timestamp::now().as_millisecond()).unwrap()
}

/// The ID of a new thread that was made at this time.
pub(crate) fn id_from(made_at: Timestamp) -> Uuid {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let time = u128::try_from(made_at.as_millisecond()).unwrap() << 80;
    let number = u128::from(LAST.fetch_add(1, Ordering::Relaxed));
    Uuid::from_u128(time | 0x7000_8000_0000_0000_0000 | number)
}

/// The homes of Codex and of the hook's notes, and the locks that this process holds.
pub(crate) struct Codex {
    pub(crate) folder: TempDir,
    pub(crate) locks: BTreeMap<Uuid, File>,
}

impl Codex {
    pub(crate) fn new() -> Self {
        let codex = Self {
            folder: tempfile::tempdir().unwrap(),
            locks: BTreeMap::new(),
        };
        fs::create_dir_all(codex.home().join("thread-writer-locks")).unwrap();
        codex
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.folder.path().join(".codex")
    }

    pub(crate) fn notes(&self) -> Notes {
        Notes::within(self.folder.path().join(".opsfloor").join("codex-hook"))
    }

    pub(crate) fn source(&self, open: Open) -> CodexThreads {
        CodexThreads::new(laptop(), self.home(), Some(self.notes()), open)
    }

    pub(crate) fn lock_file(&self, thread: Uuid) -> PathBuf {
        let folder = self.home().join("thread-writer-locks");
        folder.join(format!("{thread}.lock"))
    }

    pub(crate) fn open(&mut self, thread: Uuid) {
        self.locks.insert(thread, lock(&self.lock_file(thread)));
    }

    pub(crate) fn close(&mut self, thread: Uuid) {
        drop(self.locks.remove(&thread).unwrap());
        fs::remove_file(self.lock_file(thread)).unwrap();
    }

    /// The file of a thread that was made at this time.
    pub(crate) fn file(&self, thread: Uuid) -> PathBuf {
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

    pub(crate) fn write(&self, thread: Uuid, line: &str) {
        let file = self.file(thread);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(file)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }

    pub(crate) fn note(&self, kind: Kind, chat: Uuid, at: Timestamp) {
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

    pub(crate) fn name(&self, thread: Uuid, name: &str) {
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
    pub(crate) fn new_chat(&mut self) -> Uuid {
        let thread = id_from(now());
        self.open(thread);
        self.write(thread, &format!("{thread} chat"));
        self.write(thread, &format!("begin {} 1", now()));
        self.note(Kind::Turn, thread, now());
        thread
    }
}

pub(crate) fn lock(path: &Path) -> File {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    let file = options.open(path).unwrap();
    file.lock().unwrap();
    file
}
