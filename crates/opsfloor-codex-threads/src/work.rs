//! The one loop that hears the news, sends the reports and the heartbeat. So when it hangs, it falls silent.
//!
//! It never waits for the disk itself: a look and each read run elsewhere, and what they find is news like any other.

use std::{
    collections::BTreeMap,
    convert::Infallible,
    future::pending,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use opsfloor_codex::read::Open;
use opsfloor_codex_hook::Notes;
use opsfloor_codex_live::{LiveThreads, Report as Live, SPEAKS_EVERY};
use opsfloor_core::{
    floor::Now,
    source::{Facts, FloorClosed, Report, Reporter},
};
use tokio::{
    task::{JoinHandle, spawn_blocking},
    time::{Instant, sleep, sleep_until},
};
use tracing::{info, warn};

use crate::{
    READS_AGAIN_EVERY, READS_WITHIN,
    chats::{Agents, Chats},
    files::Name,
    look::{Desk, Order, Seen},
    program,
    reading::Reading,
    watches::{Inbox, Judge, Watches},
};

/// Codex writes several lines at a time. One read then does for all.
const GATHERS_FOR: Duration = Duration::from_millis(5);

/// How soon it is tried again to see what could not be seen.
const TRIES_AGAIN_EVERY: Duration = Duration::from_secs(5);

/// Everything is looked at again this often, in case some news was lost.
const LOOKS_AGAIN_EVERY: Duration = Duration::from_secs(10);

/// How long nothing may be heard of which threads are open. More than twice as long as that is due.
const HEARS_WITHIN: Duration = Duration::from_secs(25);

const _: () = assert!(HEARS_WITHIN.as_secs() > 2 * SPEAKS_EVERY.as_secs());

/// Watches the agents of Codex until nobody reads the reports.
pub(crate) async fn watch(home: PathBuf, notes: Option<Notes>, open: Open, reporter: &Reporter) {
    let live = LiveThreads::watch(home.clone());
    let judge = Judge::new(&home, notes.as_ref().map(Notes::folder));
    let inbox = Arc::new(Inbox::new(judge));
    let floor = Floor {
        reporter,
        told: None,
        is_due: false,
    };
    let work = Work {
        look: Look {
            desk: Some(desk(&home, notes.as_ref(), &inbox)),
            runs: None,
        },
        reading: Reading::new(open),
        chats: Chats::default(),
        sight: Sight::default(),
        home,
        notes,
        live,
        inbox,
    };
    let Err(FloorClosed) = work.go(floor).await;
}

fn desk(home: &Path, notes: Option<&Notes>, inbox: &Arc<Inbox>) -> Desk {
    let watches = Watches::new(home, Arc::clone(inbox));
    Desk::new(home.to_path_buf(), notes.cloned(), watches)
}

/// What the floor was told.
#[derive(Debug)]
struct Floor<'a> {
    reporter: &'a Reporter,
    /// `None` before the first report, and after it could not see. What is said next is everything.
    told: Option<BTreeMap<String, Facts>>,
    /// Whether a sign of life is due.
    is_due: bool,
}

impl Floor<'_> {
    async fn tell(&mut self, agents: BTreeMap<String, Facts>) -> Result<(), FloorClosed> {
        let reports = match &self.told {
            None => vec![Report::Snapshot(agents.values().cloned().collect())],
            Some(told) => changes(told, &agents),
        };
        self.told = Some(agents);
        if reports.is_empty() && self.is_due {
            self.reporter.send(Report::Heartbeat).await?;
        }
        self.is_due = false;
        for report in reports {
            self.reporter.send(report).await?;
        }
        Ok(())
    }
}

/// What to say so that somebody who knows the old agents knows the new ones. A session comes before its subagents and leaves after them, since the
/// floor has no place for one without its session.
fn changes(old: &BTreeMap<String, Facts>, new: &BTreeMap<String, Facts>) -> Vec<Report> {
    let (sessions_left, left): (Vec<_>, Vec<_>) = old
        .iter()
        .filter(|(id, _)| !new.contains_key(*id))
        .map(|(_, facts)| facts)
        .partition(|facts| facts.kind.session().is_none());
    let (sessions, others): (Vec<_>, Vec<_>) = new
        .iter()
        .filter(|(id, facts)| old.get(*id) != Some(facts))
        .map(|(_, facts)| facts)
        .partition(|facts| facts.kind.session().is_none());
    let left = left.into_iter().chain(sessions_left);
    let changed = sessions.into_iter().chain(others);
    left.map(|facts| Report::Gone(facts.key.clone()))
        .chain(changed.map(|facts| Report::Changed(Box::new(facts.clone()))))
        .collect()
}

