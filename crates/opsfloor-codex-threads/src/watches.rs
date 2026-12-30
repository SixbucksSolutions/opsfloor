//! What the system notices for us: a thread's file that grows, a new one, a new note of the hook, a new name.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, io, mem,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use notify::{
    Config, ErrorKind, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher,
    event::ModifyKind,
};
use tokio::sync::Notify;

use crate::files::{self, Name};

/// What the system noticed since it was last asked.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each one is news of its own, and any of them can come together"
)]
pub(crate) struct News {
    /// Files of threads that came, went or were written. Each is in here once, however often that was.
    pub(crate) files: BTreeSet<PathBuf>,
    /// A note of the hook came or went.
    pub(crate) notes: bool,
    /// The file with the names was written.
    pub(crate) names: bool,
    /// A folder came or went that says where the rest is.
    pub(crate) folders: bool,
    /// Something was missed, so nothing that is watched can be trusted.
    pub(crate) missed: bool,
}

/// Knows which files and folders matter.
#[derive(Clone, Debug)]
pub(crate) struct Judge {
    sessions: PathBuf,
    index: PathBuf,
    notes: Option<PathBuf>,
}

impl Judge {
    pub(crate) fn new(home: &Path, notes: Option<&Path>) -> Self {
        Self {
            sessions: files::sessions(home),
            index: files::index(home),
            notes: notes.map(Path::to_path_buf),
        }
    }

    fn take(&self, event: notify::Result<Event>, news: &mut News) {
        let Ok(event) = event else {
            news.missed = true;
            return;
        };
        news.missed |= event.need_rescan();
        // Windows also says of a folder that it was changed, whenever something in it is.
        let comes_or_goes = matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        for path in event.paths {
            let notes = self.notes.as_deref();
            if path == self.index {
                news.names = true;
            } else if Name::of(&path).is_some() {
                news.files.insert(path);
            } else if comes_or_goes {
                if notes.is_some() && path.parent() == notes {
                    news.notes = true;
                } else if path.starts_with(&self.sessions)
                    || self.sessions.starts_with(&path)
                    || notes.is_some_and(|notes| notes.starts_with(&path))
                {
                    news.folders = true;
                }
            }
        }
    }
}

/// Where the watcher's own thread puts its news.
#[derive(Debug)]
pub(crate) struct Inbox {
    judge: Judge,
    news: Mutex<News>,
    came: Notify,
}

impl Inbox {
    pub(crate) fn new(judge: Judge) -> Self {
        Self {
            judge,
            news: Mutex::default(),
            came: Notify::new(),
        }
    }

    /// Waits until there is news.
    pub(crate) async fn came(&self) {
        self.came.notified().await;
    }

    pub(crate) fn take(&self) -> News {
        mem::take(&mut *self.news.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn put(&self, event: notify::Result<Event>) {
        let mut news = self.news.lock().unwrap_or_else(PoisonError::into_inner);
        self.judge.take(event, &mut news);
        let is_new = *news != News::default();
        drop(news);
        if is_new {
            self.came.notify_one();
        }
    }
}

/// Asks the system for a watcher.
type Ask = Box<dyn FnMut() -> notify::Result<Box<dyn Watcher + Send>> + Send>;

/// Its device and its number there, which another folder at the same path does not share. `None` where Rust's library does not know them, as on
/// Windows.
type Identity = Option<(u64, u64)>;

/// The folders that are watched now.
pub(crate) struct Watches {
    ask: Ask,
    /// `None` until something is to be watched, and while the system gives us none.
    watcher: Option<Box<dyn Watcher + Send>>,
    armed: BTreeMap<PathBuf, Identity>,
    /// The folder that is watched with all below it, on Windows alone. A folder that is watched there keeps those above it from being moved, and each
    /// takes a buffer.
    whole: PathBuf,
}

impl fmt::Debug for Watches {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watches")
            .field("armed", &self.armed)
            .finish_non_exhaustive()
    }
}

impl Watches {
    pub(crate) fn new(home: &Path, inbox: Arc<Inbox>) -> Self {
        Self::by(
            home,
            Box::new(move || {
                // Without the reads: our own would call us again.
                let config = Config::default().with_event_kinds(
                    EventKindMask::CREATE
                        | EventKindMask::REMOVE
                        | EventKindMask::MODIFY_DATA
                        | EventKindMask::MODIFY_NAME,
                );
                let inbox = Arc::clone(&inbox);
                let watcher = RecommendedWatcher::new(move |event| inbox.put(event), config)?;
                Ok(Box::new(watcher))
            }),
        )
    }

