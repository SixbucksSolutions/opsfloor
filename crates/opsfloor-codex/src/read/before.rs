//! Finds the file that another one of the same thread goes on from.
//!
//! When a person goes back to an earlier message, Codex begins a new file for the thread, without the lines before that message. Its first line says
//! where those are: in the file with the ID in `history_base`, up to a line (tried and read in Codex's source at 0.180.0 on 2026-12-30).

use std::{
    fs,
    path::{Path, PathBuf},
};

use jiff::{Timestamp, ToSpan as _, tz::TimeZone};
use uuid::Uuid;

/// Where the lines before a file's own ones are.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Base {
    /// The ID at the end of that file's name. For the first file of a thread it is the thread's own.
    pub(super) file: String,
    /// The first line of that file that does not belong to the thread anymore.
    pub(super) end: u64,
}

/// The file that `later` goes on from, in either form. `None` when it is not there.
///
/// Its folder is that of the day on which it was made, in the time zone that the computer had then. The ID says the moment, and nothing says the zone,
/// so the days beside it are looked at too.
pub(super) fn file_of(later: &Path, base: &Base) -> Option<PathBuf> {
    let id = id_of(&base.file)?;
    // It was made before the one that names it. So no chain of files can go around in a circle.
    if id_at_end(later)? <= id {
        return None;
    }
    let sessions = later.ancestors().nth(4)?;
    let (seconds, _) = id.get_timestamp()?.to_unix();
    let day = Timestamp::from_second(i64::try_from(seconds).ok()?)
        .ok()?
        .to_zoned_datetime(TimeZone::UTC)
        .date();
    [0_i64, 1, -1].into_iter().find_map(|days| {
        let day = day.checked_add(days.days()).ok()?;
        let folder = sessions
            .join(format!("{:04}", day.year()))
            .join(format!("{:02}", day.month()))
            .join(format!("{:02}", day.day()));
        fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|file| id_at_end(file) == Some(id))
    })
}

/// The ID that tells a thread's file from every other one, which is the last in its name.
fn id_at_end(file: &Path) -> Option<Uuid> {
    let name = file.file_name()?.to_str()?;
    let name = name.strip_suffix(".zst").unwrap_or(name);
    let name = name.strip_suffix(".jsonl")?;
    id_of(name.get(name.len().checked_sub(36)?..)?)
}

fn id_of(text: &str) -> Option<Uuid> {
    Uuid::try_parse(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "01a2c84f-4b23-7c71-8eec-64ef32411d0c";
    const SECOND: &str = "01a2c84f-61c4-7311-ba89-40f61a5a15b7";
    const THIRD: &str = "01a2c84f-7000-7311-ba89-40f61a5a15b7";

    #[test]
    fn only_a_file_that_was_made_before_is_an_older_one() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("sessions/2026/12/30");
        fs::create_dir_all(&folder).unwrap();
        let [first, second, third] = [
            FIRST.to_owned(),
            format!("{FIRST}_{SECOND}"),
            format!("{FIRST}_{THIRD}"),
        ]
        .map(|name| folder.join(format!("rollout-2026-12-30T13-56-09-{name}.jsonl")));
        for file in [&first, &second, &third] {
            fs::write(file, "").unwrap();
        }
        let of = |later: &Path, file: &str| {
            let file = file.to_owned();
            file_of(later, &Base { file, end: 3 })
        };
        assert_eq!(of(&second, FIRST), Some(first));
        assert_eq!(of(&third, SECOND), Some(second.clone()));
        // Whoever follows one of these would go around in a circle
        assert_eq!(of(&second, SECOND), None);
        assert_eq!(of(&second, THIRD), None);
    }
}
