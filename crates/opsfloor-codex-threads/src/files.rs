//! Where the file of a thread is, by the names of files and folders alone.
//!
//! Codex writes `sessions/<year>/<month>/<day>/rollout-<time>-<thread>.jsonl`. The day is that on which a program first had the thread open, in the
//! computer's own time zone. The thread's ID holds nearly the same moment, so nobody has to go through the other days.
//!
//! A thread can have more than one file (read in Codex's source at 0.180.0, and not tried). When its last turns were taken back, a new file has
//! `<thread>_<another ID>` in its name, stands in the folder of that day, and counts from then on. An old one may be compressed, with `.zst` at the
//! end, until the thread is opened again.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use jiff::{Timestamp, tz::TimeZone};
use uuid::Uuid;

/// How the name of a thread's file begins. The local time and a `-` follow, 20 characters together.
const START: &str = "rollout-";
const TIME: usize = 20;

/// The folder with every thread's file.
pub(crate) fn sessions(home: &Path) -> PathBuf {
    home.join("sessions")
}

/// The file with the names that threads were given.
pub(crate) fn index(home: &Path) -> PathBuf {
    home.join("session_index.jsonl")
}

/// What the name of a thread's file says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Name {
    pub(crate) thread: String,
    /// Of several files, that with the last of these counts. The IDs hold their moment, so a later one is greater.
    order: (Uuid, bool),
}

impl Name {
    /// `None` for any other file or folder.
    pub(crate) fn of(file: &Path) -> Option<Self> {
        let name = file.file_name()?.to_str()?.strip_prefix(START)?;
        let (name, is_plain) = match name.strip_suffix(".zst") {
            Some(name) => (name, false),
            None => (name, true),
        };
        let ids = name.strip_suffix(".jsonl")?.get(TIME..)?;
        let (thread, version) = ids.split_once('_').unwrap_or((ids, ids));
        let id = Uuid::try_parse(thread).ok()?;
        Some(Self {
            thread: id.to_string(),
            order: (Uuid::try_parse(version).ok()?, is_plain),
        })
    }
}

/// When a thread was made, which its ID says. `None` for an ID of another kind.
pub(crate) fn made_at(thread: &str) -> Option<Timestamp> {
    let (seconds, nanoseconds) = Uuid::try_parse(thread).ok()?.get_timestamp()?.to_unix();
    Timestamp::new(
        i64::try_from(seconds).ok()?,
        i32::try_from(nanoseconds).ok()?,
    )
    .ok()
}

/// The folder for the threads of the day on which this moment is here.
pub(crate) fn day(home: &Path, moment: Timestamp) -> PathBuf {
    let date = moment.to_zoned_datetime(TimeZone::system()).date();
    sessions(home)
        .join(date.year().to_string())
        .join(format!("{:02}", date.month()))
        .join(format!("{:02}", date.day()))
}

/// Finds the files of these threads in some folders. It reads names alone. A folder that is not there has none.
///
/// # Errors
///
/// When a folder is there and cannot be read.
pub(crate) fn find<'a>(
    threads: &BTreeSet<String>,
    folders: impl IntoIterator<Item = &'a PathBuf>,
) -> io::Result<BTreeMap<String, PathBuf>> {
    let mut found = BTreeMap::<String, (Name, PathBuf)>::new();
    for folder in folders {
        for file in entries(folder)? {
            let Some(name) = Name::of(&file).filter(|name| threads.contains(&name.thread)) else {
                continue;
            };
            let known = found.get(&name.thread);
            if known.is_none_or(|(known, _)| known.order < name.order) {
                found.insert(name.thread.clone(), (name, file));
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|(thread, (_, file))| (thread, file))
        .collect())
}

/// The folder of every day that there is one for.
///
/// # Errors
///
/// When a folder is there and cannot be read.
pub(crate) fn days(home: &Path) -> io::Result<Vec<PathBuf>> {
    let mut folders = vec![sessions(home)];
    for _level in ["year", "month", "day"] {
        let mut below = Vec::new();
        for folder in &folders {
            let numbers = entries(folder)?.into_iter().filter(|path| {
                let name = path.file_name().and_then(|name| name.to_str());
                name.is_some_and(|name| name.parse::<u16>().is_ok())
            });
            below.extend(numbers);
        }
        folders = below;
    }
    Ok(folders)
}

fn entries(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
        // A file in the place of a folder has nothing in it either.
        Err(why) if matches!(why.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(Vec::new())
        }
        Err(why) => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREAD: &str = "01a2c784-ed07-7062-a432-ff4a3f57b8b4";
    const LATER: &str = "01a2c7bb-b43b-7d10-ae69-8a71ae7bdf64";

    fn plain(ids: &str) -> String {
        format!("rollout-2026-12-30T10-15-07-{ids}.jsonl")
    }

    #[test]
    fn only_a_threads_file_has_a_thread() {
        let of = |name: &str| Name::of(Path::new(name)).map(|name| name.thread);
        for name in [
            plain(THREAD),
            format!("{}.zst", plain(THREAD)),
            plain(&format!("{THREAD}_{LATER}")),
        ] {
            assert_eq!(of(&name).as_deref(), Some(THREAD), "{name}");
        }
        for name in [
            "auth.json".to_owned(),
            "30".to_owned(),
            "rollout-.jsonl".to_owned(),
            plain("lamp"),
            plain(THREAD).replace("jsonl", "json"),
            format!("{}.tmp", plain(THREAD)),
        ] {
            assert_eq!(of(&name), None, "{name}");
        }
    }

    #[test]
    fn a_threads_id_says_when_it_was_made() {
        // Its file says 10:15:07 in New York.
        let made = made_at(THREAD).unwrap().to_string();
        assert!(made.starts_with("2026-12-30T15:15:07"), "{made}");
        assert_eq!(made_at("00000000-0000-4000-8000-000000000001"), None);
        assert_eq!(made_at("lamp"), None);
    }

    #[test]
    fn the_last_file_of_a_thread_counts_and_a_plain_one_before_a_compressed_one() {
        let home = tempfile::tempdir().unwrap();
        let old = sessions(home.path()).join("2026/12/30");
        let new = sessions(home.path()).join("2027/01/02");
        for folder in [&old, &new] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(sessions(home.path()).join("notes.txt"), "").unwrap();
        let threads = BTreeSet::from([THREAD.to_owned()]);
        let found = || {
            let days = days(home.path()).unwrap();
            assert_eq!(days.len(), 2);
            find(&threads, &days).unwrap().remove(THREAD)
        };
        assert_eq!(found(), None);
        fs::write(old.join(plain(LATER)), "").unwrap();
        assert_eq!(found(), None);
        let compressed = old.join(format!("{}.zst", plain(THREAD)));
        fs::write(&compressed, "").unwrap();
        assert_eq!(found(), Some(compressed));
        fs::write(old.join(plain(THREAD)), "").unwrap();
        assert_eq!(found(), Some(old.join(plain(THREAD))));
        let taken_back = new.join(plain(&format!("{THREAD}_{LATER}")));
        fs::write(&taken_back, "").unwrap();
        assert_eq!(found(), Some(taken_back));
    }

    #[test]
    fn a_folder_that_is_not_there_holds_nothing() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(days(home.path()).unwrap(), Vec::<PathBuf>::new());
        let day = day(home.path(), Timestamp::UNIX_EPOCH);
        assert!(find(&BTreeSet::new(), [&day]).unwrap().is_empty());
    }
}
