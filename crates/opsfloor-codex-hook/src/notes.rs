//! The folder with the notes.

use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::note::{Kind, Note};

/// How long a note is kept when nothing newer takes its place. A prompt can wait for days while nobody is at the computer.
pub const KEPT_FOR: Duration = Duration::from_hours(30 * 24);

/// The folder with the notes. It need not be there yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notes {
    folder: PathBuf,
}

impl Notes {
    /// `.opsfloor/codex-hook` in the home of this user. `None` when the system does not say where that is.
    ///
    /// It MUST NOT be under `AppData`: the Codex app is a packaged app, and what such an app starts can see another `AppData\Local` than
    /// OpsFloor does.
    #[must_use]
    pub fn of_this_user() -> Option<Self> {
        let home = env::home_dir().filter(|home| home.is_absolute())?;
        Some(Self::within(home.join(".opsfloor").join("codex-hook")))
    }

    /// Another folder, for a test.
    #[must_use]
    pub fn within(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// The folder to watch. Each note comes into it as one new file, and is never changed.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Every note that is there, the oldest first. A file that is no note is passed over.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read. One that is not there gives [`io::ErrorKind::NotFound`]: the hook has never run for this user.
    pub fn read(&self) -> io::Result<Vec<Note>> {
        let mut notes = Vec::new();
        for file in fs::read_dir(&self.folder)? {
            notes.extend(file?.file_name().to_str().and_then(Note::from_name));
        }
        notes.sort_unstable();
        Ok(notes)
    }

    /// Leaves a note, and makes the folder when it is not there.
    ///
    /// # Errors
    ///
    /// When the system does not let it.
    pub fn leave(&self, note: &Note) -> io::Result<()> {
        let file = self.folder.join(note.to_string());
        match File::create_new(&file) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => {
                fs::create_dir_all(&self.folder)?;
                File::create_new(&file)?;
            }
            made => {
                made?;
            }
        }
        Ok(())
    }

    /// Takes away what the start of a turn has made old: the notes of that thread's earlier turns, and all that are older than
    /// [`KEPT_FOR`]. After any other note it does nothing, since a prompt has no time for it.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read. A note that cannot be taken away stays until the next time.
    pub fn tidy_after(&self, newest: &Note) -> io::Result<()> {
        if newest.kind == Kind::Asks {
            return Ok(());
        }
        for old in self.read()? {
            if is_over(&old, newest) {
                // Another run may have been faster, and a later one tries again.
                drop(fs::remove_file(self.folder.join(old.to_string())));
            }
        }
        Ok(())
    }
}

/// Whether the start of a turn makes this note old.
fn is_over(old: &Note, newest: &Note) -> bool {
    if old.at >= newest.at {
        return false;
    }
    if newest.at.duration_since(old.at).unsigned_abs() > KEPT_FOR {
        return true;
    }
    // A person's message can also come in the middle of a turn. Then a prompt of that turn may still be open.
    old.thread() == newest.thread() && (old.kind != Kind::Asks || old.turn != newest.turn)
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};
    use uuid::Uuid;

    use super::*;

    const NOW: i64 = 1_798_643_165_414;

    fn id(number: u128) -> Uuid {
        Uuid::from_u128(number)
    }

    fn note(kind: Kind, before: Duration, chat: u128, turn: u128) -> Note {
        Note {
            at: Timestamp::from_millisecond(NOW).unwrap()
                - SignedDuration::try_from(before).unwrap(),
            kind,
            chat: id(chat),
            subagent: None,
            turn: Some(id(turn)),
            process: 1,
        }
    }

    /// The notes that are left after the last of these came.
    fn left(notes: &[Note]) -> Vec<Note> {
        let home = tempfile::tempdir().unwrap();
        let folder = Notes::within(home.path().join("not/there/yet"));
        for note in notes {
            folder.leave(note).unwrap();
        }
        folder.tidy_after(notes.last().unwrap()).unwrap();
        folder.read().unwrap()
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_new_turn_ends_what_its_thread_left_before() {
        let old_turn = note(Kind::Turn, SECOND * 3, 1, 10);
        let old_call = note(Kind::Asks, SECOND * 2, 1, 10);
        let new_turn = note(Kind::Turn, Duration::ZERO, 1, 11);
        assert_eq!(left(&[old_turn, old_call, new_turn]), [new_turn]);
    }

    #[test]
    fn a_message_during_a_turn_leaves_its_open_prompt() {
        let turn = note(Kind::Turn, SECOND * 3, 1, 10);
        let call = note(Kind::Asks, SECOND * 2, 1, 10);
        let message = note(Kind::Turn, Duration::ZERO, 1, 10);
        assert_eq!(left(&[turn, call, message]), [call, message]);
    }

    #[test]
    fn another_thread_keeps_its_notes() {
        let other = note(Kind::Asks, SECOND * 2, 2, 20);
        let subagents = Note {
            subagent: Some(id(3)),
            ..note(Kind::Asks, SECOND, 1, 30)
        };
        let turn = note(Kind::Turn, Duration::ZERO, 1, 11);
        assert_eq!(left(&[other, subagents, turn]), [other, subagents, turn]);
    }

    #[test]
    fn a_very_old_note_goes_with_the_turn_of_any_thread() {
        let old = note(Kind::Asks, KEPT_FOR + SECOND, 2, 20);
        let younger = note(Kind::Asks, KEPT_FOR.checked_sub(SECOND).unwrap(), 3, 30);
        let turn = note(Kind::Turn, Duration::ZERO, 1, 10);
        assert_eq!(left(&[old, younger, turn]), [younger, turn]);
    }

    #[test]
    fn a_prompt_takes_nothing_away() {
        let old = note(Kind::Turn, KEPT_FOR * 2, 1, 10);
        let call = note(Kind::Asks, Duration::ZERO, 1, 11);
        assert_eq!(left(&[old, call]), [old, call]);
    }

    #[test]
    fn what_is_no_note_is_neither_read_nor_taken_away() {
        let home = tempfile::tempdir().unwrap();
        let stranger = home.path().join("desktop.ini");
        fs::write(&stranger, "text").unwrap();
        let folder = Notes::within(home.path());
        let turn = note(Kind::Turn, Duration::ZERO, 1, 10);
        folder.leave(&turn).unwrap();
        folder.tidy_after(&turn).unwrap();
        assert_eq!(folder.read().unwrap(), [turn]);
        assert!(stranger.exists());
    }

    #[test]
    fn a_folder_that_is_not_there_says_so() {
        let home = tempfile::tempdir().unwrap();
        let why = Notes::within(home.path().join("none")).read().unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::NotFound);
    }
}
