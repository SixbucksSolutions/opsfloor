//! Hears from the system when a lock's file is made, opened, closed or removed.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use notify::{
    Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
    event::ModifyKind,
};
use tokio::{sync::mpsc, time::Instant};
use tracing::{debug, trace, warn};

use crate::{CannotSee, look::thread_of};

/// How soon a watch that the system refused is tried again.
const TRIES_EVERY: Duration = Duration::from_secs(15);

/// A watch on the folder with the locks. While that is not there, it is on the closest folder above it.
#[derive(Debug)]
pub(crate) struct Watch {
    folder: PathBuf,
    active: Option<Active>,
    refused_at: Option<Instant>,
}

#[derive(Debug)]
struct Active {
    place: Place,
    /// Holds one notice at the most: each only says that it is time to look.
    notices: mpsc::Receiver<()>,
    /// It watches until it is dropped.
    _watcher: RecommendedWatcher,
}

impl Watch {
    pub(crate) const fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            active: None,
            refused_at: None,
        }
    }

    /// Watches what there is to watch now. A look MUST come after this: what changed before is not reported.
    pub(crate) fn renew(&mut self, now: Instant) {
        let place = Place::now(&self.folder);
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.place == place)
            || self
                .refused_at
                .is_some_and(|at| now.duration_since(at) < TRIES_EVERY)
        {
            return;
        }
        // The system may need back what the old one took.
        self.active = None;
        match Active::start(|| Place::now(&self.folder), &self.folder) {
            Ok(active) => {
                if self.refused_at.take().is_some() {
                    debug!("The system reports changes of the folder with Codex's locks again");
                }
                self.active = Some(active);
            }
            Err(why) => {
                if self.refused_at.replace(now).is_none() {
                    warn!(%why, "Codex's threads are looked at each second meanwhile");
                }
            }
        }
    }

    /// Whether the system reports changes.
    pub(crate) const fn hears(&self) -> bool {
        self.active.is_some()
    }

    /// Waits until something changes.
    pub(crate) async fn changes(&mut self) {
        let told = match &mut self.active {
            Some(active) => active.notices.recv().await,
            None => std::future::pending().await,
        };
        if told.is_none() {
            // Its thread has ended. A new one is made before the next look.
            self.active = None;
        }
    }
}

impl Active {
    /// `now` says what there is to watch. It is asked again after the watch has begun: what changed before that is not reported.
    fn start(mut now: impl FnMut() -> Place, folder: &Path) -> Result<Self, CannotSee> {
        let mut place = now();
        loop {
            let active = Self::on(place, folder)?;
            place = now();
            if active.place == place {
                return Ok(active);
            }
        }
    }

    fn on(place: Place, folder: &Path) -> Result<Self, CannotSee> {
        let (tell, notices) = mpsc::channel(1);
        let judge = Judge {
            folder: folder.to_path_buf(),
            next: place.next.clone(),
        };
        let config = Config::default().with_event_kinds(
            EventKindMask::CREATE
                | EventKindMask::REMOVE
                | EventKindMask::MODIFY_NAME
                | EventKindMask::ACCESS_OPEN
                | EventKindMask::ACCESS_CLOSE,
        );
        let mut watcher = RecommendedWatcher::new(
            move |event| {
                // When it is full, a look is due already. When nobody listens, a newer watch took over.
                if judge.matters(&event) && tell.try_send(()).is_err() {
                    trace!("A change of Codex's locks brings no look of its own");
                }
            },
            config,
        )?;
        watcher.watch(&place.path, RecursiveMode::NonRecursive)?;
        Ok(Self {
            place,
            notices,
            _watcher: watcher,
        })
    }
}

/// The folder that is watched.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Place {
    path: PathBuf,
    /// Its device and its number there, which another folder at the same path does not share. `None` where Rust's library does not
    /// know them, as on Windows. The look of each second finds out there.
    identity: Option<(u64, u64)>,
    /// The folder with the locks, or the one on the way to it that is not there.
    next: PathBuf,
}