    /// Asks in another way for a watcher. A test says itself what the system refuses.
    pub(crate) fn by(home: &Path, ask: Ask) -> Self {
        Self {
            ask,
            watcher: None,
            armed: BTreeMap::new(),
            whole: files::sessions(home),
        }
    }

    /// Watches these folders and no others. While one is not there, the closest one above it is watched. Whoever wants to know what is in them MUST
    /// look after this: what changed before is not reported.
    ///
    /// Gives each folder that the system refuses to watch, and why.
    pub(crate) fn set(&mut self, folders: &BTreeSet<PathBuf>) -> BTreeMap<PathBuf, String> {
        /// Folders can come and go while they are looked at, and not for ever.
        const TRIES: usize = 8;
        let mut refused = BTreeMap::new();
        for _try in 0..TRIES {
            let wanted = self.places(folders);
            refused = self.arm(&wanted);
            if self.places(folders) == wanted {
                break;
            }
        }
        // It is asked for by the folder that somebody wants, and not by the one above it.
        folders
            .iter()
            .filter_map(|folder| {
                let why = refused.get(&self.place(folder))?;
                Some((folder.clone(), why.clone()))
            })
            .collect()
    }

    /// Any watch may have died unnoticed, so the next [`Self::set`] begins with none.
    pub(crate) fn forget(&mut self) {
        self.watcher = None;
        self.armed.clear();
    }

