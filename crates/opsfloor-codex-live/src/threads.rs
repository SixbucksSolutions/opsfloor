//! Makes reports of what one look after the other saw.

use std::collections::{BTreeMap, BTreeSet};

use tokio::time::Instant;
use uuid::Uuid;

use crate::{
    Ending, Missing, OpenThread, Report, SETTLES_WITHIN,
    look::{Ask, Held, Seen},
};

/// What was reported.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Reported {
    /// Nothing that still holds.
    #[default]
    Nothing,
    Missing(Missing),
    /// The threads in [`Threads::open`].
    Threads,
}

/// Which threads are open.
#[derive(Debug, Default)]
pub(crate) struct Threads {
    reported: Reported,
    /// Each open thread with its holder.
    open: BTreeMap<Uuid, Option<u32>>,
    /// What the last look saw of a thread, and since when, where that is not what [`Self::open`] says.
    doubts: BTreeMap<Uuid, (Option<Held>, Instant)>,
}

impl Threads {
    /// Whether what was seen has to last a little longer before it counts.
    pub(crate) fn is_unsettled(&self) -> bool {
        !self.doubts.is_empty()
    }

    /// The programs whose end matters.
    pub(crate) fn holders(&self) -> BTreeSet<u32> {
        let doubted = self.doubts.values().filter_map(|(held, _)| match held {
            Some(Held::By(process)) => *process,
            Some(Held::Nobody) | None => None,
        });
        self.open
            .values()
            .copied()
            .flatten()
            .chain(doubted)
            .collect()
    }

    /// Whom the next look has to ask. The first report says of every thread whether it is open, so nobody may be missed then. Later,
    /// one that is missed at its opening is seen by the looks right after that.
    pub(crate) fn whom_to_ask(&self) -> Ask {
        if self.reported != Reported::Threads {
            return Ask::Everybody;
        }
        let open = self.open.iter();
        Ask::Holders(
            open.filter_map(|(&thread, &process)| Some((thread, process?)))
                .collect(),
        )
    }

    /// Nothing from before counts anymore.
    pub(crate) fn forget(&mut self) {
        *self = Self::default();
    }

