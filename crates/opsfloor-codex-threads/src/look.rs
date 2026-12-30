//! Looks at everything but the threads' files themselves: where these are, what the hook noted, and what names there are.
//!
//! All of it waits for the disk, so it runs where that is allowed. There is one look at a time.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::SystemTime,
};

use jiff::Timestamp;
use opsfloor_codex::names::names;
use opsfloor_codex_hook::{Note, Notes};
use tracing::{info, warn};

use crate::{
    files,
    watches::{Watches, reason},
};

/// What to look for.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Order {
    /// Threads whose file is looked for: where it is by their ID, and in today's folder.
    pub(crate) near: BTreeSet<String>,
    /// Those of them whose file is looked for in every folder.
    pub(crate) everywhere: BTreeSet<String>,
    /// Files that are known, whose folders go on being watched.
    pub(crate) known: BTreeSet<PathBuf>,
    pub(crate) notes: bool,
    pub(crate) names: bool,
    /// Whether no watch from before can be trusted.
    pub(crate) afresh: bool,
}

/// What a look saw.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Seen {
    /// The threads whose file was looked for. One that has none in [`Self::files`] has no file.
    pub(crate) sought: BTreeSet<String>,
    pub(crate) files: BTreeMap<String, PathBuf>,
    /// `None` when nobody asked.
    pub(crate) notes: Option<Heard>,
    /// `None` when nobody asked, when nothing is new, and when they cannot be read. Then those from before stay.
    pub(crate) names: Option<BTreeMap<String, String>>,
}

/// What the hook noted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Heard {
    /// All of its notes. There is none when it has never run.
    Notes(Vec<Note>),
    /// The folder with the notes cannot be read or watched, so a prompt would not be noticed.
    Nothing,
}

/// Where to look.
#[derive(Debug)]
pub(crate) struct Desk {
    home: PathBuf,
    notes: Option<Notes>,
    watches: Watches,
    /// The length and the time of the file with the names, when it was last read.
    names_from: Option<(u64, Option<SystemTime>)>,
    /// What the log was told already.
    told: BTreeMap<&'static str, String>,
}

impl Desk {
    pub(crate) const fn new(home: PathBuf, notes: Option<Notes>, watches: Watches) -> Self {
        Self {
            home,
            notes,
            watches,
            names_from: None,
            told: BTreeMap::new(),
        }
    }

    /// Watches what matters now, and then looks.
    ///
    /// `None` when the folders of the threads cannot be read or watched, so that nobody knows what is new in them. The log says why.
    pub(crate) fn look(&mut self, order: &Order) -> Option<Seen> {
        if order.afresh {
            self.watches.forget();
            self.names_from = None;
        }
        let threads = self.threads(order);
        self.tell(
            "The files of Codex's threads",
            "nothing is reported of them until they can be",
            threads.as_ref().err().cloned(),
        );
        let (files, hears) = threads.ok()?;
        Some(Seen {
            sought: order.near.clone(),
            files,
            notes: order.notes.then(|| self.heard(hears)),
            names: order.names.then(|| self.names()).flatten(),
        })
    }

    /// Finds the files, and says whether the folder with the notes is watched.
    fn threads(&mut self, order: &Order) -> Result<(BTreeMap<String, PathBuf>, bool), String> {
        // One whose last turns were taken back has a new file in today's folder.
        let today = files::day(&self.home, Timestamp::now());
        let made = order.near.iter().filter_map(|id| files::made_at(id));
        let known = order.known.iter().filter_map(|file| file.parent());
        let mut folders: BTreeSet<PathBuf> = made
            .map(|made_at| files::day(&self.home, made_at))
            .chain(known.map(Path::to_path_buf))
            .chain([today])
            .collect();
        let mut hears = self.watch(&folders)?;
        let read = |why: io::Error| reason(&why);
        let mut found = files::find(&order.near, &folders).map_err(read)?;
        // Also for one that has a file where its ID says: somebody may have gone back to an earlier message on a later day, and then the file that
        // counts is in the folder of that day.
        if !order.everywhere.is_empty() {
            let far = files::days(&self.home).map_err(read)?;
            let far = files::find(&order.everywhere, &far).map_err(read)?;
            if !far.is_empty() {
                let new = far.values().filter_map(|file| file.parent());
                folders.extend(new.map(Path::to_path_buf));
                hears = self.watch(&folders)?;
            }
            found.extend(far);
        }
        Ok((found, hears))
    }

    /// Whether the folder with the notes is watched too. An error when another one is not.
    fn watch(&mut self, folders: &BTreeSet<PathBuf>) -> Result<bool, String> {
        let notes = self.notes.as_ref().map(Notes::folder);
        let mut all = folders.clone();
        // The names are right in Codex's home.
        all.insert(self.home.clone());
        all.extend(notes.map(Path::to_path_buf));
        let mut refused = self.watches.set(&all);
        let of_notes = notes.and_then(|folder| refused.remove(folder));
        match refused.into_values().next() {
            Some(why) => Err(why),
            None => Ok(notes.is_some() && of_notes.is_none()),
        }
    }

