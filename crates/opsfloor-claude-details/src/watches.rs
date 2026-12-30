//! The folders that the system watches for us, and what it noticed.

use std::{
    collections::{BTreeMap, BTreeSet},
    io, mem,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use notify::{
    Config, ErrorKind, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};
use tokio::sync::Notify;

/// What the system noticed since it was last asked. Each file is in it once, however often it was written.
#[derive(Debug, Default)]
pub(crate) struct News {
    pub(crate) paths: BTreeSet<PathBuf>,
    /// Folders and files that are not there anymore, or not under that name.
    pub(crate) gone: BTreeSet<PathBuf>,
    /// Something was missed, so everything has to be read again.
    pub(crate) missed: bool,
}

/// Where the watcher's own thread puts its news.
#[derive(Debug, Default)]
pub(crate) struct Inbox {
    news: Mutex<News>,
    came: Notify,
}

impl Inbox {
    /// Waits until there is news.
    pub(crate) async fn came(&self) {
        self.came.notified().await;
    }

    pub(crate) fn take(&self) -> News {
        mem::take(&mut *self.news.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn put(&self, event: notify::Result<Event>) {
        let mut news = self.news.lock().unwrap_or_else(PoisonError::into_inner);
        match event {
            Ok(event) if event.need_rescan() => news.missed = true,
            Ok(event) => {
                if matches!(
                    event.kind,
                    EventKind::Remove(_)
                        | EventKind::Modify(ModifyKind::Name(RenameMode::From | RenameMode::Any))
                ) {
                    news.gone.extend(event.paths.iter().cloned());
                }
                news.paths.extend(event.paths);
            }
            Err(_why) => news.missed = true,
        }
        drop(news);
        self.came.notify_one();
    }
}

/// Asks the system for a watcher.
type Ask = Box<dyn FnMut() -> notify::Result<Box<dyn Watcher + Send>> + Send>;

/// The folders that are watched now.
pub(crate) struct Watches {
    ask: Ask,
    /// `None` while the system gives us none.
    watcher: Option<Box<dyn Watcher + Send>>,
    armed: BTreeMap<PathBuf, RecursiveMode>,
    /// Why something is not watched although it is there. Then only looking at everything shows what is new.
    trouble: Option<&'static str>,
}

impl Watches {
    pub(crate) fn new(inbox: Arc<Inbox>) -> Self {
        Self::by(Box::new(move || {
            // Without the reads: our own would call us again
            let config = Config::default().with_event_kinds(EventKindMask::CORE);
            let inbox = Arc::clone(&inbox);
            let watcher = RecommendedWatcher::new(move |event| inbox.put(event), config)?;
            Ok(Box::new(watcher))
        }))
    }

    /// Asks in another way for a watcher. A test says itself what would be noticed, and what the system refuses.
    pub(crate) fn by(ask: Ask) -> Self {
        Self {
            ask,
            watcher: None,
            armed: BTreeMap::new(),
            trouble: None,
        }
    }

    /// Whether some folder is not watched although it is there.
    pub(crate) const fn is_blind(&self) -> bool {
        self.trouble.is_some()
    }

    /// Watches these folders and no others, and tries again what the system refused before. Returns those that are watched from now
    /// on: what was written in them before was not noticed, so they have to be read.
    pub(crate) fn set(&mut self, wanted: &BTreeMap<PathBuf, RecursiveMode>) -> BTreeSet<PathBuf> {
        let over: Vec<PathBuf> = self
            .armed
            .iter()
            .filter(|(folder, mode)| wanted.get(*folder) != Some(mode))
            .map(|(folder, _)| folder.clone())
            .collect();
        for folder in over {
            self.forget(&folder);
        }
        let mut trouble = None;
        if self.watcher.is_none() {
            match (self.ask)() {
                Ok(watcher) => self.watcher = Some(watcher),
                Err(why) => trouble = Some(in_plain_words(&why)),
            }
        }
        let mut new = BTreeSet::new();
        if let Some(watcher) = &mut self.watcher {
            for (folder, mode) in wanted {
                if self.armed.contains_key(folder) {
                    continue;
                }
                match watcher.watch(folder, *mode) {
                    Ok(()) => {
                        self.armed.insert(folder.clone(), *mode);
                        new.insert(folder.clone());
                    }
                    Err(_why) if !folder.exists() => {}
                    Err(why) => trouble = Some(in_plain_words(&why)),
                }
            }
        }
        if self.trouble != trouble {
            if let Some(why) = trouble {
                tracing::warn!(
                    "{why}. Until that is over, changes in Claude Code's records are found only every 10 seconds"
                );
            } else {
                tracing::info!("The system watches all of Claude Code's records again");
            }
            self.trouble = trouble;
        }
        new
    }

    /// A folder is gone, or has another name now. One that comes under the old name is another folder.
    pub(crate) fn forget(&mut self, folder: &Path) {
        if self.armed.remove(folder).is_some()
            && let Some(watcher) = &mut self.watcher
        {
            // It fails when the system has let go of the folder already, and that is what we want
            drop(watcher.unwatch(folder));
        }
    }
}

/// Why the system refuses, in fixed words: its own can name a folder, and so what somebody works on.
fn in_plain_words(why: &notify::Error) -> &'static str {
    /// What Unix calls `EMFILE`. An `io::ErrorKind` has no name for it.
    const TOO_MANY_OPEN: i32 = 24;
    match &why.kind {
        ErrorKind::MaxFilesWatch => {
            "This user's programs watch as many folders as the system allows (on Linux: fs.inotify.max_user_watches)"
        }
        ErrorKind::Io(why) if cfg!(unix) && why.raw_os_error() == Some(TOO_MANY_OPEN) => {
            "This user's programs have as many watchers as the system allows (on Linux: fs.inotify.max_user_instances), or this \
             program has too many open files"
        }
        ErrorKind::Io(why) if why.kind() == io::ErrorKind::PermissionDenied => {
            "The system does not permit us to watch some folder of Claude Code's records"
        }
        _ => "The system does not watch some folder of Claude Code's records",
    }
}
