//! One look at Codex's locks, which takes none of them.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use uuid::Uuid;

use crate::{CannotSee, Missing};

/// Whether somebody holds a lock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Held {
    /// A program holds it: the one with this number, where the system says so.
    By(Option<u32>),
    /// Its file is there, and nobody holds it.
    Nobody,
}

/// What one look saw.
#[expect(
    variant_size_differences,
    reason = "There is one at a time, and it is small"
)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Seen {
    /// The thread of each lock's file.
    Locks(BTreeMap<Uuid, Held>),
    /// There is nothing to look at.
    Missing(Missing),
}

/// The folder with the locks.
pub(crate) fn folder(home: &Path) -> PathBuf {
    home.join("thread-writer-locks")
}

/// The thread that a lock's file is for. `None` for any other file, such as `.coordination.lock`.
pub(crate) fn thread_of(file: &Path) -> Option<Uuid> {
    let name = file.file_name()?.to_str()?.strip_suffix(".lock")?;
    let thread = Uuid::try_parse(name).ok()?;
    // A UUID can be written in other ways too, and Codex uses this one alone.
    (thread.to_string() == name).then_some(thread)
}

/// Whom to ask about a lock that the system does not list, since that list can leave one out.
#[derive(Clone, Debug)]
pub(crate) enum Ask {
    /// The program that held a thread's lock before.
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "A lock's file says it itself there")
    )]
    Holders(BTreeMap<Uuid, u32>),
    /// Every program of this user. It takes some milliseconds, and nobody who holds one is missed.
    Everybody,
}

/// Looks once, and takes no lock. It reads files and so can take a moment.
///
/// On Linux it can miss a lock that is held, while others come and go.
/// A lock that is held right now does not say yet that its thread is open: Codex takes one for a moment for other reasons too.
/// [`LiveThreads`](crate::LiveThreads) waits for that.
///
/// # Errors
///
/// When something is there and cannot be read.
pub fn look_once(home: &Path) -> Result<Seen, CannotSee> {
    look(home, &Ask::Holders(BTreeMap::new()))
}

/// Looks once.
pub(crate) fn look(home: &Path, ask: &Ask) -> Result<Seen, CannotSee> {
    let entries = match fs::read_dir(folder(home)) {
        Ok(entries) => entries,
        Err(why) if why.kind() == ErrorKind::NotFound => return missing(home).map(Seen::Missing),
        Err(why) => return Err(refused(&why)),
    };
    let mut files = Vec::new();
    for entry in entries {
        let file = entry.map_err(|why| refused(&why))?.path();
        if let Some(thread) = thread_of(&file) {
            files.push((thread, file));
        }
    }
    system::held(files, ask).map(Seen::Locks)
}

fn missing(home: &Path) -> Result<Missing, CannotSee> {
    match home.metadata() {
        Ok(_there) => Ok(Missing::Locks),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Missing::Home),
        Err(why) => Err(CannotSee::new("Codex's home cannot be read", &why)),
    }
}

fn refused(why: &io::Error) -> CannotSee {
    CannotSee::new("The folder with Codex's locks cannot be read", why)
}

