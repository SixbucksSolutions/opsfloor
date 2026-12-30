//! All that is known of the open threads, and the agents that they are.
//!
//! RFC 2119 keywords; the capitals are load-bearing. Nothing in here has a clock, reads a file or waits: `work` hands in each piece of news with its
//! time. News comes in any order: a note before the line that it belongs to, a file before its lock, a review late. So nothing is decided when news
//! comes. [`Chats::agents`] decides everything anew, from all that is known by then.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::ErrorKind,
    mem,
    path::PathBuf,
    time::Duration,
};

use jiff::{SignedDuration, Timestamp};
use opsfloor_codex::{
    agent, link,
    opening::Opening,
    read::{Prompt, Unreadable},
    thread::{
        Asking, Asks as AsksFor, HOOK_SPEAKS_WITHIN, REVIEW_BEGINS_WITHIN, Sort, Thread,
        access_asks_a_person_since, asks_a_person_since, was_reviewed,
    },
};
use opsfloor_codex_hook::{Kind, Note};
use opsfloor_codex_live::OpenThread;
use opsfloor_core::{
    agent::WaitingFor,
    floor::Now,
    source::{AgentKind, Facts, State},
};
use tokio::time::Instant;

use crate::{
    CONFIRMS_WITHIN, PARTS_WITHIN, READS_WITHIN, RETURNS_WITHIN, files,
    look::{Heard, Order, Seen},
};

/// How soon a file that could not be read is read again. It doubles each time, up to [`LONGEST_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_millis(100);
const LONGEST_PAUSE: Duration = Duration::from_secs(10);

/// How much older than its opening a thread has to be to be one that was there before. Such a one has a file, wherever that is.
const WAS_THERE_BEFORE: SignedDuration = SignedDuration::from_mins(1);

/// The visit of a thread whose file is gone. No read has it.
const LOST: u64 = 0;

/// A read that is to be done.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Read {
    pub(crate) thread: String,
    /// Tells the reads of a thread from those before it was opened again, or had another file.
    pub(crate) visit: u64,
    pub(crate) file: PathBuf,
    /// The prompts of which it has to say whether they are over.
    pub(crate) prompts: Vec<Asks>,
}

/// What came of a read.
#[derive(Debug)]
pub(crate) struct Done {
    pub(crate) thread: String,
    pub(crate) visit: u64,
    pub(crate) result: Result<Option<Thread>, Unreadable>,
    /// Each of the prompts, and whether it is over.
    pub(crate) judged: Vec<(Asks, bool)>,
}

/// A prompt that a note tells of.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Asks {
    note: Note,
    /// Since when a person has to answer. That is after the note when Codex's reviewer had it first and failed. What the file said meanwhile is no
    /// answer: Codex holds back what other commands say only while a person is asked.
    asked_at: Timestamp,
}

impl Asks {
    /// The same, for a reader.
    pub(crate) fn prompt(&self) -> Prompt {
        Prompt {
            turn_id: self.note.turn.map(|turn| turn.to_string()),
            asked_at: self.asked_at,
        }
    }
}

/// One thread. Somebody has it open, or it is the reviewer of a thread that somebody has open.
#[derive(Debug)]
struct Chat {
    is_open: bool,
    opening: Opening,
    process: Option<u32>,
    visit: u64,
    /// `None` until one was found.
    file: Option<PathBuf>,
    /// When the file was found to be gone.
    lost_at: Option<Instant>,
    /// When the last look that looked for the file began.
    sought_from: Option<Instant>,
    /// What the file says, with every turn ended that is over because the thread was opened again.
    known: Option<Thread>,
    /// Whether its last turn was ended by that alone. Its file may still say how it ended, or that a review failed.
    is_broken_off: bool,
    /// When the last read that went well began.
    read_from: Option<Instant>,
    /// When the read that runs now began, and since when it was wanted.
    reading: Option<(Instant, Instant)>,
    /// Since when something may be in the file that no read has begun for.
    wanted_since: Option<Instant>,
    /// After a read that failed.
    pause: Duration,
    next_try: Option<Instant>,
    /// The last turn that a person started, and when its hook has had its time.
    hook_due: Option<(String, Instant)>,
    /// Whether each prompt is over, by the last read. One that is stays so, for that moment at which a person was asked.
    judged: BTreeMap<Asks, bool>,
}

impl Chat {
    const fn new(opening: Opening, process: Option<u32>, visit: u64) -> Self {
        Self {
            is_open: true,
            opening,
            process,
            visit,
            file: None,
            lost_at: None,
            sought_from: None,
            known: None,
            is_broken_off: false,
            read_from: None,
            reading: None,
            wanted_since: None,
            pause: FIRST_PAUSE,
            next_try: None,
            hook_due: None,
            judged: BTreeMap::new(),
        }
    }

