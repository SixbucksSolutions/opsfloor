//! Hears from the system when a status file changes.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use notify::{
    Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
    event::ModifyKind,
};
use tokio::{sync::mpsc, time::timeout};
use tracing::debug;

use crate::error::CannotWatch;

/// What the system said.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Notice {
    /// The status file of this process changed, came or went.
    File(u32),
    /// Some changes may have been lost, or the folder came or went. Everything has to be read again, with a new watch.
    Everything,
}

/// A watch on the folder with the status files, and on the folder above it: the first cannot say that a new one took its place.
#[derive(Debug)]
pub(crate) struct Watch {
    notices: mpsc::UnboundedReceiver<Notice>,
    places: Places,
    /// It watches until it is dropped.
    watcher: RecommendedWatcher,
}

/// How long letting go of a watch may take. It takes some milliseconds.
const STOPS_WITHIN: Duration = Duration::from_secs(1);

impl Watch {
    /// Watches `folder`. When it is not there, the closest folder above it is watched, until it comes.
    pub(crate) fn start(folder: &Path) -> Result<Self, CannotWatch> {
        Self::start_at(|| Places::now(folder))
    }

    /// `now` says what there is to watch. It is asked again after the watch has begun: what changed before that is not reported.
    fn start_at(mut now: impl FnMut() -> Places) -> Result<Self, CannotWatch> {
        let mut places = now();
        loop {
            let watch = Self::on(&places)?;
            let after = now();
            if after == places {
                return Ok(watch);
            }
            places = after;
        }
    }

    fn on(places: &Places) -> Result<Self, CannotWatch> {
        let (tell, notices) = mpsc::unbounded_channel();
        let judge = places.clone();
        let config = Config::default().with_event_kinds(
            EventKindMask::CREATE
                | EventKindMask::REMOVE
                | EventKindMask::MODIFY_DATA
                | EventKindMask::MODIFY_NAME
                | EventKindMask::ACCESS_CLOSE,
        );
        let mut watcher = RecommendedWatcher::new(
            move |event| {
                for notice in judge.notices(event) {
                    if tell.send(notice).is_err() {
                        // A newer watch took over.
                        return;
                    }
                }
            },
            config,
        )?;
        for place in &places.watched {
            watcher.watch(&place.path, RecursiveMode::NonRecursive)?;
        }
        Ok(Self {
            notices,
            places: places.clone(),
            watcher,
        })
    }

    /// Whether the folder with the status files was there when this began. Without it, this only waits for the folder to come.
    pub(crate) fn sees_the_folder(&self) -> bool {
        self.places.has_the_folder()
    }

    /// Whether what is watched is still what is there. The system says when that changes, but a watch can also die without a word,
    /// such as with a drive on a network. This asks the system for two folders and reads nothing.
    pub(crate) fn is_right(&self) -> bool {
        self.places == Places::now(&self.places.folder)
    }

    /// Ends the watch, and waits until the system has back what it took. A new one may need just that.
    pub(crate) async fn stop(mut self) {
        drop(self.watcher);
        // The thread of the watch lets go of its end of the channel last.
        let ends = async { while self.notices.recv().await.is_some() {} };
        if timeout(STOPS_WITHIN, ends).await.is_err() {
            debug!("The old watch on Claude's sessions takes long to end");
        }
    }

    /// Waits for the next notice. A watch that is broken says to read everything.
    pub(crate) async fn next(&mut self) -> Notice {
        self.notices.recv().await.unwrap_or(Notice::Everything)
    }

    /// The next notice, if there is one already.
    pub(crate) fn next_now(&mut self) -> Option<Notice> {
        self.notices.try_recv().ok()
    }
}

#[cfg(test)]
impl Watch {
    /// One that hears nothing, whatever happens in `folder`.
    pub(crate) fn deaf(folder: &Path) -> Result<Self, CannotWatch> {
        let places = Places {
            watched: Vec::new(),
            ..Places::now(folder)
        };
        Ok(Self {
            places: Places::now(folder),
            ..Self::on(&places)?
        })
    }
}

/// The folders that are watched, and the one whose coming or going changes that.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Places {
    folder: PathBuf,
    watched: Vec<Place>,
    /// The folder with the status files, or the one on the way to it that is not there.
    next: PathBuf,
}

/// A folder that is watched.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Place {
    path: PathBuf,
    /// Its device and its number there, which another folder at the same path does not share. `None` where Rust's library does not
    /// know them, as on Windows.
    identity: Option<(u64, u64)>,
}

impl Place {
    fn now(path: &Path) -> Self {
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
        }
    }
}

impl Places {
    fn now(folder: &Path) -> Self {
        let mut next = folder.to_path_buf();
        for above in folder.ancestors().skip(1) {
            if above.is_dir() {
                let mut watched = vec![Place::now(above)];
                if next == folder && folder.is_dir() {
                    watched.push(Place::now(folder));
                }
                return Self {
                    folder: folder.to_path_buf(),
                    watched,
                    next,
                };
            }
            above.clone_into(&mut next);
        }
        // Not even the root is there. Watching the folder then says why.
        Self {
            folder: folder.to_path_buf(),
            watched: vec![Place::now(folder)],
            next,
        }
    }

