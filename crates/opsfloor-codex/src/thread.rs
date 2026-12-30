//! What is known of one thread, and the agent that it is.

use jiff::{SignedDuration, Timestamp};
use opsfloor_core::{
    agent::{ParentFrom, Speed, WaitingFor},
    source::{AgentKind, Facts, Parent, State},
};

use crate::{agent, link};

/// How many of its last turns a [`Thread`] holds. A reviewer's holds all of them.
pub const LAST_TURNS: usize = 16;

/// How long after the hook's note a turn of the reviewer can begin and still be about that prompt. It came 0.01 to 0.02 seconds after the note
/// (`#0084`, tried on 2026-12-30). Whoever asks [`asks_a_person_since`] MUST wait this long after the note before a person counts as asked.
pub const REVIEW_BEGINS_WITHIN: SignedDuration = SignedDuration::from_secs(1);

/// How long after a turn's first line the hook's note can come. In five turns of a chat it came 0.01 to 0.16 seconds after it, and 2.36 seconds
/// for the first one, and never before it (tried on 2026-12-30 with Codex 0.180.0 on Linux). Whoever asks [`Thread::misses_prompts`] SHOULD wait
/// this long after the beginning of a turn before a `true` counts.
pub const HOOK_SPEAKS_WITHIN: SignedDuration = SignedDuration::from_secs(5);

/// What sort of thread it is. The first line of its file says it. A subagent's file can go on with a copy of its parent's lines, a first line of
/// the parent among them, and nothing of that copy counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Sort {
    /// A chat of its own.
    Chat,
    /// An agent that another thread started.
    Subagent {
        /// The thread at the top, `session_id` in the first line. For a subagent of a subagent it is not the parent.
        session: String,
        /// The thread that started it, `parent_thread_id`.
        parent: String,
    },
    /// Codex's automatic reviewer, whose source is `guardian`. It is no agent of anybody.
    Reviewer {
        /// The thread whose prompts it answers, `parent_thread_id`. That is a subagent's own one when a subagent asks.
        of: String,
    },
    /// Another thread that Codex runs for itself. It is no agent of anybody either.
    Internal,
}

/// A turn: from what sets a thread to work until it is done.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Turn {
    /// Codex's own ID of it. Its hooks name the same one.
    pub id: String,
    /// When it began, by the time of the line.
    pub began_at: Timestamp,
    /// When it ended, by the time of the line, also when it was broken off. `None` while no end is on file.
    ///
    /// Only the last turn can be open. One that never got its end, since its program was killed, ends when the next one begins.
    pub ended_at: Option<Timestamp>,
    /// Whether a person's message started it. The answer of a subagent starts one too, and `UserPromptSubmit` does not run then.
    pub started_by_a_person: bool,
    /// How it failed, when it ended with an error. A turn of the reviewer that failed has answered nothing.
    pub failed: Option<Failure>,
}

/// What Codex does after a turn of its reviewer that ended with an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// It reviews once more, up to three times in all, and asks nobody: the server was overloaded, or the connection was lost.
    TriedAgain,
    /// It is over with that. When the prompt was too large for the reviewer, a person is asked now. After other errors Codex refuses by itself, and
    /// they are not told apart here: one call too many is better than a prompt that nobody sees.
    ForGood,
}

/// A question to a person that has no answer yet. That is a fixed kind of line, and no reading of the chat (docs/adr/0004).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    /// Codex's own ID of the call that asks.
    pub id: String,
    /// When it was asked, by the time of the line.
    pub asked_at: Timestamp,
}

/// A call that asks a person by its name and has no output yet, or a `wait` for a script that does. While a person is asked, Codex holds that output
/// back (tried on 2026-12-30 with 0.180.0 on Linux), so the thread waits. No hook runs for it.
///
/// That is a fixed name in the code of the call, and no reading of the chat (docs/adr/0004).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asking {
    /// Codex's own ID of the call that asks.
    pub id: String,
    /// When the call was made, by the time of the line. The script around it can ask later than that.
    pub asked_at: Timestamp,
    /// What it asks for.
    pub what: Asks,
    /// How long it has to be open before it is sure that a person is asked. It is zero for a call that can hardly be open for another reason. A `wait` for a
    /// script that does other things too gives back what there is after a time of its own, and is held back for longer only while a person is asked.
    pub sure_after: SignedDuration,
}

