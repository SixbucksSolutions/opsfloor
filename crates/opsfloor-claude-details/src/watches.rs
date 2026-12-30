//! The folders that the system watches for us, and what it noticed.

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use notify::{
    Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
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

/// The folders that are watched now.
#[derive(Debug)]
pub(crate) struct Watches {
    watcher: RecommendedWatcher,
    armed: BTreeMap<PathBuf, RecursiveMode>,
    /// Whether some folder cannot be watched although it is there. Then only looking at everything shows what is new.
    pub(crate) blind: bool,
}

impl Watches {
    /// # Errors
    ///
    /// When the system gives us no watcher at all.
    pub(crate) fn new(inbox: Arc<Inbox>) -> notify::Result<Self> {
        // Without the reads: our own would call us again
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        Ok(Self {
            watcher: RecommendedWatcher::new(move |event| inbox.put(event), config)?,
            armed: BTreeMap::new(),
            blind: false,
        })
    }

    /// Watches these folders and no others. Returns those that are watched from now on: what was written in them before was not
    /// noticed, so they have to be read.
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
        let was_blind = mem::take(&mut self.blind);
        let mut new = BTreeSet::new();
        for (folder, mode) in wanted {
            if self.armed.contains_key(folder) {
                continue;
            }
            match self.watcher.watch(folder, *mode) {
                Ok(()) => {
                    self.armed.insert(folder.clone(), *mode);
                    new.insert(folder.clone());
                }
                Err(_why) if !folder.exists() => {}
                Err(_why) => self.blind = true,
            }
        }
        if self.blind && !was_blind {
            // The reason can name a folder, and so what somebody works on
            tracing::warn!(
                "The system does not watch some folder of Claude Code's records, so changes are found only every 10 seconds"
            );
        }
        new
    }

    /// A folder is gone, or has another name now. One that comes under the old name is another folder.
    pub(crate) fn forget(&mut self, folder: &Path) {
        if self.armed.remove(folder).is_some() {
            // It fails when the system has let go of the folder already, and that is what we want
            drop(self.watcher.unwatch(folder));
        }
    }
}