    fn arm(&mut self, wanted: &BTreeMap<PathBuf, Identity>) -> BTreeMap<PathBuf, String> {
        let over: Vec<PathBuf> = self
            .armed
            .extract_if(.., |folder, identity| {
                wanted.get(folder) != Some(&*identity)
            })
            .map(|(folder, _)| folder)
            .collect();
        if let Some(watcher) = &mut self.watcher {
            for folder in over {
                // It fails when the system has let go of the folder already, and that is what we want.
                drop(watcher.unwatch(&folder));
            }
        }
        let watcher = match &mut self.watcher {
            Some(watcher) => watcher,
            none => match (self.ask)() {
                Ok(watcher) => none.insert(watcher),
                Err(why) => {
                    let why = in_plain_words(&why);
                    return wanted
                        .keys()
                        .map(|folder| (folder.clone(), why.clone()))
                        .collect();
                }
            },
        };
        let mut refused = BTreeMap::new();
        for (folder, identity) in wanted {
            if self.armed.contains_key(folder) {
                continue;
            }
            let mode = if cfg!(windows) && *folder == self.whole {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            match watcher.watch(folder, mode) {
                Ok(()) => {
                    self.armed.insert(folder.clone(), *identity);
                }
                Err(why) => {
                    refused.insert(folder.clone(), in_plain_words(&why));
                }
            }
        }
        refused
    }

    fn places(&self, folders: &BTreeSet<PathBuf>) -> BTreeMap<PathBuf, Identity> {
        folders
            .iter()
            .map(|folder| {
                let place = self.place(folder);
                let identity = identity(&place);
                (place, identity)
            })
            .collect()
    }

    /// The folder to watch for this one.
    fn place(&self, folder: &Path) -> PathBuf {
        let folder = if cfg!(windows) && folder.starts_with(&self.whole) {
            &self.whole
        } else {
            folder
        };
        folder
            .ancestors()
            .find(|place| place.is_dir())
            .unwrap_or(folder)
            .to_path_buf()
    }
}

#[cfg(unix)]
fn identity(folder: &Path) -> Identity {
    use std::os::unix::fs::MetadataExt as _;

    let metadata = folder.metadata().ok()?;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
const fn identity(_folder: &Path) -> Identity {
    None
}

/// Why the system refuses. Its own words can name a folder, and so what somebody works on, so only its number for the reason and what that stands
/// for are taken over.
fn in_plain_words(why: &notify::Error) -> String {
    match &why.kind {
        ErrorKind::MaxFilesWatch => {
            "The programs of this user watch as many folders as the system allows (on Linux: fs.inotify.max_user_watches)".to_owned()
        }
        ErrorKind::Io(why) => format!("The system does not watch a folder: {}", reason(why)),
        _ => "The system does not watch a folder, and gives no reason that we know".to_owned(),
    }
}

/// What the system says, with no path in it.
pub(crate) fn reason(why: &io::Error) -> String {
    why.raw_os_error()
        .map_or_else(|| why.kind().to_string(), |_number| why.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use notify::event::{CreateKind, Flag, RemoveKind, RenameMode};

    use super::*;

    const THREAD: &str = "rollout-2026-12-30T10-15-07-01a2c784-ed07-7062-a432-ff4a3f57b8b4.jsonl";
    const CREATED: EventKind = EventKind::Create(CreateKind::Any);
    const WRITTEN: EventKind = EventKind::Modify(ModifyKind::Any);

    fn told(event: notify::Result<Event>) -> News {
        let judge = Judge::new(
            Path::new("/home/.codex"),
            Some(Path::new("/home/.opsfloor/codex-hook")),
        );
        let mut news = News::default();
        judge.take(event, &mut news);
        news
    }

    fn news_of(kind: EventKind, path: &str) -> News {
        told(Ok(Event::new(kind).add_path(path.into())))
    }

    #[test]
    fn each_file_is_news_of_its_own_kind() {
        let file = format!("/home/.codex/sessions/2026/12/30/{THREAD}");
        for kind in [CREATED, WRITTEN, EventKind::Remove(RemoveKind::File)] {
            let files = BTreeSet::from([PathBuf::from(&file)]);
            let expected = News {
                files,
                ..News::default()
            };
            assert_eq!(news_of(kind, &file), expected, "{kind:?}");
        }
        let names = News {
            names: true,
            ..News::default()
        };
        assert_eq!(news_of(WRITTEN, "/home/.codex/session_index.jsonl"), names);
        let notes = News {
            notes: true,
            ..News::default()
        };
        assert_eq!(news_of(CREATED, "/home/.opsfloor/codex-hook/1.note"), notes);
    }

    #[test]
    fn a_folder_on_the_way_matters_when_it_comes_or_goes_and_nothing_else_does() {
        for path in [
            "/home/.codex",
            "/home/.codex/sessions",
            "/home/.codex/sessions/2027",
            "/home/.codex/sessions/2027/01/02",
            "/home/.opsfloor",
            "/home/.opsfloor/codex-hook",
        ] {
            for kind in [
                CREATED,
                EventKind::Remove(RemoveKind::Any),
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
            ] {
                assert!(news_of(kind, path).folders, "{path} {kind:?}");
            }
            assert_eq!(news_of(WRITTEN, path), News::default(), "{path}");
        }
        for path in [
            "/home/.codex/auth.json",
            "/home/.codex/state_5.sqlite-wal",
            "/home/notes",
        ] {
            assert_eq!(news_of(CREATED, path), News::default(), "{path}");
        }
    }

    #[test]
    fn lost_events_and_a_broken_watch_are_not_passed_over() {
        let lost = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert!(told(Ok(lost)).missed);
        assert!(told(Err(notify::Error::generic("Made up"))).missed);
    }

    #[test]
    fn why_the_system_refuses_is_said_without_a_path() {
        for why in [
            notify::Error::generic("/home/somebody").add_path("/home/somebody".into()),
            notify::Error::io(io::Error::other("/home/somebody")),
            notify::Error::io(io::Error::from_raw_os_error(5)).add_path("/home/somebody".into()),
        ] {
            assert!(!in_plain_words(&why).contains("somebody"), "{why}");
        }
    }

    /// The day's folder is not there, and comes. Then another one takes its place.
    #[tokio::test]
    async fn a_folder_that_comes_later_is_watched_from_then_on() {
        let home = tempfile::tempdir().unwrap();
        let day = home.path().join("sessions/2026/12/30");
        let inbox = Arc::new(Inbox::new(Judge::new(home.path(), None)));
        let mut watches = Watches::new(home.path(), Arc::clone(&inbox));
        let folders = BTreeSet::from([day.clone()]);
        assert!(watches.set(&folders).is_empty());
        let until = async |is_it: fn(&News) -> bool| {
            let mut all = News::default();
            while !is_it(&all) {
                inbox.came().await;
                all = inbox.take();
            }
        };
        for _time in 0..2 {
            fs::create_dir_all(&day).unwrap();
            until(|news| news.folders).await;
            assert!(watches.set(&folders).is_empty());
            fs::write(day.join(THREAD), "").unwrap();
            until(|news| !news.files.is_empty()).await;
            fs::remove_dir_all(home.path().join("sessions")).unwrap();
            assert!(watches.set(&folders).is_empty());
        }
    }

    #[test]
    fn a_refusal_names_the_folder_that_was_asked_for() {
        let home = tempfile::tempdir().unwrap();
        let mut watches = Watches::by(
            home.path(),
            Box::new(|| Err(notify::Error::new(ErrorKind::MaxFilesWatch))),
        );
        let day = home.path().join("sessions/2026/12/30");
        let refused = watches.set(&BTreeSet::from([day.clone()]));
        assert_eq!(refused.into_keys().collect::<Vec<_>>(), [day]);
    }
}