impl Place {
    fn now(folder: &Path) -> Self {
        let mut next = folder;
        let mut path = folder;
        for place in folder.ancestors() {
            path = place;
            if place.is_dir() {
                break;
            }
            next = place;
        }
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt as _;

            let metadata = path.metadata().ok();
            metadata.map(|metadata| (metadata.dev(), metadata.ino()))
        };
        #[cfg(not(unix))]
        let identity = None;
        Self {
            path: path.to_path_buf(),
            identity,
            next: next.to_path_buf(),
        }
    }
}

/// Knows which events matter.
#[derive(Debug)]
struct Judge {
    folder: PathBuf,
    next: PathBuf,
}

impl Judge {
    fn matters(&self, event: &notify::Result<Event>) -> bool {
        let Ok(event) = event else {
            return true;
        };
        // The look itself opens the folder, which is reported too. That MUST NOT bring about the next look.
        let comes_or_goes = matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        event.need_rescan()
            || event.paths.iter().any(|path| {
                (comes_or_goes && *path == self.next)
                    || (path.parent() == Some(&self.folder) && thread_of(path).is_some())
            })
    }
}

#[cfg(test)]
mod tests {
    use notify::event::{AccessKind, AccessMode, CreateKind, Flag, RemoveKind};

    use super::*;

    const FOLDER: &str = "/home/.codex/thread-writer-locks";
    const OPENED: EventKind = EventKind::Access(AccessKind::Open(AccessMode::Any));

    fn matters(kind: EventKind, path: &str) -> bool {
        let judge = Judge {
            folder: FOLDER.into(),
            next: FOLDER.into(),
        };
        judge.matters(&Ok(Event::new(kind).add_path(path.into())))
    }

    #[test]
    fn a_threads_lock_matters_and_no_other_file() {
        let lock = format!("{FOLDER}/01a2c77b-6110-7532-8069-9fe69b8320c8.lock");
        for kind in [
            OPENED,
            EventKind::Create(CreateKind::File),
            EventKind::Remove(RemoveKind::File),
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
        ] {
            assert!(matters(kind, &lock), "{kind:?}");
            assert!(
                !matters(kind, &format!("{FOLDER}/.coordination.lock")),
                "{kind:?}"
            );
            assert!(
                !matters(kind, "/home/.codex/state_5.sqlite-wal"),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn the_folder_matters_when_it_comes_or_goes_and_not_when_we_look() {
        assert!(matters(EventKind::Create(CreateKind::Folder), FOLDER));
        assert!(matters(EventKind::Remove(RemoveKind::Folder), FOLDER));
        assert!(!matters(OPENED, FOLDER));
    }

    #[test]
    fn lost_events_and_a_broken_watch_matter() {
        let judge = Judge {
            folder: FOLDER.into(),
            next: FOLDER.into(),
        };
        let lost = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert!(judge.matters(&Ok(lost)));
        assert!(judge.matters(&Err(notify::Error::generic("Made up"))));
    }

    #[tokio::test]
    async fn a_folder_that_came_while_the_watch_began_is_watched() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("thread-writer-locks");
        let mut views = vec![Place::now(&folder)];
        std::fs::create_dir_all(&folder).unwrap();
        let now = || views.pop().unwrap_or_else(|| Place::now(&folder));
        let mut active = Active::start(now, &folder).unwrap();
        assert_eq!(active.place.path, folder);
        let lock = folder.join("01a2c77b-6110-7532-8069-9fe69b8320c8.lock");
        std::fs::write(lock, "").unwrap();
        let news = tokio::time::timeout(Duration::from_secs(8), active.notices.recv()).await;
        assert_eq!(news.unwrap(), Some(()));
    }

    #[test]
    fn the_closest_folder_that_is_there_is_watched() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(".codex").join("thread-writer-locks");
        let place = Place::now(&folder);
        assert_eq!(
            (place.path.as_path(), place.next),
            (home.path(), home.path().join(".codex"))
        );
        std::fs::create_dir_all(&folder).unwrap();
        let place = Place::now(&folder);
        assert_eq!((place.path, place.next), (folder.clone(), folder));
    }
}