    fn heard(&mut self, hears: bool) -> Heard {
        let notes = match self.notes.as_ref().map(Notes::read) {
            Some(Ok(notes)) => Ok(notes),
            Some(Err(why)) if why.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Some(Err(why)) => Err(reason(&why)),
            None => Err("The system does not say where this user's home is".to_owned()),
        };
        let notes = if hears || notes.is_err() {
            notes
        } else {
            Err("The system does not watch the folder".to_owned())
        };
        self.tell(
            "The notes of OpsFloor's hook for Codex",
            "OpsFloor names each Codex agent at work as one whose prompts it would not notice",
            notes.as_ref().err().cloned(),
        );
        notes.map_or(Heard::Nothing, Heard::Notes)
    }

    fn names(&mut self) -> Option<BTreeMap<String, String>> {
        let index = files::index(&self.home);
        let from = fs::metadata(&index).map(|data| (data.len(), data.modified().ok()));
        let read = from.and_then(|from| {
            if self.names_from == Some(from) {
                return Ok(None);
            }
            // Only what is whole counts, and a broken letter costs that name alone.
            let text = fs::read(&index)?;
            Ok(Some((Some(from), names(&String::from_utf8_lossy(&text)))))
        });
        let read = match read {
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(Some((None, BTreeMap::new()))),
            read => read,
        };
        self.tell(
            "The names of Codex's threads",
            "those from before stay, and another thread shows its first message",
            read.as_ref().err().map(reason),
        );
        let (from, names) = read.ok()??;
        self.names_from = from;
        Some(names)
    }

    /// Writes a trouble into the log when it is new, and once when it is over.
    fn tell(&mut self, what: &'static str, meanwhile: &str, trouble: Option<String>) {
        match trouble {
            Some(why) if self.told.get(what) != Some(&why) => {
                warn!(%why, "{what} cannot be read or watched. So {meanwhile}");
                self.told.insert(what, why);
            }
            Some(_known) => {}
            None => {
                if self.told.remove(what).is_some() {
                    info!("{what} can be read and watched again");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{slice::from_ref, sync::Arc};

    use super::*;
    use crate::watches::{Inbox, Judge};

    /// Made on 2026-11-30.
    const THREAD: &str = "01a22cf8-4d80-7000-8000-000000000001";
    /// Somebody went back to an earlier message, 3 and 5 days later. Each of these is the version from then on.
    const FIRST: &str = "01a23c6b-6180-7000-8000-000000000001";
    const SECOND: &str = "01a246b8-1980-7000-8000-000000000001";

    /// Looks for the thread in a home with these files, each with the folder of its day.
    fn finds(files: &[(PathBuf, String)], home: &Path, is_everywhere: bool) -> PathBuf {
        for (folder, name) in files {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join(name), "").unwrap();
        }
        let inbox = Arc::new(Inbox::new(Judge::new(home, None)));
        let mut desk = Desk::new(home.to_path_buf(), None, Watches::new(home, inbox));
        let threads = BTreeSet::from([THREAD.to_owned()]);
        let order = Order {
            everywhere: if is_everywhere {
                threads.clone()
            } else {
                BTreeSet::new()
            },
            near: threads,
            ..Order::default()
        };
        desk.look(&order).unwrap().files.remove(THREAD).unwrap()
    }

    fn plain(ids: &str) -> String {
        format!("rollout-2026-11-30T10-00-00-{ids}.jsonl")
    }

    #[test]
    fn a_chat_that_was_taken_back_on_a_later_day_has_its_new_file_there() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let of = |version: &str| files::day(home, files::made_at(version).unwrap());
        let old = (of(THREAD), plain(THREAD));
        let first = (of(FIRST), plain(&format!("{THREAD}_{FIRST}")));
        let second = (of(SECOND), plain(&format!("{THREAD}_{SECOND}")));
        let path = |(folder, name): &(PathBuf, String)| folder.join(name);
        assert_eq!(finds(from_ref(&old), home, true), path(&old));
        assert_eq!(finds(from_ref(&first), home, true), path(&first));
        assert_eq!(finds(from_ref(&second), home, true), path(&second));
        // A look that is not asked to go through every day sees the old one.
        assert_eq!(finds(&[], home, false), path(&old));
    }

    #[test]
    fn a_chat_that_is_taken_back_today_has_its_new_file_in_todays_folder() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let today = files::day(home, Timestamp::now());
        let made = files::day(home, files::made_at(THREAD).unwrap());
        assert_ne!(made, today);
        let new = (today, plain(&format!("{THREAD}_{FIRST}")));
        let found = finds(&[(made, plain(THREAD)), new.clone()], home, false);
        assert_eq!(found, new.0.join(new.1));
    }
}