    /// Takes in what a look at `now` saw.
    pub(crate) fn take(
        &mut self,
        seen: &Seen,
        now: Instant,
        has_ended: impl Fn(u32) -> bool,
    ) -> Vec<Report> {
        let locks = match seen {
            Seen::Locks(locks) => locks,
            Seen::Missing(what) => {
                let what = Reported::Missing(*what);
                if self.reported == what {
                    return Vec::new();
                }
                self.forget();
                self.reported = what;
                return match what {
                    Reported::Missing(what) => vec![Report::Missing(what)],
                    Reported::Nothing | Reported::Threads => Vec::new(),
                };
            }
        };
        let mut reports = Vec::new();
        let threads: BTreeSet<Uuid> = locks
            .keys()
            .chain(self.open.keys())
            .chain(self.doubts.keys())
            .copied()
            .collect();
        for thread in threads {
            let held = locks.get(&thread).copied();
            let before = self.open.get(&thread).copied();
            let after = match held {
                Some(Held::By(process)) => Some(process),
                Some(Held::Nobody) | None => None,
            };
            if before == after {
                self.doubts.remove(&thread);
                continue;
            }
            let ended = before.flatten().is_some_and(&has_ended);
            // Codex clears a file away only after it let go of the lock, and a program that has ended holds none.
            let is_sure = after.is_none() && (held.is_none() || ended);
            let since = match self.doubts.get(&thread) {
                Some((last, since)) if *last == held => *since,
                _ => now,
            };
            if !is_sure && now.duration_since(since) < SETTLES_WITHIN {
                self.doubts.insert(thread, (held, since));
                continue;
            }
            self.doubts.remove(&thread);
            if let Some(process) = before {
                self.open.remove(&thread);
                let ending = match held {
                    None => Ending::LetGo,
                    Some(_) if ended => Ending::ProgramEnded,
                    // Its program was watched, and goes on.
                    Some(_) if process.is_some() => Ending::LetGo,
                    Some(_) => Ending::Unknown,
                };
                reports.push(Report::Closed { thread, ending });
            }
            if let Some(process) = after {
                self.open.insert(thread, process);
                reports.push(Report::Opened(OpenThread { thread, process }));
            }
        }
        if self.reported == Reported::Threads {
            return reports;
        }
        // The first report has to be whole. So it waits until there is no doubt about any thread.
        if self.is_unsettled() {
            return Vec::new();
        }
        self.reported = Reported::Threads;
        vec![Report::Snapshot(
            self.open
                .iter()
                .map(|(&thread, &process)| OpenThread { thread, process })
                .collect(),
        )]
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FIRST: Uuid = Uuid::from_u128(1);
    const SECOND: Uuid = Uuid::from_u128(2);
    const PROGRAM: Option<u32> = Some(7);
    const OTHER: Option<u32> = Some(8);

    fn locks<const N: usize>(locks: [(Uuid, Held); N]) -> Seen {
        Seen::Locks(locks.into())
    }

    fn opened(thread: Uuid, process: Option<u32>) -> Report {
        Report::Opened(OpenThread { thread, process })
    }

    fn closed(thread: Uuid, ending: Ending) -> Report {
        Report::Closed { thread, ending }
    }

    /// Takes in one look after the other, and gives what is said at each. The moments are in milliseconds.
    fn say(threads: &mut Threads, start: Instant, looks: &[(u64, Seen)]) -> Vec<Vec<Report>> {
        let at = |moment| start + Duration::from_millis(moment);
        looks
            .iter()
            .map(|(moment, seen)| threads.take(seen, at(*moment), |_| false))
            .collect()
    }

    /// One that has reported `FIRST` as open.
    fn with_first(process: Option<u32>) -> (Threads, Instant) {
        let mut threads = Threads::default();
        let start = Instant::now();
        let first = || locks([(FIRST, Held::By(process))]);
        let said = say(&mut threads, start, &[(0, first()), (100, first())]);
        let thread = OpenThread {
            thread: FIRST,
            process,
        };
        assert_eq!(said, [vec![], vec![Report::Snapshot(vec![thread])]]);
        (threads, start + Duration::from_millis(100))
    }

    #[test]
    fn a_folder_with_no_lock_that_is_held_is_told_at_once() {
        let mut threads = Threads::default();
        let left = locks([(FIRST, Held::Nobody)]);
        let said = say(
            &mut threads,
            Instant::now(),
            &[(0, left.clone()), (1, left)],
        );
        assert_eq!(said, [vec![Report::Snapshot(vec![])], vec![]]);
    }

    #[test]
    fn a_lock_that_is_taken_for_a_moment_opens_nothing() {
        let (mut threads, start) = with_first(PROGRAM);
        let with = |second| locks([(FIRST, Held::By(PROGRAM)), (SECOND, second)]);
        let looks = [
            (0, with(Held::By(OTHER))),
            (90, with(Held::Nobody)),
            (150, with(Held::By(OTHER))),
            (240, with(Held::By(OTHER))),
            (250, with(Held::By(OTHER))),
        ];
        let said = say(&mut threads, start, &looks);
        assert_eq!(
            said,
            [vec![], vec![], vec![], vec![], vec![opened(SECOND, OTHER)]]
        );
        assert!(!threads.is_unsettled());
    }

    #[test]
    fn a_lock_that_is_missed_once_closes_nothing() {
        let (mut threads, start) = with_first(PROGRAM);
        let missed = locks([(FIRST, Held::Nobody)]);
        let there = locks([(FIRST, Held::By(PROGRAM))]);
        let said = say(&mut threads, start, &[(0, missed), (50, there)]);
        assert_eq!(said, [vec![], vec![]]);
        assert!(!threads.is_unsettled());
    }

    #[test]
    fn a_file_that_goes_closes_at_once() {
        let (mut threads, start) = with_first(PROGRAM);
        let said = say(&mut threads, start, &[(0, locks([]))]);
        assert_eq!(said, [vec![closed(FIRST, Ending::LetGo)]]);
    }

    #[test]
    fn a_file_that_stays_says_how_it_was_closed_as_far_as_that_is_known() {
        let left = locks([(FIRST, Held::Nobody)]);
        // Its program has ended.
        let (mut threads, start) = with_first(PROGRAM);
        let said = threads.take(&left, start, |process| Some(process) == PROGRAM);
        assert_eq!(said, [closed(FIRST, Ending::ProgramEnded)]);
        // Its program goes on, and a system that does not say who it was.
        for (process, ending) in [(PROGRAM, Ending::LetGo), (None, Ending::Unknown)] {
            let (mut threads, start) = with_first(process);
            let said = say(
                &mut threads,
                start,
                &[(0, left.clone()), (100, left.clone())],
            );
            assert_eq!(said, [vec![], vec![closed(FIRST, ending)]]);
        }
    }

    #[test]
    fn a_thread_that_another_program_took_over_is_closed_and_opened() {
        let (mut threads, start) = with_first(PROGRAM);
        let taken = locks([(FIRST, Held::By(OTHER))]);
        assert_eq!(threads.take(&taken, start, |_| false), []);
        assert_eq!(threads.holders(), [7, 8].into());
        let later = start + SETTLES_WITHIN;
        let said = threads.take(&taken, later, |process| Some(process) == PROGRAM);
        assert_eq!(
            said,
            [closed(FIRST, Ending::ProgramEnded), opened(FIRST, OTHER)]
        );
        assert_eq!(threads.holders(), [8].into());
    }

    #[test]
    fn what_is_missing_is_told_once_and_everything_after_it() {
        let (mut threads, start) = with_first(PROGRAM);
        let there = locks([(FIRST, Held::By(PROGRAM))]);
        let looks = [
            (0, Seen::Missing(Missing::Home)),
            (1, Seen::Missing(Missing::Home)),
            (2, Seen::Missing(Missing::Locks)),
            (3, there.clone()),
            (103, there),
        ];
        let thread = OpenThread {
            thread: FIRST,
            process: PROGRAM,
        };
        assert_eq!(
            say(&mut threads, start, &looks),
            [
                vec![Report::Missing(Missing::Home)],
                vec![],
                vec![Report::Missing(Missing::Locks)],
                vec![],
                vec![Report::Snapshot(vec![thread])],
            ]
        );
    }
}