    fn want(&mut self, now: Instant) {
        if self.file.is_some() {
            self.wanted_since.get_or_insert(now);
        }
    }

    /// Since when what is known may be out of date.
    fn behind_since(&self) -> Option<Instant> {
        let running = self.reading.map(|(_, wanted_since)| wanted_since);
        running.into_iter().chain(self.wanted_since).min()
    }

    /// Whether its file was read since `moment`, or was looked for when it has none.
    fn is_seen_since(&self, moment: Instant) -> bool {
        let seen_from = if self.file.is_some() {
            self.read_from
        } else {
            self.sought_from
        };
        seen_from.is_some_and(|from| from >= moment)
    }

    /// Whether it had a file, and has none now.
    const fn is_lost(&self) -> bool {
        self.visit == LOST
    }

    /// Every turn that began before this is over.
    fn over_before(&self) -> Option<Timestamp> {
        // No program goes on with a turn that is older than itself, whatever else is known.
        self.opening
            .turns_over_before()
            .max(self.opening.program_began_at)
    }

    /// The thread whose prompts it answers.
    fn reviews(&self) -> Option<&str> {
        match &self.known.as_ref()?.sort {
            Sort::Reviewer { of } => Some(of),
            Sort::Chat | Sort::Subagent { .. } | Sort::Internal => None,
        }
    }
}

/// What tells of a prompt. Two can tell of the same one, and then the thread waits as long as either says so. Those that wait for permission MUST stand
/// before the one that waits for an answer, since the first one that is sure decides.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Sign {
    /// The hook noted that Codex was about to ask.
    Note(Note),
    /// A call for more access is open in the file, and was made at this moment. No hook runs for it.
    Access(Timestamp),
    /// A call with a question is, on which the turn waits.
    Question(Timestamp),
}

impl Sign {
    const fn of_a_call(call: &Asking) -> Self {
        match call.what {
            AsksFor::Access => Self::Access(call.asked_at),
            AsksFor::Question => Self::Question(call.asked_at),
        }
    }

    const fn waits_for(self) -> WaitingFor {
        match self {
            Self::Note(_) | Self::Access(_) => WaitingFor::Permission,
            Self::Question(_) => WaitingFor::Answer,
        }
    }

    /// Since when a person has to answer it. `None` when Codex's reviewer does or has. It is asked anew each time, since a review can fail later.
    fn asks_since(self, id: &str, reviewers: &[&Thread]) -> Option<Timestamp> {
        let own = || reviewers.iter().copied();
        match self {
            Self::Note(note) => asks_a_person_since(id, note.at, own()),
            Self::Access(at) => access_asks_a_person_since(id, at, own()),
            Self::Question(at) => Some(at),
        }
    }

    /// Whether Codex's reviewer has answered it for good. A call can still ask for more, so it is never over by that.
    fn was_reviewed(self, id: &str, reviewers: &[&Thread]) -> bool {
        let own = || reviewers.iter().copied();
        match self {
            Self::Note(note) => was_reviewed(id, note.at, own()),
            Self::Access(_) | Self::Question(_) => false,
        }
    }
}

/// What is known of a prompt.
#[derive(Clone, Copy, Debug)]
struct Asked {
    /// When a reviewer has had its time to begin, and the call has been open for long enough.
    due: Instant,
    /// How long the call has to be open for that. The first report MUST NOT wait for it.
    sure_after: SignedDuration,
    /// Whether another look at the files was asked for after that.
    is_checked: bool,
    /// Whether that look is done, and every file was seen. A thread that is opened later MUST NOT take a call back while nobody has read it.
    is_settled: bool,
    /// Whether Codex's reviewer has answered it. Then it is over for good, and nobody MUST ask that again: a long chat has hundreds of them.
    is_reviewed: bool,
}

impl Asked {
    fn new(at: Timestamp, sure_after: SignedDuration, now: Now) -> Self {
        Self {
            due: due(at, sure_after + REVIEW_BEGINS_WITHIN, now),
            sure_after,
            is_checked: false,
            is_settled: false,
            is_reviewed: false,
        }
    }
}

/// The reviewers of each thread.
type Reviewers<'a> = BTreeMap<&'a str, Vec<&'a Thread>>;

/// Those of this thread.
fn own<'r, 't>(reviewers: &'r Reviewers<'t>, id: &str) -> &'r [&'t Thread] {
    reviewers.get(id).map_or_default(Vec::as_slice)
}