/// What a call can ask for by its name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asks {
    /// More access than the sandbox gives. That is a wait for permission, and Codex's reviewer can answer it too.
    Access,
    /// An answer to a question on which the turn waits, as in Plan mode. Only a person gives that.
    Question,
}

/// What all lines of one thread's file say together. What they do not say is `None`, and never a guess.
///
/// Of the waits for permission it says only those of a call that asks by its name ([`asking`](Thread::asking)), since the file has no others.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Thread {
    /// Codex's own ID.
    pub id: String,
    /// A chat, a subagent, or something of Codex's own.
    pub sort: Sort,
    /// What Codex takes for its title when nobody gave it a name: of a chat the first line of its first message, cut to at most 200
    /// characters, and of a subagent the name of its task. A name that somebody gave it is not in this file: see [`names`](crate::names).
    pub title: Option<String>,
    /// The folder that it works in.
    pub folder: Option<String>,
    /// The project of that folder, by [`of_folder`](opsfloor_core::project::of_folder).
    pub project: Option<String>,
    /// The model, as Codex writes it.
    pub model: Option<String>,
    /// How hard it thinks, as Codex writes it. `None` when nobody chose it.
    pub effort: Option<String>,
    /// How fast the model answers: `default` is standard, `priority` is fast, and `ultrafast` is that. `None` for another word or none.
    pub speed: Option<Speed>,
    /// Whether Codex answers its prompts by itself, as under `codex exec`. Then it never waits for permission, and nobody can miss a prompt.
    ///
    /// Who answers otherwise is not in here: `approvals_reviewer` in the file can be wrong. [`asks_a_person_since`] tells it.
    pub answers_itself: bool,
    /// Its last turns, the oldest first. [`Thread::begin_turn`] and [`Thread::end_turn`] MUST be what fills it, since they know which ones to keep:
    ///
    /// - Of a reviewer all of them. A command that it allowed can run on while it answers many others, and the turn in which it allowed that one
    ///   is what says that nobody is needed.
    /// - Of any other thread the last [`LAST_TURNS`], and the last one that a person started, however old that is.
    pub turns: Vec<Turn>,
    /// Every question that is still open, the oldest first. A thread can be idle with one, since newer models ask and end their turn. The
    /// reader takes a question out when it is over, by the rule in `docs/contract.md`. Whether it was answered or dropped is not known.
    pub questions: Vec<Question>,
    /// Every open call that asks by its name, the oldest first. It ends with its output or its turn. One for more access is not here when Codex refuses
    /// that by itself in this turn. Whether a person has to answer it, [`asks_a_person_since`] tells, as for a prompt that the hook noted.
    ///
    /// [`Thread::facts`] says nothing of these, since a call that Codex refuses is here for a moment too.
    pub asking: Vec<Asking>,
}

impl Thread {
    /// A thread of which only the first line is known. Fill in the rest: `Thread { title, ..Thread::new(id, sort) }`.
    #[must_use]
    pub const fn new(id: String, sort: Sort) -> Self {
        Self {
            id,
            sort,
            title: None,
            folder: None,
            project: None,
            model: None,
            effort: None,
            speed: None,
            answers_itself: false,
            turns: Vec::new(),
            questions: Vec::new(),
            asking: Vec::new(),
        }
    }

    /// A turn began. One before it that has no end on file is over by that.
    pub fn begin_turn(&mut self, id: String, began_at: Timestamp, started_by_a_person: bool) {
        self.end_open_turn(began_at);
        self.turns.push(Turn {
            id,
            began_at,
            ended_at: None,
            started_by_a_person,
            failed: None,
        });
        if matches!(self.sort, Sort::Reviewer { .. }) {
            return;
        }
        let of_a_person = self.turns.iter().rposition(|turn| turn.started_by_a_person);
        let dropped = self.turns.len().saturating_sub(LAST_TURNS);
        let mut places = 0..;
        self.turns.retain(|_| {
            let place = places.next();
            place >= Some(dropped) || place == of_a_person
        });
    }

