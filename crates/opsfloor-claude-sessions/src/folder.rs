//! Hears from the system when a status file changes.

use std::path::{Path, PathBuf};

use notify::{
    Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
    event::ModifyKind,
};
use tokio::sync::mpsc;
use tracing::debug;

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
    /// It watches until it is dropped.
    _watcher: RecommendedWatcher,
}

impl Watch {
    /// Watches `folder`. When it is not there, the closest folder above it is watched, until it comes.
    pub(crate) fn start(folder: &Path) -> notify::Result<Self> {
        loop {
            let places = Places::now(folder);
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
                watcher.watch(place, RecursiveMode::NonRecursive)?;
            }
            // What came before the watch did is not reported.
            if Places::now(folder) == places {
                return Ok(Self {
                    notices,
                    _watcher: watcher,
                });
            }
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

/// The folders that are watched, and the one whose coming or going changes that.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Places {
    folder: PathBuf,
    watched: Vec<PathBuf>,
    /// The folder with the status files, or the one on the way to it that is not there.
    next: PathBuf,
}

impl Places {
    fn now(folder: &Path) -> Self {
        let mut next = folder.to_path_buf();
        for above in folder.ancestors().skip(1) {
            if above.is_dir() {
                let mut watched = vec![above.to_path_buf()];
                if next == folder && folder.is_dir() {
                    watched.push(folder.to_path_buf());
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
            watched: vec![folder.to_path_buf()],
            next,
        }
    }

    fn notices(&self, event: notify::Result<Event>) -> Vec<Notice> {
        let event = match event {
            Ok(event) if event.need_rescan() => return vec![Notice::Everything],
            Ok(event) => event,
            Err(why) => {
                debug!(%why, "The watch on Claude's sessions broke");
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
                if comes_or_goes && (*path == self.next || self.watched.contains(path)) {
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
            watched: vec!["/home/.claude".into(), "/home/.claude/sessions".into()],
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
}