/// Collects the next moment at which something has to be decided anew.
#[derive(Debug)]
struct Alarm {
    now: Instant,
    next: Option<Instant>,
}

impl Alarm {
    const fn new(now: Instant) -> Self {
        Self { now, next: None }
    }

    /// Whether this moment has come. If not, it is one to wait for.
    fn is_past(&mut self, moment: Instant) -> bool {
        if moment <= self.now {
            return true;
        }
        self.next = Some(self.next.map_or(moment, |next| next.min(moment)));
        false
    }
}

/// Which agents there are at one moment.
#[derive(Debug)]
pub(crate) struct Agents {
    /// By Codex's own IDs.
    pub(crate) all: BTreeMap<String, Facts>,
    /// Whether something is still on its way that can change them right after.
    pub(crate) is_settling: bool,
    /// When to ask again if no news comes before that.
    pub(crate) next: Option<Instant>,
}

/// Every open thread.
#[derive(Debug, Default)]
pub(crate) struct Chats {
    chats: BTreeMap<String, Chat>,
    visits: u64,
    /// When each thread was last seen to close.
    closed_at: BTreeMap<String, Timestamp>,
    /// When it was last heard which threads are open.
    heard_at: Option<Timestamp>,
    /// Since when no opening and no closing was missed.
    watched_since: Option<Timestamp>,
    names: BTreeMap<String, String>,
    /// The prompts that something tells of, by the thread that asked.
    asked: BTreeMap<String, BTreeMap<Sign, Asked>>,
    /// When the hook noted the start of a turn, by the chat.
    turns: BTreeMap<String, BTreeSet<Timestamp>>,
    /// Whether the hook's notes can be read. Until the first look, nobody knows.
    hears: bool,
    /// What the next look has to find out.
    order: Order,
    /// Since when some chat has a subagent at work and is not open itself.
    apart_since: BTreeMap<String, Instant>,
}