    /// The turn with this ID ended, or was broken off. One that is over already stays as it is.
    pub fn end_turn(&mut self, id: &str, ended_at: Timestamp) {
        if self.open_turn().is_some_and(|turn| turn.id == id) {
            self.end_open_turn(ended_at);
        }
    }

    /// The turn with this ID ended with an error. One that is over already stays as it is.
    pub fn fail_turn(&mut self, id: &str, ended_at: Timestamp, failure: Failure) {
        if let Some(turn) = self.turns.last_mut()
            && turn.ended_at.is_none()
            && turn.id == id
        {
            turn.ended_at = Some(ended_at);
            turn.failed = Some(failure);
            self.asking.clear();
        }
    }

    /// Every turn that began before this moment is over, since the thread was opened again after it. [`Opening`](crate::opening::Opening) says
    /// which moment that is.
    ///
    /// With the turn its prompts are over too: [`Thread::can_wait_for`] says so. A question is not, since nobody answered it. For a
    /// reviewer's thread, the moment of the thread that it answers counts as well as its own.
    pub fn end_turns_from_before(&mut self, moment: Timestamp) {
        if self.open_turn().is_some_and(|turn| turn.began_at < moment) {
            self.end_open_turn(moment);
        }
    }

    fn end_open_turn(&mut self, ended_at: Timestamp) {
        // Codex refuses what is still open then
        self.asking.clear();
        if let Some(turn) = self.turns.last_mut() {
            turn.ended_at.get_or_insert(ended_at);
        }
    }

    /// Whether this thread can still wait for the permission that it asked for at this moment: it is in the turn in which it asked, and does not
    /// answer by itself. Then [`asks_a_person_since`] and [`Reader::is_over`](crate::read::Reader::is_over) decide.
    #[must_use]
    pub fn can_wait_for(&self, asked_at: Timestamp) -> bool {
        !self.answers_itself
            && self
                .open_turn()
                .is_some_and(|turn| turn.began_at <= asked_at)
    }

    /// Whether nobody would notice a prompt in this chat, since the hook does not run in it. `noted` is when the hook noted the start of a turn of
    /// this chat, any turn.
    ///
    /// The last turn that a person started decides, and any note since its beginning will do. A person who writes into a later turn, which a
    /// subagent's answer began, makes a new note, and the hook can delete the older one at the start of a later turn.
    #[must_use]
    pub fn misses_prompts(&self, noted: impl IntoIterator<Item = Timestamp>) -> bool {
        !self.answers_itself
            && self
                .last_turn_of_a_person()
                .is_some_and(|turn| !noted.into_iter().any(|noted_at| noted_at >= turn.began_at))
    }

    /// The turn that it is in. `None` when its last one has ended, or it had none yet.
    #[must_use]
    pub fn open_turn(&self) -> Option<&Turn> {
        self.turns.last().filter(|turn| turn.ended_at.is_none())
    }

    /// The last turn that a person's message started. Only at the start of such a one does the hook speak, so it says whether the hook runs in
    /// this chat.
    #[must_use]
    pub fn last_turn_of_a_person(&self) -> Option<&Turn> {
        self.turns.iter().rfind(|turn| turn.started_by_a_person)
    }