    fn has_the_folder(&self) -> bool {
        self.watched.iter().any(|place| place.path == self.folder)
    }

    fn notices(&self, event: notify::Result<Event>) -> Vec<Notice> {
        let event = match event {
            Ok(event) if event.need_rescan() => return vec![Notice::Everything],
            Ok(event) => event,
            Err(why) => {
                debug!(why = %CannotWatch::from(why), "The watch on Claude's sessions broke");
                return vec![Notice::Everything];
            }
        };
        let comes_or_goes = matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        event
            .paths
            .iter()
            .filter_map(|path| {
                if comes_or_goes
                    && (*path == self.next || self.watched.iter().any(|place| place.path == *path))
                {
                    Some(Notice::Everything)
                } else if path.parent() == Some(&self.folder) {
                    process_of(path).map(Notice::File)
                } else {
                    None
                }
            })
            .collect()
    }
}

/// The number of the process that a status file is for. `None` for any other file: keys lie beside them, and a file under another
/// name is there while a status file is replaced.
pub(crate) fn process_of(file: &Path) -> Option<u32> {
    let name = file.file_name()?.to_str()?.strip_suffix(".json")?;
    let pid = name.parse().ok()?;
    // `+7` and `007` are numbers too, and no names that Claude Code gives.
    (file_name(pid) == format!("{name}.json")).then_some(pid)
}

/// The name of the status file of a process.
pub(crate) fn file_name(pid: u32) -> String {
    format!("{pid}.json")
}

#[cfg(test)]
mod tests {
    use notify::event::{AccessKind, AccessMode, CreateKind, Flag, RemoveKind, RenameMode};

    use super::*;

    fn places() -> Places {
        Places {
            folder: "/home/.claude/sessions".into(),
            watched: vec![
                Place::now(Path::new("/home/.claude")),
                Place::now(Path::new("/home/.claude/sessions")),
            ],
            next: "/home/.claude/sessions".into(),
        }
    }

    fn told(kind: EventKind, path: &str) -> Vec<Notice> {
        places().notices(Ok(Event::new(kind).add_path(path.into())))
    }

    #[test]
    fn only_a_status_file_counts() {
        for (name, pid) in [
            ("42.json", Some(42)),
            ("42.0a1b.key", None),
            ("42.json.tmp.0a1b", None),
            ("042.json", None),
            ("+42.json", None),
            ("notes.json", None),
        ] {
            assert_eq!(process_of(Path::new(name)), pid, "{name}");
        }
    }

    #[test]
    fn every_way_to_write_a_file_is_noticed() {
        for kind in [
            EventKind::Create(CreateKind::File),
            EventKind::Modify(ModifyKind::Any),
            EventKind::Modify(ModifyKind::Name(RenameMode::To)),
            EventKind::Remove(RemoveKind::File),
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
        ] {
            assert_eq!(
                told(kind, "/home/.claude/sessions/42.json"),
                [Notice::File(42)],
                "{kind:?}"
            );
        }
    }

    #[test]
    fn lost_events_and_a_broken_watch_mean_everything() {
        let lost = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert_eq!(places().notices(Ok(lost)), [Notice::Everything]);
        let broken = notify::Error::generic("Made up");
        assert_eq!(places().notices(Err(broken)), [Notice::Everything]);
    }

    #[test]
    fn a_folder_that_comes_or_goes_means_everything_and_one_that_only_changed_does_not() {
        let folder = "/home/.claude/sessions";
        let went = EventKind::Remove(RemoveKind::Any);
        assert_eq!(told(went, folder), [Notice::Everything]);
        assert_eq!(told(went, "/home/.claude"), [Notice::Everything]);
        assert_eq!(told(went, "/home/.claude/projects"), []);
        // Windows says this of a folder whenever a file in it changes.
        assert_eq!(told(EventKind::Modify(ModifyKind::Any), folder), []);
    }

    #[tokio::test]
    async fn a_folder_that_came_while_the_watch_began_is_watched() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("sessions");
        let mut views = vec![Places::now(&folder)];
        std::fs::create_dir_all(&folder).unwrap();
        let mut watch =
            Watch::start_at(|| views.pop().unwrap_or_else(|| Places::now(&folder))).unwrap();
        std::fs::write(folder.join("42.json"), "{}").unwrap();
        let news = timeout(Duration::from_secs(8), watch.next()).await;
        assert_eq!(news.unwrap(), Notice::File(42));
    }

    #[cfg(unix)]
    #[test]
    fn another_folder_at_the_same_path_is_another_place() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("sessions");
        std::fs::create_dir_all(&folder).unwrap();
        let before = Places::now(&folder);
        assert_eq!(before, Places::now(&folder));
        std::fs::rename(&folder, home.path().join("old")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        assert_ne!(before, Places::now(&folder));
    }
}
