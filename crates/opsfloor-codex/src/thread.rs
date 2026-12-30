//! What is known of one thread, and the agent that it is.

use jiff::{SignedDuration, Timestamp};
use opsfloor_core::{
    agent::{ParentFrom, Speed, WaitingFor},
    source::{AgentKind, Facts, Parent, State},
};

use crate::{agent, link};

/// How many of its last turns a [`Thread`] holds at least, when it had so many.
pub const LAST_TURNS: usize = 16;

/// How long after the hook's note a turn of the reviewer can begin and still be about that prompt. It came 0.01 to 0.02 seconds after the note
/// (`#0084`, tried on 2026-12-30). Whoever asks [`Thread::reviewed`] MUST wait this long after the note before a `false` counts.
pub const REVIEW_BEGINS_WITHIN: SignedDuration = SignedDuration::from_secs(1);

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
}

/// A question to a person that has no answer yet. That is a fixed kind of line, and no reading of the chat (docs/adr/0004).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    /// Codex's own ID of the call that asks.
    pub id: String,
    /// When it was asked, by the time of the line.
    pub asked_at: Timestamp,
}

/// What all lines of one thread's file say together. What they do not say is `None`, and never a guess.
///
/// It says nothing about a wait for permission, since the file does not.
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
    /// Who answers otherwise is not in here: `approvals_reviewer` in the file can be wrong. [`Thread::reviewed`] tells it.
    pub answers_itself: bool,
    /// Its last turns, the oldest first: at least [`LAST_TURNS`], and always the last one that a person started, however old that is.
    pub turns: Vec<Turn>,
    /// Every question that is still open, the oldest first. A thread can be idle with one, since newer models ask and end their turn. Which line
    /// ends a question is the reader's to know, and it then takes the question out.
    pub questions: Vec<Question>,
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
        }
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

    /// Whether this thread is the reviewer of the thread `asking`, and answers what that one asked at this moment, by the rule of `#0084`: it was in
    /// a turn then, or began one within [`REVIEW_BEGINS_WITHIN`]. Such a prompt is nobody's to answer, and any other one is a person's.
    ///
    /// It looks at the time alone, since the reviewer's file does not name the prompt. While it is busy, Codex reviews a second prompt in a copy of
    /// it that leaves no file, so a turn that was open counts for that one too.
    #[must_use]
    pub fn reviewed(&self, asking: &str, asked_at: Timestamp) -> bool {
        matches!(&self.sort, Sort::Reviewer { of } if of == asking)
            && self.turns.iter().any(|turn| {
                turn.began_at.duration_since(asked_at) <= REVIEW_BEGINS_WITHIN
                    && turn.ended_at.is_none_or(|ended_at| ended_at >= asked_at)
            })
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
        for (asked, reviewed) in [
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
            assert_eq!(busy.reviewed("lead", at(asked)), reviewed, "{asked} ms");
        }
        assert!(!busy.reviewed("reader", at(50)), "It is another one's");
        assert!(reviewer(vec![turn(0, None)]).reviewed("lead", at(60_000)));
        assert!(!reviewer(vec![]).reviewed("lead", at(0)));
        let chat = Thread {
            turns: vec![turn(0, None)],
            ..chat()
        };
        assert!(!chat.reviewed("lead", at(0)), "It is no reviewer");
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