/// Who looks at the folders.
#[derive(Debug)]
struct Look {
    /// It is away while it looks.
    desk: Option<Desk>,
    runs: Option<Runs>,
}

/// A look that runs.
#[derive(Debug)]
struct Runs {
    from: Instant,
    done: JoinHandle<(Desk, Option<Seen>)>,
}

impl Look {
    /// Begins a look, unless one runs.
    fn begin(&mut self, order: Order, from: Instant) {
        if let Some(mut desk) = self.desk.take() {
            let done = spawn_blocking(move || {
                let seen = desk.look(&order);
                (desk, seen)
            });
            self.runs = Some(Runs { from, done });
        }
    }

    /// Waits for the look that runs, and says when it began and what it saw.
    async fn next(&mut self) -> (Instant, Option<Seen>) {
        let Some(runs) = &mut self.runs else {
            return pending().await;
        };
        let from = runs.from;
        let looked = (&mut runs.done).await;
        self.runs = None;
        let Ok((desk, seen)) = looked else {
            // It broke, and took the desk with it.
            return (from, None);
        };
        self.desk = Some(desk);
        (from, seen)
    }
}

/// What is known of whether anything can be seen.
#[derive(Debug, Default)]
struct Sight {
    /// Whether it is known which threads are open.
    knows_open: bool,
    /// When that was last heard.
    heard_at: Option<Instant>,
    /// When to look again after the folders of the threads could not be read or watched. `None` when they can.
    blind_until: Option<Instant>,
    /// Since when all of it can be seen. `None` while something cannot.
    clear_since: Option<Instant>,
}

struct Work {
    home: PathBuf,
    notes: Option<Notes>,
    live: LiveThreads,
    inbox: Arc<Inbox>,
    look: Look,
    reading: Reading,
    chats: Chats,
    sight: Sight,
}

impl Work {
    async fn go(mut self, mut floor: Floor<'_>) -> Result<Infallible, FloorClosed> {
        let mut read_again = Instant::now();
        let mut look_again = Instant::now() + LOOKS_AGAIN_EVERY;
        loop {
            let now = Now::read();
            if now.instant >= look_again {
                look_again = now.instant + LOOKS_AGAIN_EVERY;
                self.chats.look_again(now);
            }
            if cfg!(windows) && now.instant >= read_again {
                // Windows does not say that a file grows while its writer has it open (measured on 2026-12-30 on Windows Server 2025).
                read_again = now.instant + READS_AGAIN_EVERY;
                self.chats.read_again(now);
            }
            self.chats.keep_up(now);
            self.begin_look(now);
            self.reading.keep(|id| self.chats.is_known(id));
            for read in self.chats.reads(now) {
                self.reading.begin(read);
            }

            let agents = self.chats.agents(now);
            let mut next = look_again;
            if cfg!(windows) {
                next = next.min(read_again);
            }
            next = agents.next.map_or(next, |at| next.min(at));
            next = self.changes_at(now.instant).map_or(next, |at| next.min(at));
            if !self.sees(now.instant) {
                self.sight.clear_since = None;
                floor.told = None;
                self.wait(&mut floor, next).await;
                continue;
            }
            if self.sight.clear_since.is_none() {
                self.sight.clear_since = Some(now.instant);
                next = next.min(now.instant + READS_WITHIN);
            }
            if floor.told.is_some() || self.is_whole(&agents, now.instant) {
                floor.tell(agents.all).await?;
            }
            self.wait(&mut floor, next).await;
        }
    }

    /// Whether what is known holds now. If not, nothing is said, no heartbeat either: whoever is silent does not look calm.
    fn sees(&self, now: Instant) -> bool {
        let hears = self.sight.knows_open
            && (self.sight.heard_at).is_some_and(|at| now.duration_since(at) < HEARS_WITHIN);
        let hangs = (self.look.runs.as_ref())
            .is_some_and(|runs| now.duration_since(runs.from) >= READS_WITHIN);
        hears && !hangs && (self.sight.blind_until.is_none() || self.chats.is_empty())
    }

    /// When [`Self::sees`] or [`Self::is_whole`] can change with time alone.
    fn changes_at(&self, now: Instant) -> Option<Instant> {
        [
            self.look.runs.as_ref().map(|runs| runs.from + READS_WITHIN),
            self.sight.blind_until,
            self.sight.heard_at.map(|at| at + HEARS_WITHIN),
            self.sight.clear_since.map(|at| at + READS_WITHIN),
        ]
        .into_iter()
        .flatten()
        .filter(|at| *at > now)
        .min()
    }

