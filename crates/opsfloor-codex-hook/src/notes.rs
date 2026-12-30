//! The folder with the notes.

use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::Timestamp;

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

    /// Takes away what the start of a turn shows to be over, so that notes do not pile up, and all that are older than [`KEPT_FOR`]. After a
    /// note of the kind [`Kind::Asks`] it does nothing, since a prompt has no time for it.
    ///
    /// A prompt that still waits MUST NOT go, since nobody would be called then. One that stays too long does no harm: its thread's file says
    /// whether it is over. So a prompt goes only when a note of an earlier turn came after it. The turn that a prompt names MUST NOT be used: a
    /// script in the background asks in a later turn under the name of the one in which it began.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read. A note that cannot be taken away stays until the next time.
    pub fn tidy_after(&self, newest: &Note) -> io::Result<()> {
        if newest.kind == Kind::Asks {
            return Ok(());
        }
        let notes = self.read()?;
        let earlier = in_an_earlier_turn(&notes, newest);
        for old in notes {
            if is_over(&old, newest, earlier) {
                // Another run may have been faster, and a later one tries again.
                drop(fs::remove_file(self.folder.join(old.to_string())));
            }
        }
        Ok(())
    }
}

/// The last moment at which this thread is known to have been in an earlier turn than the newest note's. All that it asked before is over.
///
/// Codex waits for the hook of a message inside of that message's turn, and stops the hook when the turn is broken off (read in its source at
/// 0.180.0). So the note of another turn's message was made while that turn ran, and the present one began later. The newest note itself says less:
/// its turn began before it, and a script in the background can have asked in between.
fn in_an_earlier_turn(notes: &[Note], newest: &Note) -> Option<Timestamp> {
    notes
        .iter()
        .filter(|old| old.kind != Kind::Asks && old.thread() == newest.thread())
        .filter(|old| old.at < newest.at)
        .filter(|old| {
            old.turn
                .zip(newest.turn)
                .is_some_and(|(old, new)| old != new)
        })
        .map(|old| old.at)
        .max()
}

/// Whether the newest note, which is no prompt, makes this one needless.
fn is_over(old: &Note, newest: &Note, earlier: Option<Timestamp>) -> bool {
    if old.at >= newest.at {
        return false;
    }
    if newest.at.duration_since(old.at).unsigned_abs() > KEPT_FOR {
        return true;
    }
    if old.thread() != newest.thread() {
        return false;
    }
    // Of the messages of one turn, the last one says all that the next turn needs.
    earlier.is_some_and(|earlier| old.at < earlier)
        || (old.kind != Kind::Asks && old.turn == newest.turn)
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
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
    fn a_prompt_goes_when_an_earlier_turn_has_begun_after_it() {
        let first = note(Kind::Turn, SECOND * 5, 1, 10);
        let call = note(Kind::Asks, SECOND * 4, 1, 10);
        let second = note(Kind::Turn, SECOND * 3, 1, 11);
        let third = note(Kind::Turn, Duration::ZERO, 1, 12);
        assert_eq!(left(&[first, call, second]), [first, call, second]);
        assert_eq!(left(&[first, call, second, third]), [second, third]);
    }

    /// It names the turn in which it began, and not the one that it asks in.
    #[test]
    fn a_prompt_of_a_script_in_the_background_outlives_a_message() {
        let first = note(Kind::Turn, SECOND * 4, 1, 10);
        let second = note(Kind::Turn, SECOND * 3, 1, 11);
        let call = note(Kind::Asks, SECOND * 2, 1, 10);
        let message = note(Kind::Turn, SECOND, 1, 11);
        assert_eq!(
            left(&[first, second, call, message]),
            [first, call, message]
        );
        // The turn after that is not enough to tell, and the next one is.
        let third = note(Kind::Turn, Duration::ZERO, 1, 12);
        assert_eq!(
            left(&[first, second, call, message, third]),
            [message, third]
        );
    }

    /// The turn begins before the hook of its message has heard, and a script can ask in between.
    #[test]
    fn a_prompt_from_just_before_the_note_of_its_turn_stays() {
        let first = note(Kind::Turn, SECOND * 3, 1, 10);
        let call = note(Kind::Asks, SECOND * 2, 1, 10);
        let second = note(Kind::Turn, SECOND, 1, 11);
        let message = note(Kind::Turn, Duration::ZERO, 1, 11);
        assert_eq!(left(&[first, call, second]), [first, call, second]);
        assert_eq!(
            left(&[first, call, second, message]),
            [first, call, message]
        );
    }

    #[test]
    fn without_the_name_of_a_turn_no_prompt_goes() {
        let nameless = |note| Note { turn: None, ..note };
        let first = nameless(note(Kind::Turn, SECOND * 3, 1, 10));
        let call = note(Kind::Asks, SECOND * 2, 1, 10);
        let second = nameless(note(Kind::Turn, SECOND, 1, 11));
        let third = note(Kind::Turn, Duration::ZERO, 1, 12);
        assert_eq!(
            left(&[first, call, second, third]),
            [first, call, second, third]
        );
    }

    #[test]
    fn a_thousand_turns_do_not_leave_a_thousand_notes() {
        let home = tempfile::tempdir().unwrap();
        let folder = Notes::within(home.path());
        for turn in 0..1000_u16 {
            let before = SECOND * (2 * (1000 - u32::from(turn)));
            let begins = note(Kind::Turn, before, 1, turn.into());
            let asks = note(
                Kind::Asks,
                before.checked_sub(SECOND).unwrap(),
                1,
                turn.into(),
            );
            for note in [begins, asks] {
                folder.leave(&note).unwrap();
                folder.tidy_after(&note).unwrap();
            }
        }
        // Those of the last two turns.
        assert_eq!(folder.read().unwrap().len(), 4);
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
        // Nor does any later turn of the chat end what its subagent asked.
        let next = note(Kind::Turn, Duration::ZERO, 1, 12);
        let turn = note(Kind::Turn, SECOND / 2, 1, 11);
        let all = [other, subagents, turn, next];
        assert_eq!(left(&all), all);
    }

    /// It says nothing about the turns of this one, whose own next message comes while the prompt can still wait.
    #[test]
    fn a_message_in_another_chat_ends_no_prompt() {
        let first = note(Kind::Turn, SECOND * 4, 1, 10);
        let call = note(Kind::Asks, SECOND * 3, 1, 10);
        let elsewhere = note(Kind::Turn, SECOND * 2, 2, 20);
        let second = note(Kind::Turn, Duration::ZERO, 1, 11);
        let all = [first, call, elsewhere, second];
        assert_eq!(left(&all), all);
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
