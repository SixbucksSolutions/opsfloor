//! Which turns are over because their thread was opened again.
//!
//! Codex writes nothing when it opens a thread. So a turn that a kill broke off has no end on file until the next message, and looks open
//! (tried on 2026-12-30 with Codex 0.180.0 on Linux: the recording `killed` of `#0081`).

use jiff::{SignedDuration, Timestamp};

/// How long before the report that a thread was opened its first turn can have begun. A new chat's turn began about 0.02 seconds after its lock.
/// The report of that comes 0.1 seconds later, and up to about 1.1 seconds on Windows, when a program that runs already opens a chat whose lock file
/// was left behind (1.06 measured by `#0083` on 2026-12-30).
pub const OPENED_WITHIN: SignedDuration = SignedDuration::from_secs(2);

/// What is known of how a thread came to be open.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Opening {
    /// When the thread was last seen to close, by the report of that.
    pub closed_at: Option<Timestamp>,
    /// When it was last seen to open, by the report of that. `None` when it was open already at the first look.
    pub opened_at: Option<Timestamp>,
    /// When the program began that has it open. `None` where the system does not say who holds the lock, as on Windows.
    pub program_began_at: Option<Timestamp>,
}

impl Opening {
    /// Every turn that began before this moment is over. `None` when nothing is known, and then a turn that a kill broke off looks open.
    ///
    /// For [`Thread::end_turns_from_before`](crate::thread::Thread::end_turns_from_before).
    #[must_use]
    pub fn turns_over_before(&self) -> Option<Timestamp> {
        let opened = self
            .opened_at
            .map(|at| at.saturating_sub(OPENED_WITHIN).unwrap_or(at));
        match (self.closed_at, opened) {
            // When another program takes a thread over, both reports come together, and its first turn can have begun before them.
            (Some(closed), Some(opened)) if self.opened_at >= self.closed_at => {
                Some(closed.min(opened))
            }
            // It closed after it was opened, and nobody has it open.
            (Some(closed), _) => Some(closed),
            (None, Some(opened)) => Some(opened),
            (None, None) => self.program_began_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: i64) -> Timestamp {
        Timestamp::from_millisecond(1_800_000_000_000 + milliseconds).unwrap()
    }

    #[test]
    fn the_surest_of_what_is_known_counts() {
        let over = |closed: Option<i64>, opened: Option<i64>, program: Option<i64>| {
            Opening {
                closed_at: closed.map(at),
                opened_at: opened.map(at),
                program_began_at: program.map(at),
            }
            .turns_over_before()
        };
        // It was seen to close, and to open much later.
        assert_eq!(over(Some(5000), Some(90_000), Some(80_000)), Some(at(5000)));
        // Another program took it over, and may have begun a turn before the two reports.
        assert_eq!(over(Some(5000), Some(5000), None), Some(at(3000)));
        // It is closed now.
        assert_eq!(over(Some(5000), Some(1000), None), Some(at(5000)));
        assert_eq!(over(Some(5000), None, None), Some(at(5000)));
        assert_eq!(over(None, Some(5000), Some(100)), Some(at(3000)));
        assert_eq!(over(None, None, Some(100)), Some(at(100)));
        assert_eq!(over(None, None, None), None);
    }

    /// As on Windows, when a program that runs already opens a chat whose lock file was left behind.
    #[test]
    fn a_turn_goes_on_when_its_opening_is_reported_late() {
        let opened = 10_000;
        let first_turn = at(opened + 20);
        for closed_at in [None, Some(at(3000)), Some(at(opened + 1100))] {
            let opening = Opening {
                closed_at,
                opened_at: Some(at(opened + 1100)),
                program_began_at: None,
            };
            assert!(opening.turns_over_before().unwrap() <= first_turn);
        }
    }
}