    /// Whether the first report can be sent. It waits for the look and for every file, and not for ever: a thread that is not read by then is
    /// `unknown`.
    fn is_whole(&self, agents: &Agents, now: Instant) -> bool {
        (!agents.is_settling && self.look.runs.is_none())
            || (self.sight.clear_since)
                .is_some_and(|since| now.duration_since(since) >= READS_WITHIN)
    }

    fn begin_look(&mut self, now: Now) {
        if self.sight.blind_until.is_some_and(|at| at > now.instant) {
            return;
        }
        if self.look.desk.is_some()
            && let Some(order) = self.chats.order()
        {
            self.look.begin(order, now.instant);
        }
    }

    /// Waits for the next piece of news, and takes it in.
    async fn wait(&mut self, floor: &mut Floor<'_>, next: Instant) {
        tokio::select! {
            // In this order, so that no amount of news of the files can hold up what is said of the locks, and the heartbeat with it.
            biased;
            report = self.live.next() => self.hear(report, floor).await,
            (from, seen) = self.look.next() => self.take_look(seen, from),
            done = self.reading.next() => self.chats.take_read(done, Now::read()),
            () = sleep_until(next) => {}
            () = self.inbox.came() => {
                sleep(GATHERS_FOR).await;
                self.take_news();
            }
        }
    }

    async fn hear(&mut self, report: Option<Live>, floor: &mut Floor<'_>) {
        let now = Now::read();
        floor.is_due = true;
        self.sight.heard_at = Some(now.instant);
        match report {
            Some(Live::Snapshot(threads)) => {
                self.sight.knows_open = true;
                self.chats.take_all(&threads, program::began, now);
            }
            Some(Live::Opened(thread)) => {
                let began = thread.process.and_then(program::began);
                self.chats.open(thread, began, now);
            }
            Some(Live::Closed { thread, .. }) => self.chats.close(&thread.to_string(), now),
            // A computer without Codex, or with one that has opened nothing yet. That is no silence.
            Some(Live::Missing(_)) => {
                self.sight.knows_open = true;
                self.chats.take_all(&[], program::began, now);
            }
            Some(Live::Same) => self.chats.hear_the_same(now),
            Some(Live::CannotSee(why)) => {
                self.sight.knows_open = false;
                warn!(%why, "Nobody knows which threads Codex has open. So nothing is reported of them until that can be seen");
            }
            None => {
                self.sight.knows_open = false;
                warn!("The watching of Codex's locks broke, and begins anew");
                sleep(TRIES_AGAIN_EVERY).await;
                self.live = LiveThreads::watch(self.home.clone());
            }
        }
    }

    fn take_look(&mut self, seen: Option<Seen>, from: Instant) {
        let now = Now::read();
        if self.look.desk.is_none() {
            warn!("The looking for the files of Codex's threads broke, and begins anew");
            self.look.desk = Some(desk(&self.home, self.notes.as_ref(), &self.inbox));
        }
        if let Some(seen) = seen {
            if self.sight.blind_until.take().is_some() {
                info!("The files of Codex's threads can be seen again");
                // Whatever came meanwhile was not heard.
                self.chats.read_again(now);
            }
            self.chats.see(seen, from, now);
        } else {
            self.sight.blind_until = Some(now.instant + TRIES_AGAIN_EVERY);
            self.chats.begin_afresh(now);
        }
    }

    fn take_news(&mut self) {
        let now = Now::read();
        let news = self.inbox.take();
        if news.missed {
            self.chats.begin_afresh(now);
        } else if news.folders {
            self.chats.look_again(now);
        }
        for file in news.files {
            if let Some(name) = Name::of(&file) {
                self.chats.written(&name.thread, &file, now);
            }
        }
        if news.notes {
            self.chats.want_notes();
        }
        if news.names {
            self.chats.want_names();
        }
    }
}

#[cfg(test)]
mod tests {
    use opsfloor_codex::{agent, read, thread::Thread};
    use opsfloor_codex_live::OpenThread;
    use opsfloor_core::source::{AgentKind, State};
    use uuid::Uuid;

    use super::*;
    use crate::chats::Done;

    /// All of it can be seen, and one chat is open.
    fn at_work(home: &Path, now: Now) -> Work {
        let inbox = Arc::new(Inbox::new(Judge::new(home, None)));
        let mut work = Work {
            look: Look {
                desk: Some(desk(home, None, &inbox)),
                runs: None,
            },
            reading: Reading::new(Box::new(read::open)),
            chats: Chats::default(),
            sight: Sight {
                knows_open: true,
                heard_at: Some(now.instant),
                ..Sight::default()
            },
            home: home.to_path_buf(),
            notes: None,
            live: LiveThreads::watch(home.to_path_buf()),
            inbox,
        };
        let thread = OpenThread {
            thread: THREAD,
            process: None,
        };
        work.chats.open(thread, None, now);
        work
    }