impl Chats {
    /// Every thread that is open. Those from before that are not in it were closed meanwhile.
    pub(crate) fn take_all(
        &mut self,
        threads: &[OpenThread],
        began: impl Fn(u32) -> Option<Timestamp>,
        now: Now,
    ) {
        let open: BTreeMap<String, OpenThread> = threads
            .iter()
            .map(|thread| (thread.thread.to_string(), *thread))
            .collect();
        let gone: Vec<String> = self
            .chats
            .iter()
            .filter(|(id, chat)| chat.is_open && !open.contains_key(*id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.close(&id, now);
        }
        for (id, thread) in open {
            let program_began_at = thread.process.and_then(&began);
            let known = self.chats.get(&id).filter(|chat| chat.is_open);
            // The same program had it before, so it goes on. On Windows nobody can tell, and a turn that goes on MUST NOT be ended.
            if known.is_some_and(|chat| chat.process == thread.process) {
                continue;
            }
            // Another one has it now, and nobody saw the first one let go. That was after it was last heard of.
            let let_go = known.and(self.heard_at);
            let opening = Opening {
                closed_at: let_go
                    .max(self.closed_at.get(&id).copied())
                    .map(|at| at.min(now.wall)),
                opened_at: None,
                program_began_at,
            };
            self.add(id, opening, thread.process, now);
        }
        self.heard_at = Some(now.wall);
        self.watched_since = Some(now.wall);
        self.look_again(now);
    }

    /// Nothing was opened or closed, and that is still seen.
    pub(crate) const fn hear_the_same(&mut self, now: Now) {
        self.heard_at = Some(now.wall);
    }

    /// A thread was opened. `began` is when its program did.
    pub(crate) fn open(&mut self, thread: OpenThread, began: Option<Timestamp>, now: Now) {
        let id = thread.thread.to_string();
        // A clock that was set back MUST NOT end the turns that are still to come.
        let closed_at = self.closed_at.get(&id).map(|at| (*at).min(now.wall));
        // One that was made while we watched, and that nobody closed, was never open before. So no turn of it is an old one, however late the news of
        // its opening comes.
        let is_first = closed_at.is_none()
            && self
                .watched_since
                .is_some_and(|since| files::made_at(&id).is_some_and(|made_at| made_at >= since));
        let opening = Opening {
            closed_at,
            opened_at: (!is_first).then_some(now.wall),
            program_began_at: began,
        };
        self.heard_at = Some(now.wall);
        self.add(id, opening, thread.process, now);
    }

    fn add(&mut self, id: String, opening: Opening, process: Option<u32>, now: Now) {
        self.visits += 1;
        self.seek(&id);
        self.order.notes = true;
        self.order.names = true;
        let made_at = files::made_at(&id);
        if made_at.is_none_or(|made_at| now.wall.duration_since(made_at) > WAS_THERE_BEFORE) {
            self.order.everywhere.insert(id.clone());
        }
        self.chats
            .insert(id, Chat::new(opening, process, self.visits));
        // A reviewer's turn from before its chat was opened again is over too.
        self.end_old_turns();
    }

    /// A thread is not open anymore.
    pub(crate) fn close(&mut self, id: &str, now: Now) {
        self.closed_at.insert(id.to_owned(), now.wall);
        self.heard_at = Some(now.wall);
        if let Some(chat) = self.chats.get_mut(id) {
            chat.is_open = false;
            chat.opening.closed_at = Some(now.wall);
            // Its last lines may have come with this.
            chat.want(now.instant);
        }
        self.end_old_turns();
        self.drop_closed(now);
    }

    /// Drops each thread that is closed, apart from two sorts: the reviewer of an open one, since its answer counts while the command runs that it
    /// allowed, and one whose file may still say that it is such a reviewer.
    fn drop_closed(&mut self, now: Now) {
        let open: BTreeSet<String> = self
            .chats
            .iter()
            .filter(|(_, chat)| chat.is_open)
            .map(|(id, _)| id.clone())
            .collect();
        self.chats.retain(|_, chat| {
            chat.is_open
                || match &chat.known {
                    Some(_) => chat.reviews().is_some_and(|of| open.contains(of)),
                    None => {
                        !open.is_empty()
                            && (chat.sought_from.is_none()
                                || chat
                                    .behind_since()
                                    .is_some_and(|since| since + READS_WITHIN > now.instant))
                    }
                }
        });
    }

    /// Whether any thread is open. Without one, there is nothing to look for.
    pub(crate) fn is_empty(&self) -> bool {
        self.chats.is_empty()
    }

    /// Whether the file of this thread matters.
    pub(crate) fn is_known(&self, id: &str) -> bool {
        self.chats.contains_key(id)
    }

    /// The file of a thread came, went or was written.
    pub(crate) fn written(&mut self, id: &str, file: &PathBuf, now: Now) {
        let Some(chat) = self.chats.get_mut(id) else {
            return;
        };
        if chat.file.as_ref() == Some(file) {
            chat.want(now.instant);
        } else {
            self.seek(id);
        }
    }

    fn seek(&mut self, id: &str) {
        self.order.near.insert(id.to_owned());
    }

    /// Everything that is open is read again, whether or not news of it came.
    pub(crate) fn read_again(&mut self, now: Now) {
        for chat in self.chats.values_mut() {
            chat.want(now.instant);
        }
    }

    /// Everything is looked at again: each file, and where it is.
    pub(crate) fn look_again(&mut self, now: Now) {
        self.read_again(now);
        self.order.near.extend(self.chats.keys().cloned());
        self.order.notes = true;
        self.order.names = true;
    }

    /// What the next look has to find out. `None` when there is nothing to.
    pub(crate) fn order(&mut self) -> Option<Order> {
        // The file of a thread that lost it can come back on another day than its ID says, and an older one can be there.
        let lost = self.chats.iter().filter(|(_, chat)| chat.is_lost());
        let lost = lost
            .map(|(id, _)| id)
            .filter(|id| self.order.near.contains(*id));
        self.order.everywhere.extend(lost.cloned());
        self.order.near.retain(|id| self.chats.contains_key(id));
        self.order
            .everywhere
            .retain(|id| self.chats.contains_key(id));
        if self.chats.is_empty() || self.order == Order::default() {
            return None;
        }
        let known = self.chats.values().filter_map(|chat| chat.file.clone());
        Some(Order {
            known: known.collect(),
            ..mem::take(&mut self.order)
        })
    }

    pub(crate) const fn want_notes(&mut self) {
        self.order.notes = true;
    }

    pub(crate) const fn want_names(&mut self) {
        self.order.names = true;
    }

    /// No watch from before can be trusted.
    pub(crate) fn begin_afresh(&mut self, now: Now) {
        self.look_again(now);
        // The look that failed may have been the one for a thread that is not where its ID says.
        self.order.everywhere.extend(self.chats.keys().cloned());
        self.order.afresh = true;
    }

    /// Takes in what a look saw that began at `from`.
    pub(crate) fn see(&mut self, seen: Seen, from: Instant, now: Now) {
        for id in seen.sought {
            let Some(chat) = self.chats.get_mut(&id) else {
                continue;
            };
            chat.sought_from = Some(from);
            match seen.files.get(&id) {
                Some(file) if chat.file.as_ref() == Some(file) => chat.lost_at = None,
                Some(file) => {
                    self.visits += 1;
                    chat.visit = self.visits;
                    chat.file = Some(file.clone());
                    chat.lost_at = None;
                    chat.reading = None;
                    chat.wanted_since = Some(now.instant);
                    chat.next_try = None;
                    chat.pause = FIRST_PAUSE;
                }
                None if chat.file.is_some() => {
                    chat.lost_at.get_or_insert(now.instant);
                }
                None => {}
            }
        }
        if let Some(names) = seen.names {
            self.names = names;
        }
        match seen.notes {
            Some(Heard::Notes(notes)) => self.hear(&notes, now),
            // What was noted before still counts.
            Some(Heard::Nothing) => self.hears = false,
            None => {}
        }
    }

    /// Takes in all notes. One that is not among them anymore is over.
    fn hear(&mut self, notes: &[Note], now: Now) {
        self.hears = true;
        self.turns.clear();
        // What the files tell stays as it is.
        let mut asked = self.asked.clone();
        for signs in asked.values_mut() {
            signs.retain(|sign, _| !matches!(sign, Sign::Note(_)));
        }
        asked.retain(|id, signs| !signs.is_empty() && self.chats.contains_key(id));
        for note in notes {
            let thread = note.thread().to_string();
            match note.kind {
                Kind::Asks => {
                    let sign = Sign::Note(*note);
                    let before = self.asked.get(&thread).and_then(|signs| signs.get(&sign));
                    let known = before.copied().unwrap_or_else(|| {
                        // The file says when it is over, and may do so already.
                        if let Some(chat) = self.chats.get_mut(&thread) {
                            chat.want(now.instant);
                        }
                        Asked::new(note.at, SignedDuration::ZERO, now)
                    });
                    asked.entry(thread).or_default().insert(sign, known);
                }
                Kind::Turn => {
                    self.turns.entry(thread).or_default().insert(note.at);
                }
                // It says nothing of the chat, whose own turns decide.
                Kind::Subagent => {}
            }
        }
        self.asked = asked;
        for (id, chat) in &mut self.chats {
            let asked = self.asked.get(id);
            chat.judged.retain(|asks, _| {
                asked.is_some_and(|asked| asked.contains_key(&Sign::Note(asks.note)))
            });
        }
    }

    /// The reads that can begin now. Each of them MUST be done, and handed in with [`Self::take_read`].
    pub(crate) fn reads(&mut self, now: Now) -> Vec<Read> {
        let mut reads = Vec::new();
        let mut prompts = self.prompts();
        for (id, chat) in &mut self.chats {
            let Some(file) = &chat.file else {
                continue;
            };
            if chat.reading.is_some() || chat.next_try.is_some_and(|next| next > now.instant) {
                continue;
            }
            let Some(wanted_since) = chat.wanted_since.take() else {
                continue;
            };
            chat.reading = Some((now.instant, wanted_since));
            chat.next_try = None;
            let prompts = prompts.remove(id).unwrap_or_default().into_iter();
            reads.push(Read {
                thread: id.clone(),
                visit: chat.visit,
                file: file.clone(),
                prompts: prompts
                    .filter(|asks| chat.judged.get(asks) != Some(&true))
                    .collect(),
            });
        }
        reads
    }

    /// Takes in what came of a read.
    pub(crate) fn take_read(&mut self, done: Done, now: Now) {
        let Some(chat) = self.chats.get_mut(&done.thread) else {
            return;
        };
        if chat.visit != done.visit {
            return;
        }
        let Some((began, wanted_since)) = chat.reading.take() else {
            return;
        };
        match done.result {
            Ok(thread) => {
                chat.read_from = Some(began);
                chat.pause = FIRST_PAUSE;
                chat.judged.extend(done.judged);
                if let Some(turn) = thread.as_ref().and_then(Thread::last_turn_of_a_person)
                    && chat.hook_due.as_ref().is_none_or(|(id, _)| *id != turn.id)
                {
                    let due = due(turn.began_at, HOOK_SPEAKS_WITHIN, now);
                    chat.hook_due = Some((turn.id.clone(), due));
                }
                let calls = thread.iter().flat_map(|thread| &thread.asking);
                let calls: BTreeMap<Sign, &Asking> =
                    calls.map(|call| (Sign::of_a_call(call), call)).collect();
                let asked = self.asked.entry(done.thread.clone()).or_default();
                asked.retain(|sign, _| matches!(sign, Sign::Note(_)) || calls.contains_key(sign));
                for (sign, call) in calls {
                    asked
                        .entry(sign)
                        .or_insert_with(|| Asked::new(call.asked_at, call.sure_after, now));
                }
                chat.known = thread;
                chat.is_broken_off = false;
            }
            Err(Unreadable(why)) => {
                // It counts from the first time on.
                chat.wanted_since = Some(wanted_since);
                chat.next_try = now.instant.checked_add(chat.pause);
                chat.pause = (chat.pause * 2).min(LONGEST_PAUSE);
                if why == ErrorKind::NotFound {
                    self.seek(&done.thread);
                }
            }
        }
        self.end_old_turns();
    }

    /// Ends each turn that is over because its thread was opened again, or for a reviewer, the thread that it answers.
    fn end_old_turns(&mut self) {
        let over_before: BTreeMap<String, Timestamp> = self
            .chats
            .iter()
            .filter_map(|(id, chat)| Some((id.clone(), chat.over_before()?)))
            .collect();
        for (id, chat) in &mut self.chats {
            let of = chat.reviews().and_then(|of| over_before.get(of)).copied();
            if let Some(thread) = &mut chat.known {
                let was_in_turn = thread.open_turn().is_some();
                for moment in of.into_iter().chain(over_before.get(id).copied()) {
                    thread.end_turns_from_before(moment);
                }
                chat.is_broken_off |= was_in_turn && thread.open_turn().is_none();
            }
        }
    }

    /// Does what is due at this moment and needs another look or read. [`Self::agents`] MUST be asked after it.
    pub(crate) fn keep_up(&mut self, now: Now) {
        self.drop_closed(now);
        for chat in self.chats.values_mut() {
            if chat
                .lost_at
                .is_some_and(|at| at + RETURNS_WITHIN <= now.instant)
            {
                chat.file = None;
                chat.known = None;
                chat.lost_at = None;
                chat.wanted_since = None;
                chat.reading = None;
                chat.visit = LOST;
            }
        }
        self.pass_over_reviewed();
        // A prompt of which the file was never asked, or not since the reviewer failed at it.
        for (id, prompts) in self.prompts() {
            if let Some(chat) = self.chats.get_mut(&id)
                && prompts.iter().any(|asks| !chat.judged.contains_key(asks))
                && chat.behind_since().is_none()
            {
                chat.want(now.instant);
            }
        }
        let mut settled = Vec::new();
        for (id, signs) in &self.asked {
            for (sign, asked) in signs {
                if asked.is_checked && !asked.is_settled && self.is_seen(id, asked) {
                    settled.push((id.clone(), *sign));
                }
            }
        }
        for (id, sign) in settled {
            if let Some(asked) = self.asked.get_mut(&id).and_then(|all| all.get_mut(&sign)) {
                asked.is_settled = true;
            }
        }
        // A prompt that no reviewer has taken yet. One may have, in a line that nobody has read. So the files are read once more before it is a call.
        let mut check = BTreeSet::new();
        let mut checked = Vec::new();
        let reviewers = self.reviewers();
        for (id, signs) in &self.asked {
            for (sign, asked) in signs {
                if !asked.is_checked
                    && !asked.is_reviewed
                    && asked.due <= now.instant
                    && self.is_open(id, *sign, &reviewers).is_some()
                {
                    check.extend(self.concerned(id).map(|(id, _)| id.clone()));
                    checked.push((id.clone(), *sign));
                }
            }
        }
        for (id, sign) in checked {
            if let Some(asked) = self.asked.get_mut(&id).and_then(|all| all.get_mut(&sign)) {
                asked.is_checked = true;
            }
        }
        for id in check {
            match self.chats.get_mut(&id) {
                Some(chat) if chat.file.is_some() => chat.want(now.instant),
                Some(_) => self.seek(&id),
                None => {}
            }
        }
        // A chat that nobody has open, or that has no file, while a subagent of it works.
        let apart: BTreeSet<String> = self
            .chats
            .values()
            .filter(|chat| chat.is_open)
            .filter_map(|chat| chat.known.as_ref())
            .filter(|thread| thread.facts(None).is_some())
            .filter_map(|thread| match &thread.sort {
                Sort::Subagent { session, .. } => Some(session),
                Sort::Chat | Sort::Reviewer { .. } | Sort::Internal => None,
            })
            .filter(|session| {
                let chat = self.chats.get(*session).filter(|chat| chat.is_open);
                chat.is_none_or(|chat| {
                    let has_no_file = chat.file.is_none() && chat.sought_from.is_some();
                    // One that somebody opens takes the stand-in's place when it is read. The subagent may call, and that MUST NOT go away until then.
                    chat.known.is_none() && (has_no_file || self.apart_since.contains_key(*session))
                })
            })
            .cloned()
            .collect();
        self.apart_since.retain(|id, _| apart.contains(id));
        for id in apart {
            self.apart_since.entry(id).or_insert(now.instant);
        }
    }

    /// The threads whose files say whether a prompt of this one is a person's: itself, its reviewers, and each that is not known yet.
    fn concerned<'a>(&'a self, id: &'a str) -> impl Iterator<Item = (&'a String, &'a Chat)> {
        self.chats.iter().filter(move |(other, chat)| {
            *other == id || chat.known.is_none() || chat.reviews() == Some(id)
        })
    }

