//! What is known of one thread, and the agent that it is.

use jiff::Timestamp;
use opsfloor_core::{
    agent::{ParentFrom, Speed, WaitingFor},
    source::{AgentKind, Facts, Parent, State},
};

use crate::{agent, link};

/// What sort of thread it is. The thread's first line says it.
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
    /// A thread that Codex runs for itself, such as its automatic reviewer. It is no agent of anybody.
    Internal {
        /// The thread that it works for, `parent_thread_id`. When the reviewer's turn is over, it has decided about a prompt of that one.
        parent: Option<String>,
    },
}

/// Who answers when a thread asks for permission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Approver {
    /// A person does.
    Person,
    /// Codex's automatic reviewer does. It can still pass a prompt on to a person.
    Reviewer,
    /// Nobody does: Codex answers by itself, as under `codex exec`. So it never waits for permission.
    Nobody,
}

/// A turn that has begun and has no end on file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Turn {
    /// Codex's own ID of it. Its hooks name the same one.
    pub id: String,
    /// When it began.
    pub began_at: Timestamp,
    /// Whether it asked a question and has no answer yet. That is a fixed kind of line, and no reading of the chat (docs/adr/0004).
    pub asks_a_question: bool,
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
    /// Who answers its prompts.
    pub approver: Option<Approver>,
    /// The turn that it is in. `None` when its last one has ended, or it had none yet.
    pub turn: Option<Turn>,
}

impl Thread {
    /// A thread of which only the first line is known. Fill in the rest: `Thread { title, ..Thread::new(id, sort) }`.
    #[must_use]
    pub fn new(id: &str, sort: Sort) -> Self {
        Self {
            id: id.to_owned(),
            sort,
            title: None,
            folder: None,
            project: None,
            model: None,
            effort: None,
            speed: None,
            approver: None,
            turn: None,
        }
    }

    /// The agent that this open thread is, by the rules in `docs/contract.md`. `name` is the one that somebody gave it, and beats the title.
    ///
    /// It is `None` when nothing of it belongs on the list: Codex runs it for itself, or it is a subagent whose turn is over. That one comes
    /// back with its next turn.
    ///
    /// Two things are left for whoever knows them: a wait for permission, and `prompts_unseen`.
    #[must_use]
    pub fn facts(&self, name: Option<&str>) -> Option<Facts> {
        let (kind, parent, top) = match &self.sort {
            Sort::Chat => (AgentKind::Session, None, &self.id),
            Sort::Subagent { session, parent } => {
                self.turn.as_ref()?;
                let kind = AgentKind::Subagent {
                    session: agent(session),
                };
                let parent = Parent {
                    key: agent(parent),
                    from: ParentFrom::Lab,
                };
                (kind, Some(parent), session)
            }
            Sort::Internal { .. } => return None,
        };
        let state = match &self.turn {
            Some(turn) if turn.asks_a_question => State::Waiting(Some(WaitingFor::Answer)),
            Some(_) => State::Working,
            None => State::Idle,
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

    fn turn(asks_a_question: bool) -> Turn {
        Turn {
            id: "turn".to_owned(),
            began_at: "2026-01-01T12:00:00Z".parse().unwrap(),
            asks_a_question,
        }
    }

    fn reader() -> Thread {
        let sort = Sort::Subagent {
            session: "lead".to_owned(),
            parent: "counter".to_owned(),
        };
        Thread::new("reader", sort)
    }

    #[test]
    fn a_chat_works_asks_and_is_idle() {
        let chat = |turn| Thread {
            turn,
            ..Thread::new("lead", Sort::Chat)
        };
        for (turn, state) in [
            (None, State::Idle),
            (Some(turn(false)), State::Working),
            (Some(turn(true)), State::Waiting(Some(WaitingFor::Answer))),
        ] {
            let facts = chat(turn).facts(None).unwrap();
            assert_eq!(facts.state, Some(state));
            assert_eq!(facts.key, agent("lead"));
            assert_eq!(facts.kind, AgentKind::Session);
            assert_eq!(facts.parent, None);
            assert_eq!(facts.open_url.as_deref(), Some("codex://threads/lead"));
        }
    }

    #[test]
    fn a_subagent_is_there_only_during_a_turn_and_opens_the_thread_at_the_top() {
        assert_eq!(reader().facts(None), None);
        let facts = Thread {
            turn: Some(turn(false)),
            ..reader()
        }
        .facts(None)
        .unwrap();
        assert_eq!(facts.kind.session(), Some(&agent("lead")));
        assert_eq!(facts.parent.unwrap().key, agent("counter"));
        assert_eq!(facts.open_url.as_deref(), Some("codex://threads/lead"));
    }

    #[test]
    fn what_codex_runs_for_itself_is_no_agent() {
        let sort = Sort::Internal {
            parent: Some("lead".to_owned()),
        };
        let reviewer = Thread {
            turn: Some(turn(false)),
            ..Thread::new("reviewer", sort)
        };
        assert_eq!(reviewer.facts(Some("Approval review")), None);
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
            ..Thread::new("lead", Sort::Chat)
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