    const THREAD: Uuid = Uuid::from_u128(1);

    /// Takes every read that is wanted as done, and says how many there were.
    fn read_all(chats: &mut Chats) -> usize {
        let now = Now::read();
        let reads = chats.reads(now);
        let count = reads.len();
        for read in reads {
            let done = Done {
                thread: read.thread,
                visit: read.visit,
                result: Ok(None::<Thread>),
                judged: Vec::new(),
            };
            chats.take_read(done, now);
        }
        count
    }

    fn seen() -> Seen {
        let thread = THREAD.to_string();
        Seen {
            sought: [thread.clone()].into(),
            files: [(thread, PathBuf::from("made-up.jsonl"))].into(),
            ..Seen::default()
        }
    }

    #[tokio::test]
    async fn it_falls_silent_when_nothing_is_heard_of_the_locks() {
        let home = tempfile::tempdir().unwrap();
        let now = Now::read();
        let mut work = at_work(home.path(), now);
        let end = now.instant + HEARS_WITHIN;
        assert!(work.sees(end - Duration::from_millis(1)));
        assert!(!work.sees(end));
        assert_eq!(work.changes_at(now.instant), Some(end), "It wakes up then");
        work.sight.heard_at = None;
        assert!(!work.sees(now.instant));
    }

    #[tokio::test]
    async fn it_falls_silent_when_a_look_hangs() {
        let home = tempfile::tempdir().unwrap();
        let now = Now::read();
        let mut work = at_work(home.path(), now);
        work.look.runs = Some(Runs {
            from: now.instant,
            done: tokio::spawn(pending()),
        });
        let end = now.instant + READS_WITHIN;
        assert!(work.sees(end - Duration::from_millis(1)));
        assert!(!work.sees(end));
        assert_eq!(work.changes_at(now.instant), Some(end), "It wakes up then");
    }

    #[tokio::test]
    async fn after_missed_events_and_a_look_that_failed_it_begins_afresh() {
        let home = tempfile::tempdir().unwrap();
        let now = Now::read();
        let mut work = at_work(home.path(), now);
        assert!(!work.chats.order().unwrap().afresh);
        work.inbox
            .put(Err(notify::Error::generic("Something was missed")));
        work.take_news();
        assert!(work.chats.order().unwrap().afresh);

        work.take_look(None, now.instant);
        assert!(!work.sees(Now::read().instant));
        work.begin_look(Now::read());
        assert!(work.look.runs.is_none(), "It waits before it tries again");
        assert!(work.chats.order().unwrap().afresh);
    }

    #[tokio::test]
    async fn what_was_written_while_it_was_blind_is_read_afterwards() {
        let home = tempfile::tempdir().unwrap();
        let now = Now::read();
        let mut work = at_work(home.path(), now);
        work.take_look(Some(seen()), now.instant);
        assert_eq!(read_all(&mut work.chats), 1);
        work.take_look(Some(seen()), now.instant);
        assert_eq!(read_all(&mut work.chats), 0, "Nothing is new");

        work.take_look(None, now.instant);
        read_all(&mut work.chats);
        // Whatever comes now is not heard.
        work.take_look(Some(seen()), now.instant);
        assert_eq!(read_all(&mut work.chats), 1);
        assert!(work.sees(Now::read().instant));
    }

    /// A later thread has a greater ID, and in these the subagent's is the smaller one.
    #[test]
    fn a_session_comes_before_its_subagents_and_leaves_after_them() {
        let session = Facts::new(agent("b"), AgentKind::Session);
        let kind = AgentKind::Subagent {
            session: agent("b"),
        };
        let subagent = Facts::new(agent("a"), kind);
        let both = BTreeMap::from([
            ("a".to_owned(), subagent.clone()),
            ("b".to_owned(), session.clone()),
        ]);
        let none = BTreeMap::new();
        let came = |facts: &Facts| Report::Changed(Box::new(facts.clone()));
        assert_eq!(changes(&none, &both), [came(&session), came(&subagent)]);
        let left = [agent("a"), agent("b")].map(Report::Gone);
        assert_eq!(changes(&both, &none), left);
        assert_eq!(changes(&both, &both), []);

        let works = Facts {
            state: Some(State::Working),
            ..subagent
        };
        let mut later = both.clone();
        later.insert("a".to_owned(), works.clone());
        assert_eq!(changes(&both, &later), [came(&works)]);
    }
}