    /// Whether every file that says who answers this prompt was seen after its time.
    fn is_seen(&self, id: &str, asked: &Asked) -> bool {
        self.concerned(id)
            .all(|(_, chat)| chat.is_seen_since(asked.due))
    }

    /// Marks each prompt that Codex's reviewer has answered by now, by its own words.
    fn pass_over_reviewed(&mut self) {
        let mut asked = mem::take(&mut self.asked);
        let reviewers = self.reviewers_among(|chat| !chat.is_broken_off);
        for (id, signs) in &mut asked {
            let Some(own) = reviewers.get(id.as_str()) else {
                continue;
            };
            for (sign, asked) in signs.iter_mut().filter(|(_, asked)| !asked.is_reviewed) {
                asked.is_reviewed = sign.was_reviewed(id, own);
            }
        }
        self.asked = asked;
    }

    fn reviewers(&self) -> Reviewers<'_> {
        self.reviewers_among(|_| true)
    }

    fn reviewers_among(&self, is_one: impl Fn(&Chat) -> bool) -> Reviewers<'_> {
        let mut reviewers = Reviewers::new();
        for chat in self.chats.values().filter(|chat| is_one(chat)) {
            if let (Some(of), Some(thread)) = (chat.reviews(), &chat.known) {
                reviewers.entry(of).or_default().push(thread);
            }
        }
        reviewers
    }

    /// Every prompt that was noted, that a person has to answer, and that the file has to be asked about, by the thread that asked.
    fn prompts(&self) -> BTreeMap<String, Vec<Asks>> {
        let reviewers = self.reviewers();
        self.asked
            .iter()
            .filter(|(id, _)| self.chats.contains_key(*id))
            .map(|(id, signs)| {
                let own = own(&reviewers, id);
                let open = signs.iter().filter(|(_, asked)| !asked.is_reviewed);
                let prompts = open.filter_map(|(sign, _)| match sign {
                    Sign::Note(note) => Some(Asks {
                        note: *note,
                        asked_at: sign.asks_since(id, own)?,
                    }),
                    // The file says by itself when that is over.
                    Sign::Access(_) | Sign::Question(_) => None,
                });
                (id.clone(), prompts.collect())
            })
            .collect()
    }

    /// Whether the file was asked about that prompt already. `None` when nobody has to answer it, or not anymore.
    fn is_open(&self, id: &str, sign: Sign, reviewers: &Reviewers<'_>) -> Option<bool> {
        let asked_at = sign.asks_since(id, own(reviewers, id))?;
        let chat = self.chats.get(id)?;
        let judged = match sign {
            Sign::Note(note) => chat.judged.get(&Asks { note, asked_at }).copied(),
            // It is not in here anymore when it is over.
            Sign::Access(_) | Sign::Question(_) => Some(false),
        };
        let can_wait = judged != Some(true) && chat.known.as_ref()?.can_wait_for(asked_at);
        can_wait.then_some(judged.is_some())
    }

    /// What this thread waits for by its prompts, and whether one is not decided yet that can change it.
    fn waits(
        &self,
        id: &str,
        reviewers: &Reviewers<'_>,
        alarm: &mut Alarm,
    ) -> (Option<WaitingFor>, bool) {
        let mut is_open = false;
        let all = self.asked.get(id).into_iter().flatten();
        for (sign, asked) in all.filter(|(_, asked)| !asked.is_reviewed) {
            let Some(is_judged) = self.is_open(id, *sign, reviewers) else {
                continue;
            };
            if !alarm.is_past(asked.due) {
                is_open |= asked.sure_after.is_zero();
                continue;
            }
            let is_sure =
                is_judged && (asked.is_settled || (asked.is_checked && self.is_seen(id, asked)));
            // After a review that failed, the prompt's own second is long over. So the time counts for the read that is still to come.
            let chat = self.chats.get(id).filter(|_| !is_judged);
            let behind = chat.and_then(Chat::behind_since);
            let given_up = behind.map_or(asked.due, |since| since.max(asked.due)) + CONFIRMS_WITHIN;
            if is_sure || alarm.is_past(given_up) {
                return (Some(sign.waits_for()), is_open);
            }
            is_open = true;
        }
        (None, is_open)
    }

    /// Whether nobody would notice a prompt of this thread.
    fn is_unheard(&self, thread: &Thread, alarm: &mut Alarm) -> bool {
        if thread.open_turn().is_none() || thread.answers_itself {
            return false;
        }
        if !self.hears {
            return true;
        }
        let chat = match &thread.sort {
            Sort::Subagent { session, .. } => session,
            Sort::Chat | Sort::Reviewer { .. } | Sort::Internal => &thread.id,
        };
        let Some(judged) = self.chats.get(chat) else {
            return false;
        };
        let noted = self.turns.get(chat).into_iter().flatten().copied();
        let misses = |known: &Thread| known.misses_prompts(noted);
        judged.known.as_ref().is_some_and(misses)
            && judged
                .hook_due
                .as_ref()
                .is_none_or(|(_, due)| alarm.is_past(*due))
    }

    /// Every agent that there is now.
    pub(crate) fn agents(&self, now: Now) -> Agents {
        let mut alarm = Alarm::new(now.instant);
        let mut is_settling = false;
        let mut all = BTreeMap::new();
        let reviewers = self.reviewers();
        for (id, chat) in &self.chats {
            if let Some(at) = chat.lost_at {
                alarm.is_past(at + RETURNS_WITHIN);
            }
            if let Some(at) = chat.next_try {
                alarm.is_past(at);
            }
            if !chat.is_open {
                continue;
            }
            let behind = chat.behind_since();
            let is_stuck = behind.is_some_and(|since| alarm.is_past(since + READS_WITHIN));
            is_settling |= chat.sought_from.is_none()
                || (behind.is_some() && !is_stuck)
                || (chat.file.is_some() && chat.read_from.is_none() && !is_stuck);
            let name = self.names.get(id).map(String::as_str);
            let Some(thread) = &chat.known else {
                if is_stuck {
                    // It may be a chat that waits, and nobody can tell.
                    let facts = Facts {
                        state: Some(State::Unknown),
                        title: name.map(str::to_owned),
                        open_url: Some(link(id)),
                        ..Facts::new(agent(id), AgentKind::Session)
                    };
                    all.insert(id.clone(), facts);
                }
                continue;
            };
            let facts = match (&thread.sort, thread.facts(name)) {
                (_, Some(facts)) => facts,
                // It was at rest, and nobody can tell whether it still is.
                (Sort::Subagent { session, .. }, None) if is_stuck => Facts {
                    title: name.map(str::to_owned).or_else(|| thread.title.clone()),
                    open_url: Some(link(session)),
                    ..Facts::new(
                        agent(id),
                        AgentKind::Subagent {
                            session: agent(session),
                        },
                    )
                },
                (_, None) => continue,
            };
            let (waits_for, is_open) = self.waits(id, &reviewers, &mut alarm);
            is_settling |= is_open;
            let state = if is_stuck {
                Some(State::Unknown)
            } else if waits_for.is_some() {
                Some(State::Waiting(waits_for))
            } else {
                facts.state
            };
            let facts = Facts {
                state,
                prompts_unseen: self.is_unheard(thread, &mut alarm),
                ..facts
            };
            all.insert(id.clone(), facts);
        }
        for (id, since) in &self.apart_since {
            if alarm.is_past(*since + PARTS_WITHIN) {
                // Nobody has it open, so nothing runs in it. Without it, its subagent would not be shown, and that one may wait.
                let facts = Facts {
                    state: Some(State::Idle),
                    title: self.names.get(id).cloned(),
                    open_url: Some(link(id)),
                    ..Facts::new(agent(id), AgentKind::Session)
                };
                // One that is open and cannot be read is there already, as `unknown`.
                all.entry(id.clone()).or_insert(facts);
            }
        }
        // The floor forgets a subagent when its session leaves. So one without its session is left out, and told again when that comes back.
        let sessions: BTreeSet<_> = all
            .values()
            .filter(|facts| facts.kind == AgentKind::Session)
            .map(|facts| facts.key.clone())
            .collect();
        all.retain(|_, facts| {
            let session = facts.kind.session();
            session.is_none_or(|session| sessions.contains(session))
        });
        Agents {
            all,
            is_settling,
            next: alarm.next,
        }
    }
}

/// When `wait` is over that began at `moment`. It is measured with the clock that nobody can set, and is never longer than `wait`, also when the other
/// clock was set back meanwhile.
fn due(moment: Timestamp, wait: SignedDuration, now: Now) -> Instant {
    let left = wait - now.wall.duration_since(moment);
    let left = left.clamp(SignedDuration::ZERO, wait);
    now.instant + left.unsigned_abs()
}

#[cfg(test)]
mod tests;