    /// The agent that this open thread is, by the rules in `docs/contract.md`. `name` is the one that somebody gave it, and beats the title.
    ///
    /// It is `None` when nothing of it belongs on the list: Codex runs it for itself, or it is a subagent that is in no turn and asks nothing. That
    /// one comes back with its next turn.
    ///
    /// Two things are left for whoever knows them: a wait for permission, and `prompts_unseen`.
    #[must_use]
    pub fn facts(&self, name: Option<&str>) -> Option<Facts> {
        let (kind, parent, top) = match &self.sort {
            Sort::Chat => (AgentKind::Session, None, &self.id),
            Sort::Subagent { session, parent } => {
                if self.open_turn().is_none() && self.questions.is_empty() {
                    return None;
                }
                let kind = AgentKind::Subagent {
                    session: agent(session),
                };
                let parent = Parent {
                    key: agent(parent),
                    from: ParentFrom::Lab,
                };
                (kind, Some(parent), session)
            }
            Sort::Reviewer { .. } | Sort::Internal => return None,
        };
        // An idle one that asks needs a person as much as one at work.
        let state = if !self.questions.is_empty() {
            State::Waiting(Some(WaitingFor::Answer))
        } else if self.open_turn().is_some() {
            State::Working
        } else {
            State::Idle
        };
        Some(Facts {
            state: Some(state),
            parent,
            model: self.model.clone(),
            effort: self.effort.clone(),
            speed: self.speed,
            project: self.project.clone(),
            folder: self.folder.clone(),
            title: name.map(str::to_owned).or_else(|| self.title.clone()),
            open_url: Some(link(top)),
            ..Facts::new(agent(&self.id), kind)
        })
    }
}

/// Since when a person has to answer what the thread `asking` asked at this moment. `None` while Codex's reviewer does. `threads` MUST be all that are
/// known: the reviewers of `asking` are picked from them.
///
/// The moment MUST go on as the `asked_at` of the [`Prompt`](crate::read::Prompt), since it can be later than the note, and an answer from before it
/// says nothing. While `None` stands here, [`Reader::is_over`](crate::read::Reader::is_over) MUST NOT be asked.
///
/// By the rule of `#0084`, a reviewer answers when it was in a turn at that moment, or began one within [`REVIEW_BEGINS_WITHIN`]. When that turn
/// [failed for good](Failure::ForGood), the person is asked when it ended, between 8 ms and 15 seconds after it began (tried several times on 2026-12-30
/// with Codex 0.180.0 on Linux). When it is [tried again](Failure::TriedAgain), the reviewer's next turn decides, which can be in another thread. So the answer
/// can change until the last of these turns has ended.
///
/// It looks at the time alone, since the reviewer's file does not name the prompt. While it is busy, Codex reviews a second prompt in a copy of it
/// that leaves no file, so a turn that was open counts for that one too.
#[must_use]
pub fn asks_a_person_since<'threads>(
    asking: &str,
    asked_at: Timestamp,
    threads: impl IntoIterator<Item = &'threads Thread>,
) -> Option<Timestamp> {
    let turns: Vec<&Turn> = reviews(asking, threads).collect();
    let mut since = asked_at;
    for turn in turns.iter().filter(|turn| is_about(turn, asked_at)) {
        since = since.max(failed_for_good_at(turn, &turns)?);
    }
    Some(since)
}

/// Since when a person has to answer a call for more access that is open since `called_at`, one of [`Thread::asking`]. `None` while Codex's reviewer
/// answers it. As [`asks_a_person_since`], and for a script, which can do other things before it asks, and ask several times: every review counts that
/// began while the call is open, and one that [failed for good](Failure::ForGood) is enough. Nothing on file says which prompt a review was for.
#[must_use]
pub fn access_asks_a_person_since<'threads>(
    asking: &str,
    called_at: Timestamp,
    threads: impl IntoIterator<Item = &'threads Thread>,
) -> Option<Timestamp> {
    let turns: Vec<&Turn> = reviews(asking, threads).collect();
    let mut during = turns
        .iter()
        .filter(|turn| turn.began_at >= called_at || is_about(turn, called_at))
        .peekable();
    if during.peek().is_none() {
        return Some(called_at);
    }
    during
        .filter_map(|turn| failed_for_good_at(turn, &turns))
        .max()
}

/// Whether the reviewer has answered what the thread `asking` asked at this moment. Then [`asks_a_person_since`] stays `None`, whatever comes later,
/// and nobody has to ask it again. While it is `false`, the reviewer can still be at work, or a person has to answer.
#[must_use]
pub fn was_reviewed<'threads>(
    asking: &str,
    asked_at: Timestamp,
    threads: impl IntoIterator<Item = &'threads Thread>,
) -> bool {
    reviews(asking, threads)
        .filter(|turn| is_about(turn, asked_at))
        .any(|turn| turn.ended_at.is_some() && turn.failed.is_none())
}