/// Linux lists every lock with its holder. So a lock's file is not even opened here.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        collections::BTreeMap, fs, io::ErrorKind, os::unix::fs::MetadataExt as _, path::PathBuf,
    };

    use rustix::fs::{major, minor};
    use uuid::Uuid;

    use super::{Ask, Held, refused};
    use crate::CannotSee;

    /// A lock as Codex takes it: on a whole file, for writing.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct Lock {
        process: u32,
        device: (u32, u32),
        inode: u64,
    }

    pub(super) fn held(
        files: Vec<(Uuid, PathBuf)>,
        ask: &Ask,
    ) -> Result<BTreeMap<Uuid, Held>, CannotSee> {
        let mut there = Vec::new();
        for (thread, file) in files {
            match file.metadata() {
                Ok(metadata) => there.push((thread, metadata.dev(), metadata.ino())),
                // It went after the folder was listed.
                Err(why) if why.kind() == ErrorKind::NotFound => {}
                Err(why) => return Err(refused(&why)),
            }
        }
        if there.is_empty() {
            return Ok(BTreeMap::new());
        }
        let locks = fs::read_to_string("/proc/locks")
            .map_err(|why| CannotSee::new("The system's list of locks cannot be read", &why))?;
        let locks: Vec<Lock> = locks.lines().filter_map(lock).collect();
        Ok(held_by_list(there, &locks, ask))
    }

    /// Finds the holder of each file, which is a thread with a device and a number there. Whoever is not in the list is asked for.
    fn held_by_list(
        there: Vec<(Uuid, u64, u64)>,
        locks: &[Lock],
        ask: &Ask,
    ) -> BTreeMap<Uuid, Held> {
        // The system gives that list in pieces, and leaves a lock out when another one goes in between. With 250 locks of which 100 came
        // and went all the time, 5 of 100 lists lacked one that was held (tried on 2026-12-30).
        let mut found = BTreeMap::new();
        let mut unlisted = Vec::new();
        for (thread, device, inode) in there {
            let holder = holder(locks, device, inode);
            if holder.is_none() {
                unlisted.push((thread, (device, inode)));
            }
            found.insert(thread, held_by(holder));
        }
        match ask {
            Ask::Holders(holders) => {
                for (thread, file) in unlisted {
                    let holder = holders.get(&thread).copied();
                    let holder =
                        holder.filter(|process| locked_by(*process, &[file]).contains(&file));
                    found.insert(thread, held_by(holder));
                }
            }
            Ask::Everybody if unlisted.is_empty() => {}
            Ask::Everybody => {
                let files: Vec<_> = unlisted.iter().map(|(_, file)| *file).collect();
                for process in everybody() {
                    for file in locked_by(process, &files) {
                        let threads = unlisted.iter().filter(|(_, unlisted)| *unlisted == file);
                        for (thread, _) in threads {
                            found.insert(*thread, held_by(Some(process)));
                        }
                    }
                }
            }
        }
        found
    }

    fn held_by(process: Option<u32>) -> Held {
        process.map_or(Held::Nobody, |process| Held::By(Some(process)))
    }

    /// Reads a line such as `4: FLOCK  ADVISORY  WRITE 63539 103:02:28439 0 EOF`. One that waits for a lock has `->` after its number.
    fn lock(line: &str) -> Option<Lock> {
        let mut fields = line.split_ascii_whitespace().skip(1);
        if (fields.next()?, fields.next()?, fields.next()?) != ("FLOCK", "ADVISORY", "WRITE") {
            return None;
        }
        let process = fields.next()?.parse().ok()?;
        let mut file = fields.next()?.split(':');
        let mut device = || u32::from_str_radix(file.next()?, 16).ok();
        Some(Lock {
            process,
            device: (device()?, device()?),
            inode: file.next()?.parse().ok()?,
        })
    }

    fn holder(locks: &[Lock], device: u64, inode: u64) -> Option<u32> {
        let same = || locks.iter().filter(|lock| lock.inode == inode);
        same()
            .find(|lock| lock.device == (major(device), minor(device)))
            // Some file systems, such as Btrfs, have another device in that list than in a file's own data.
            .or_else(|| same().find(|lock| !locked_by(lock.process, &[(device, inode)]).is_empty()))
            .map(|lock| lock.process)
    }

    /// Every process. One of another user does not say what it has open, and does not count.
    fn everybody() -> Vec<u32> {
        let Ok(all) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        all.flatten()
            .filter_map(|process| process.file_name().to_str()?.parse().ok())
            .collect()
    }

    /// Which of these files a process holds the lock of. Each is a device and a number there. That is asked of the process, and no file is
    /// opened.
    fn locked_by(process: u32, files: &[(u64, u64)]) -> Vec<(u64, u64)> {
        let of_process = PathBuf::from(format!("/proc/{process}"));
        let Ok(open) = fs::read_dir(of_process.join("fd")) else {
            return Vec::new();
        };
        open.flatten()
            .filter_map(|open| {
                let metadata = fs::metadata(open.path()).ok()?;
                let file = (metadata.dev(), metadata.ino());
                if !files.contains(&file) {
                    return None;
                }
                let about = of_process.join("fdinfo").join(open.file_name());
                let about = fs::read_to_string(about).ok()?;
                let mut locks = about.lines().filter_map(|line| line.strip_prefix("lock:"));
                locks.any(|line| lock(line).is_some()).then_some(file)
            })
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use rustix::fs::makedev;

        use super::*;

        const LOCK: Lock = Lock {
            process: 63_539,
            device: (0x103, 0x2),
            inode: 28_439,
        };

        #[test]
        fn only_a_lock_that_is_held_counts() {
            for (line, expected) in [
                (
                    "4: FLOCK  ADVISORY  WRITE 63539 103:02:28439 0 EOF",
                    Some(LOCK),
                ),
                (
                    "4: -> FLOCK  ADVISORY  WRITE 63539 103:02:28439 0 EOF",
                    None,
                ),
                ("4: FLOCK  ADVISORY  READ 63539 103:02:28439 0 EOF", None),
                ("4: POSIX  ADVISORY  WRITE 63539 103:02:28439 128 128", None),
                ("4: FLOCK  ADVISORY  WRITE", None),
                ("", None),
            ] {
                assert_eq!(lock(line), expected, "{line}");
            }
        }

        #[test]
        fn a_file_with_the_same_number_on_another_disk_is_another_file() {
            assert_eq!(holder(&[LOCK], makedev(0x103, 2), 28_439), Some(63_539));
            assert_eq!(holder(&[LOCK], makedev(0x103, 1), 28_439), None);
            assert_eq!(holder(&[LOCK], makedev(0x103, 2), 28_440), None);
        }

        #[test]
        fn a_lock_that_the_list_leaves_out_is_found_with_its_holder() {
            let file = tempfile::NamedTempFile::new().unwrap();
            let metadata = file.as_file().metadata().unwrap();
            let own = std::process::id();
            assert!(everybody().contains(&own));
            let locked = || locked_by(own, &[(0, 0), (metadata.dev(), metadata.ino())]);
            assert_eq!(locked(), []);
            file.as_file().lock().unwrap();
            assert_eq!(locked(), [(metadata.dev(), metadata.ino())]);
        }

        #[test]
        fn a_list_that_leaves_a_lock_out_closes_nothing() {
            let file = tempfile::NamedTempFile::new().unwrap();
            let metadata = file.as_file().metadata().unwrap();
            let own = std::process::id();
            let thread = Uuid::from_u128(1);
            let without_it = |ask: &Ask| {
                let there = vec![(thread, metadata.dev(), metadata.ino())];
                held_by_list(there, &[], ask).get(&thread).copied()
            };
            let known = Ask::Holders([(thread, own)].into());
            file.as_file().lock().unwrap();
            for ask in [&known, &Ask::Everybody] {
                assert_eq!(without_it(ask), Some(Held::By(Some(own))), "{ask:?}");
            }
            file.as_file().unlock().unwrap();
            for ask in [&known, &Ask::Everybody] {
                assert_eq!(without_it(ask), Some(Held::Nobody), "{ask:?}");
            }
        }

        #[test]
        fn a_program_is_asked_when_the_list_names_another_device() {
            let file = tempfile::NamedTempFile::new().unwrap();
            let metadata = file.as_file().metadata().unwrap();
            let listed = Lock {
                process: std::process::id(),
                device: (0xfff, 0xfff),
                inode: metadata.ino(),
            };
            let holder = || holder(&[listed], metadata.dev(), metadata.ino());
            // It has the file open, and does not hold its lock.
            assert_eq!(holder(), None);
            file.as_file().lock().unwrap();
            assert_eq!(holder(), Some(std::process::id()));
        }
    }
}