/// Every turn of this thread's reviewers.
fn reviews<'threads>(
    asking: &str,
    threads: impl IntoIterator<Item = &'threads Thread>,
) -> impl Iterator<Item = &'threads Turn> {
    threads
        .into_iter()
        .filter(move |thread| matches!(&thread.sort, Sort::Reviewer { of } if of == asking))
        .flat_map(|thread| &thread.turns)
}

/// Whether the reviewer was in this turn when that was asked, or began it right after.
fn is_about(turn: &Turn, asked_at: Timestamp) -> bool {
    turn.began_at.duration_since(asked_at) <= REVIEW_BEGINS_WITHIN
        && turn.ended_at.is_none_or(|ended_at| ended_at >= asked_at)
}

/// When the review that began with this turn failed for good. `None` while it did not.
fn failed_for_good_at(first: &Turn, turns: &[&Turn]) -> Option<Timestamp> {
    let mut turn = first;
    loop {
        let ended_at = turn.ended_at?;
        match turn.failed? {
            Failure::ForGood => return Some(ended_at),
            Failure::TriedAgain => {
                turn = turns
                    .iter()
                    // Each one is later than the one before, so this comes to an end
                    .filter(|next| next.began_at >= ended_at && next.began_at > turn.began_at)
                    .min_by_key(|next| next.began_at)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: i64) -> Timestamp {
        Timestamp::from_millisecond(1_800_000_000_000 + milliseconds).unwrap()
    }

    fn turn(began: i64, ended: Option<i64>) -> Turn {
        Turn {
            id: format!("turn-{began}"),
            began_at: at(began),
            ended_at: ended.map(at),
            started_by_a_person: true,
            failed: None,
        }
    }

    fn question() -> Question {
        Question {
            id: "question".to_owned(),
            asked_at: at(5),
        }
    }

    fn chat() -> Thread {
        Thread::new("lead".to_owned(), Sort::Chat)
    }

    fn subagent() -> Thread {
        let sort = Sort::Subagent {
            session: "lead".to_owned(),
            parent: "counter".to_owned(),
        };
        Thread::new("reader".to_owned(), sort)
    }

    fn reviewer(turns: Vec<Turn>) -> Thread {
        let sort = Sort::Reviewer {
            of: "lead".to_owned(),
        };
        Thread {
            turns,
            ..Thread::new("reviewer".to_owned(), sort)
        }
    }

    /// Whether this reviewer answers what `asking` asked at that moment.
    fn reviewed(thread: &Thread, asking: &str, asked_at: Timestamp) -> bool {
        asks_a_person_since(asking, asked_at, [thread]).is_none()
    }

    fn failed(began: i64, ended: i64, failure: Failure) -> Turn {
        Turn {
            failed: Some(failure),
            ..turn(began, Some(ended))
        }
    }

    #[test]
    fn a_chat_works_asks_and_is_idle() {
        let asks = State::Waiting(Some(WaitingFor::Answer));
        for (turns, questions, state) in [
            (vec![], vec![], State::Idle),
            (vec![turn(0, None)], vec![], State::Working),
            (vec![turn(0, Some(9))], vec![], State::Idle),
            (
                vec![turn(0, Some(9)), turn(20, None)],
                vec![],
                State::Working,
            ),
            (vec![turn(0, None)], vec![question()], asks),
            // It asked, ended its turn, and needs a person all the same.
            (vec![turn(0, Some(9))], vec![question()], asks),
        ] {
            let thread = Thread {
                turns,
                questions,
                ..chat()
            };
            let facts = thread.facts(None).unwrap();
            assert_eq!(facts.state, Some(state), "{thread:?}");
            assert_eq!(facts.key, agent("lead"));
            assert_eq!(facts.kind, AgentKind::Session);
            assert_eq!(facts.parent, None);
            assert_eq!(facts.open_url.as_deref(), Some("codex://threads/lead"));
        }
    }

    #[test]
    fn a_subagent_is_there_during_a_turn_and_opens_the_thread_at_the_top() {
        let does = |turns, questions| {
            Thread {
                turns,
                questions,
                ..subagent()
            }
            .facts(None)
        };
        assert_eq!(does(vec![], vec![]), None);
        assert_eq!(does(vec![turn(0, Some(9))], vec![]), None);
        let facts = does(vec![turn(0, Some(9)), turn(20, None)], vec![]).unwrap();
        assert_eq!(facts.kind.session(), Some(&agent("lead")));
        assert_eq!(facts.parent.unwrap().key, agent("counter"));
        assert_eq!(facts.open_url.as_deref(), Some("codex://threads/lead"));

        // One that still asks a person stays, or the light would forget it.
        let asks = does(vec![turn(0, Some(9))], vec![question()]).unwrap();
        assert_eq!(asks.state, Some(State::Waiting(Some(WaitingFor::Answer))));
    }

    #[test]
    fn what_codex_runs_for_itself_is_no_agent() {
        let turns = vec![turn(0, None)];
        assert_eq!(reviewer(turns.clone()).facts(Some("Review")), None);
        let internal = Thread {
            turns,
            ..Thread::new("other".to_owned(), Sort::Internal)
        };
        assert_eq!(internal.facts(None), None);
    }

    #[test]
    fn the_reviewer_answers_what_was_asked_during_its_turn_or_right_before_it() {
        let busy = reviewer(vec![turn(0, Some(100)), turn(10_000, Some(12_000))]);
        for (asked, answers) in [
            (-1001, false),
            (-1000, true),
            (-10, true),
            (0, true),
            (100, true),
            // Its turn is over, and the next one begins much later.
            (101, false),
            (8999, false),
            (9990, true),
            // A second prompt while it is busy.
            (11_000, true),
            (12_001, false),
        ] {
            assert_eq!(reviewed(&busy, "lead", at(asked)), answers, "{asked} ms");
        }
        assert!(!reviewed(&busy, "reader", at(50)), "It is another one's");
        assert!(reviewed(&reviewer(vec![turn(0, None)]), "lead", at(60_000)));
        assert!(!reviewed(&reviewer(vec![]), "lead", at(0)));
        let chat = Thread {
            turns: vec![turn(0, None)],
            ..chat()
        };
        assert!(!reviewed(&chat, "lead", at(0)), "It is no reviewer");
    }

    /// As when the prompt is too large for the reviewer.
    #[test]
    fn a_review_that_failed_answers_nothing() {
        let mut thread = reviewer(vec![]);
        thread.begin_turn("large".to_owned(), at(0), false);
        assert!(
            reviewed(&thread, "lead", at(-10)),
            "Nobody knows yet that it fails"
        );
        thread.fail_turn("another", at(5000), Failure::ForGood);
        assert!(thread.open_turn().is_some());
        thread.fail_turn("large", at(6000), Failure::ForGood);
        assert_eq!(thread.open_turn(), None);
        assert!(!reviewed(&thread, "lead", at(-10)));

        // The next one goes well, and takes nothing back.
        thread.begin_turn("small".to_owned(), at(20_000), false);
        thread.end_turn("small", at(22_000));
        thread.fail_turn("small", at(23_000), Failure::ForGood);
        assert!(reviewed(&thread, "lead", at(19_990)));
        assert!(!reviewed(&thread, "lead", at(-10)));
    }

    #[test]
    fn a_person_is_asked_when_the_review_has_failed_and_not_before() {
        let since = |turns, asked| asks_a_person_since("lead", at(asked), &[reviewer(turns)]);
        assert_eq!(since(vec![], 0), Some(at(0)));
        let large = failed(40, 6000, Failure::ForGood);
        assert_eq!(since(vec![large.clone()], 0), Some(at(6000)));
        // Two reviews failed that can both be the one
        let later = failed(6100, 9000, Failure::ForGood);
        assert_eq!(
            since(vec![large.clone(), later.clone()], 5500),
            Some(at(9000))
        );
        assert_eq!(since(vec![large, later], 7000), Some(at(9000)));
    }

    #[test]
    fn a_review_that_ended_well_is_the_last_word() {
        let was = |turns, asked| was_reviewed("lead", at(asked), &[reviewer(turns)]);
        let answered = || turn(1000, Some(3000));
        for (asked, is_said) in [(-1, false), (0, true), (3000, true), (3001, false)] {
            assert_eq!(was(vec![answered()], asked), is_said, "{asked}");
        }
        assert!(!was(vec![turn(1000, None)], 1000));
        for failure in [Failure::ForGood, Failure::TriedAgain] {
            assert!(!was(vec![failed(1000, 3000, failure)], 1000));
            assert!(was(vec![failed(1000, 3000, failure), answered()], 1000));
        }
        assert!(!was_reviewed(
            "other",
            at(1000),
            &[reviewer(vec![answered()])]
        ));
    }

    #[test]
    fn a_review_that_codex_tries_again_asks_nobody_yet() {
        let overloaded = |began| failed(began, began + 1000, Failure::TriedAgain);
        let since = |threads: &[Thread]| asks_a_person_since("lead", at(0), threads);
        let one = |turns| since(&[reviewer(turns)]);
        assert_eq!(one(vec![overloaded(40)]), None);
        assert_eq!(one(vec![overloaded(40), turn(1300, None)]), None);
        assert_eq!(one(vec![overloaded(40), turn(1300, Some(5000))]), None);
        let thrice = vec![overloaded(40), overloaded(1300), overloaded(2700)];
        assert_eq!(one(thrice), None);

        // The next attempt says that the prompt is too large, in the same thread or in another one
        let large = failed(2700, 8000, Failure::ForGood);
        let turns = vec![overloaded(40), overloaded(1300), large.clone()];
        assert_eq!(one(turns), Some(at(8000)));
        let first = reviewer(vec![overloaded(40)]);
        assert_eq!(since(&[reviewer(vec![large]), first]), Some(at(8000)));
        // Turns without any length lead nowhere in a circle
        let at_once = failed(0, 0, Failure::TriedAgain);
        assert_eq!(one(vec![at_once.clone(), at_once]), None);
    }

    #[test]
    fn another_review_that_was_open_then_and_did_not_fail_still_counts() {
        let failed = Turn {
            failed: Some(Failure::ForGood),
            ..turn(1000, Some(7000))
        };
        let both = reviewer(vec![turn(0, Some(1000)), failed]);
        // The first one was open when it was asked. The one that failed began within a second after it.
        assert!(reviewed(&both, "lead", at(990)));
        assert!(!reviewed(&both, "lead", at(1001)));
    }

    #[test]
    fn a_killed_chat_that_is_opened_again_is_idle_and_its_prompt_is_gone() {
        let broken_off = Thread {
            turns: vec![turn(0, Some(9)), turn(1000, None)],
            ..chat()
        };
        assert!(broken_off.can_wait_for(at(2000)));

        let mut again = broken_off.clone();
        again.end_turns_from_before(at(60_000));
        assert_eq!(again.facts(None).unwrap().state, Some(State::Idle));
        assert!(!again.can_wait_for(at(2000)));

        // Its next turn is a new one, and what was asked before it stays gone.
        again.begin_turn("next".to_owned(), at(70_000), true);
        again.end_turns_from_before(at(60_000));
        assert_eq!(again.facts(None).unwrap().state, Some(State::Working));
        assert!(!again.can_wait_for(at(2000)));
        assert!(again.can_wait_for(at(70_001)));

        // A turn that began after the thread was opened goes on.
        let mut same = broken_off.clone();
        same.end_turns_from_before(at(1000));
        assert_eq!(same, broken_off);

        let mut asks = Thread {
            questions: vec![question()],
            ..broken_off
        };
        asks.end_turns_from_before(at(60_000));
        let waits = State::Waiting(Some(WaitingFor::Answer));
        assert_eq!(asks.facts(None).unwrap().state, Some(waits));
    }

    #[test]
    fn a_turn_of_the_reviewer_from_before_a_new_start_answers_no_prompt() {
        let mut old = reviewer(vec![turn(0, None)]);
        assert!(reviewed(&old, "lead", at(90_000)));
        old.end_turns_from_before(at(60_000));
        assert!(!reviewed(&old, "lead", at(90_000)));
    }

    #[test]
    fn a_reviewer_keeps_every_turn_and_others_the_last_ones() {
        let filled = |mut thread: Thread, turns: i64| {
            for number in 0..turns {
                let began = number * 1000;
                let id = format!("turn-{began}");
                // The very first one alone is a person's.
                thread.begin_turn(id.clone(), at(began), number == 0);
                thread.end_turn(&id, at(began + 100));
            }
            thread
        };
        let busy = filled(reviewer(vec![]), 40);
        assert_eq!(busy.turns.len(), 40);
        assert!(
            reviewed(&busy, "lead", at(50)),
            "A command from then still runs"
        );

        let chat = filled(chat(), 40);
        assert_eq!(chat.turns.len(), LAST_TURNS + 1);
        assert_eq!(chat.last_turn_of_a_person().unwrap().began_at, at(0));
        assert_eq!(chat.turns[1].began_at, at(24_000));
        assert_eq!(chat.turns.last().unwrap().began_at, at(39_000));
        assert_eq!(filled(self::chat(), 16).turns.len(), LAST_TURNS);
    }

    #[test]
    fn a_turn_ends_once_and_at_the_latest_with_the_next_one() {
        let mut thread = chat();
        thread.begin_turn("first".to_owned(), at(0), true);
        thread.end_turn("another", at(5));
        assert_eq!(thread.open_turn().unwrap().id, "first");
        thread.begin_turn("second".to_owned(), at(10), false);
        assert_eq!(thread.turns[0].ended_at, Some(at(10)));
        thread.end_turn("second", at(20));
        thread.end_turn("second", at(30));
        thread.end_turns_from_before(at(40));
        assert_eq!(thread.turns[1].ended_at, Some(at(20)));
    }

    #[test]
    fn any_note_since_the_last_turn_of_a_person_says_that_the_hook_runs() {
        let mut thread = chat();
        assert!(!thread.misses_prompts([]), "Nothing is known yet");
        thread.begin_turn("person".to_owned(), at(1000), true);
        assert!(thread.misses_prompts([]));
        assert!(thread.misses_prompts([at(900)]), "That was an earlier turn");
        assert!(!thread.misses_prompts([at(1000)]));

        // A subagent's answer begins a turn, and a person writes into it. The note of the turn before is deleted then.
        thread.begin_turn("answer".to_owned(), at(5000), false);
        assert!(!thread.misses_prompts([at(1008)]));
        assert!(!thread.misses_prompts([at(7000)]));

        thread.answers_itself = true;
        assert!(!thread.misses_prompts([]));
        assert!(!thread.can_wait_for(at(6000)));
    }

    #[test]
    fn a_turn_that_a_subagent_started_is_not_the_last_one_of_a_person() {
        let answer = Turn {
            started_by_a_person: false,
            ..turn(20, None)
        };
        let thread = Thread {
            turns: vec![turn(0, Some(9)), answer.clone()],
            ..chat()
        };
        assert_eq!(thread.open_turn(), Some(&answer));
        assert_eq!(thread.last_turn_of_a_person(), Some(&turn(0, Some(9))));
        assert_eq!(chat().last_turn_of_a_person(), None);
    }

    #[test]
    fn a_name_beats_the_title_and_the_rest_is_passed_on() {
        let thread = Thread {
            title: Some("Make the lamp turn".to_owned()),
            folder: Some("/work/lighthouse".to_owned()),
            project: Some("Lighthouse".to_owned()),
            model: Some("astra".to_owned()),
            effort: Some("high".to_owned()),
            speed: Some(Speed::Fast),
            ..chat()
        };
        let facts = thread.facts(None).unwrap();
        assert_eq!(facts.title, thread.title);
        assert_eq!(
            (facts.folder, facts.project, facts.model, facts.effort),
            (
                thread.folder.clone(),
                thread.project.clone(),
                thread.model.clone(),
                thread.effort.clone()
            )
        );
        assert_eq!((facts.speed, facts.prompts_unseen), (thread.speed, false));
        let named = thread.facts(Some("Lamp")).unwrap();
        assert_eq!(named.title.as_deref(), Some("Lamp"));
    }
}