/// Windows keeps every other program from reading what is locked. So trying to read tells, and takes nothing.
#[cfg(windows)]
mod system {
    use std::{
        collections::BTreeMap,
        fs::File,
        io::{ErrorKind, Read as _},
        path::PathBuf,
    };

    use uuid::Uuid;

    use super::{Ask, Held, refused};
    use crate::CannotSee;

    /// `ERROR_LOCK_VIOLATION` of Windows.
    const LOCKED: i32 = 33;

    /// The file itself says it, so there is nobody to `_ask`.
    pub(super) fn held(
        files: Vec<(Uuid, PathBuf)>,
        _ask: &Ask,
    ) -> Result<BTreeMap<Uuid, Held>, CannotSee> {
        let mut found = BTreeMap::new();
        for (thread, file) in files {
            // Rust opens a file so that others can read, write and delete it meanwhile.
            match File::open(file).and_then(|mut file| file.read(&mut [0])) {
                Ok(_read) => {
                    found.insert(thread, Held::Nobody);
                }
                Err(why) if why.raw_os_error() == Some(LOCKED) => {
                    found.insert(thread, Held::By(None));
                }
                // It went after the folder was listed.
                Err(why) if why.kind() == ErrorKind::NotFound => {}
                Err(why) => return Err(refused(&why)),
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_threads_own_lock_counts() {
        let thread = "01a2c77b-6110-7532-8069-9fe69b8320c8";
        let of = |name: &str| thread_of(Path::new(name)).map(|thread| thread.to_string());
        assert_eq!(of(&format!("{thread}.lock")).as_deref(), Some(thread));
        for name in [
            ".coordination.lock".to_owned(),
            thread.to_owned(),
            format!("{thread}.lock.tmp"),
            format!("{}.lock", thread.to_uppercase()),
            format!("{}.lock", thread.replace('-', "")),
            "notes.lock".to_owned(),
        ] {
            assert_eq!(of(&name), None, "{name}");
        }
    }
}
