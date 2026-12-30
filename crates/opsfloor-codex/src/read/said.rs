//! What the lines of a thread's file say together.
//!
//! RFC 2119 keywords; the capitals are load-bearing. The rules are in `docs/contract.md`, "The agents of Codex".

use jiff::Timestamp;
use opsfloor_core::agent::Speed;

use super::{
    Prompt,
    before::Base,
    calls::Calls,
    line::{Item, Line, Made, Payload, Settings, Source, Title},
};
use crate::thread::{Asking, Asks, Question, Sort, Thread};

/// The first line does not say which thread this is, so nothing that comes after it can be understood.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct NoThread;

/// All that the lines so far say.
#[derive(Debug, Default)]
pub(super) struct Said {
    /// `None` before the first line.
    thread: Option<Thread>,
    /// How many lines there were.
    lines: u64,
    /// The first line that is the thread's own. What stands before it was copied from the parent.
    own_from: u64,
    /// The file that this one goes on from.
    base: Option<Base>,
    /// The time of the last line that had one.
    last: Timestamp,
    /// What began the turn that is open.
    begun_by: BegunBy,
    /// The calls of the last turn.
    calls: Calls,
    /// Whether Codex refuses more access by itself in the turn that is open. It can change with each turn.
    refuses_access: bool,
    /// In which turn each open question was asked, in the order of the thread's questions.
    asked_in: Vec<Option<String>>,
}

/// What began a turn. The line of its beginning does not always say it, and then the first message in it does.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum BegunBy {
    #[default]
    NotSaid,
    Known,
}

impl Said {
    /// The thread, as all lines so far say it.
    pub(super) const fn thread(&self) -> Option<&Thread> {
        self.thread.as_ref()
    }

    pub(super) const fn thread_mut(&mut self) -> Option<&mut Thread> {
        self.thread.as_mut()
    }

    pub(super) const fn base(&self) -> Option<&Base> {
        self.base.as_ref()
    }

    /// The number of the line that comes next, from 1.
    pub(super) const fn next_line(&self) -> u64 {
        self.lines + 1
    }

    /// Passes a line over that nobody can understand.
    pub(super) fn skip(&mut self) -> Result<(), NoThread> {
        if self.thread.is_none() {
            return Err(NoThread);
        }
        self.lines += 1;
        Ok(())
    }

    /// Whether this line was copied from the thread's parent. Nothing of it counts.
    pub(super) fn is_copied(&self, line: &Line) -> bool {
        self.thread.is_some() && line.ordinal.unwrap_or(self.lines) < self.own_from
    }

    /// Takes in one line.
    pub(super) fn take(&mut self, line: Line) -> Result<(), NoThread> {
        let copied = self.is_copied(&line);
        let number = self.next_line();
        let Some(thread) = &mut self.thread else {
            return self.begin(line);
        };
        self.lines += 1;
        if copied {
            return Ok(());
        }
        if let Some(at) = time(&line) {
            self.last = at;
        }
        let at = self.last;
        let said = line.payload;
        match (line.kind.as_deref(), said.kind.as_deref()) {
            (Some("turn_context"), _) => {
                keep(&mut thread.folder, said.cwd);
                keep(&mut thread.model, said.model);
                thread.effort = said.effort;
                self.refuses_access = said.approval_policy.refuses_access;
            }
            (Some("token_usage_record"), _) => self.calls.answered(at),
            (Some("event_msg"), Some("thread_settings_applied")) => {
                if let Some(settings) = said.thread_settings {
                    apply(thread, settings);
                }
            }
            (Some("event_msg"), Some("task_started" | "turn_started")) => {
                self.begin_turn(said, at);
            }
            (Some("event_msg"), Some("task_complete" | "turn_complete")) => {
                if let Some(id) = said.turn_id {
                    if let Some(failure) = said.error.0 {
                        thread.fail_turn(&id, at, failure);
                    } else {
                        thread.end_turn(&id, at);
                    }
                }
            }
            (Some("event_msg"), Some("turn_aborted")) => self.abort_turn(said.turn_id, at),
            (Some("event_msg"), Some("item_completed")) => self.item(said.item, said.turn_id, at),
            // A thread that an older Codex began goes on in its old form
            (Some("event_msg"), Some("user_message")) => self.person_writes(said.message),
            (Some("event_msg"), Some("agent_message")) => {
                if is_question(said.delivery.as_deref(), said.questions.0) {
                    // That form has no ID of the call
                    self.ask(format!("line {number}"), None, at);
                }
            }
            (Some("response_item"), Some("agent_message")) => self.begun_by = BegunBy::Known,
            (Some("response_item"), Some("function_call" | "custom_tool_call")) => {
                if let Some(id) = &said.call_id {
                    let asks = asks(&said).into_iter();
                    let asks = asks.filter(|what| *what != Asks::Access || !self.refuses_access);
                    thread.asking.extend(asks.map(|what| Asking {
                        id: id.clone(),
                        asked_at: at,
                        what,
                    }));
                }
                self.calls.begin(said, at);
            }
            (Some("response_item"), Some("function_call_output" | "custom_tool_call_output")) => {
                if let Some(id) = said.call_id {
                    thread.asking.retain(|asking| asking.id != id);
                    self.calls.end(&id, at);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether this prompt is over.
    pub(super) fn is_over(&self, prompt: &Prompt) -> bool {
        let Some(thread) = &self.thread else {
            return false;
        };
        let turns = &thread.turns;
        // The turn that it names has to have run at that moment. A script goes on when its turn is over, and asks in a later one under the name of
        // the first.
        let named = turns.iter().rfind(|turn| {
            Some(&turn.id) == prompt.turn_id.as_ref()
                && turn
                    .ended_at
                    .is_none_or(|ended_at| ended_at >= prompt.asked_at)
        });
        let by_time = || turns.iter().rfind(|turn| turn.began_at <= prompt.asked_at);
        match named.or_else(by_time) {
            // One that ended before the note was written is not its turn. That one is not on file yet.
            Some(turn) => turn.ended_at.map_or_else(
                || self.calls.show_an_answer(prompt.asked_at),
                |ended_at| ended_at >= prompt.asked_at,
            ),
            // It was so long ago that the thread does not hold its turn anymore, or there is none yet
            None => !turns.is_empty(),
        }
    }

    /// The first line, which is always about the thread itself.
    fn begin(&mut self, line: Line) -> Result<(), NoThread> {
        let at = time(&line);
        let said = line.payload;
        let (Some("session_meta"), Some(id)) = (line.kind.as_deref(), said.id) else {
            return Err(NoThread);
        };
        let answers_itself = matches!(&said.source, Source::Word(word) if word == "exec");
        let (sort, task) = sort(
            said.source,
            said.thread_source.as_deref(),
            said.parent_thread_id,
            said.session_id,
        );
        let task = said.agent_path.or(task);
        self.lines = 1;
        self.own_from = said.subagent_history_start_ordinal.unwrap_or_default();
        self.last = at.unwrap_or_default();
        let base = said.history_base;
        self.base = base
            .thread_id
            .zip(base.end_ordinal_exclusive)
            .map(|(file, end)| Base { file, end });
        self.thread = Some(Thread {
            title: task.as_deref().and_then(last_name),
            folder: said.cwd,
            answers_itself,
            ..Thread::new(id, sort)
        });
        Ok(())
    }

    fn begin_turn(&mut self, said: Payload, at: Timestamp) {
        let (Some(thread), Some(id)) = (&mut self.thread, said.turn_id) else {
            return;
        };
        self.calls.new_turn();
        self.refuses_access = false;
        self.begun_by = BegunBy::NotSaid;
        if let Some(begun) = said.turn_attribution {
            // The first line of the file stays as it is when somebody opens a chat of `codex exec` in the app. This one says who runs it now.
            thread.answers_itself = begun.turn_trigger.as_deref() == Some("exec");
            if begun.parent_turn_id.is_some() || begun.initiating_agent_path.is_some() {
                self.begun_by = BegunBy::Known;
            }
        }
        thread.begin_turn(id, at, false);
    }

    fn abort_turn(&mut self, id: Option<String>, at: Timestamp) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        let Some(id) = id.or_else(|| thread.open_turn().map(|turn| turn.id.clone())) else {
            return;
        };
        thread.end_turn(&id, at);
        // Whoever stops the turn that asked drops its questions
        let mut asked_in = self.asked_in.iter();
        thread
            .questions
            .retain(|_| asked_in.next() != Some(&Some(id.clone())));
        self.asked_in.retain(|turn| turn.as_ref() != Some(&id));
    }

    fn item(&mut self, item: Item, turn: Option<String>, at: Timestamp) {
        match item.kind.as_deref() {
            Some("UserMessage") => self.person_writes(item.content),
            Some("AgentMessage") if is_question(item.delivery.as_deref(), item.questions.0) => {
                let id = item.id.unwrap_or_default();
                self.ask(id, turn, at);
            }
            _ => {}
        }
    }

    /// Whatever a person writes, every question is over by that. Nothing says whether it is an answer.
    fn person_writes(&mut self, message: Title) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        thread.questions.clear();
        self.asked_in.clear();
        thread.title = thread.title.take().or(message.text);
        let begun_by = std::mem::replace(&mut self.begun_by, BegunBy::Known);
        if begun_by == BegunBy::NotSaid
            && let Some(turn) = thread.turns.last_mut()
            && turn.ended_at.is_none()
        {
            turn.started_by_a_person = true;
        }
    }

    fn ask(&mut self, id: String, turn: Option<String>, asked_at: Timestamp) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        self.asked_in
            .push(turn.or_else(|| thread.open_turn().map(|turn| turn.id.clone())));
        thread.questions.push(Question { id, asked_at });
    }
}

/// What this call, or the script that it runs, asks a person for by its name.
fn asks(call: &Payload) -> Vec<Asks> {
    let (access, question) = match (call.namespace.as_deref(), call.name.as_deref()) {
        (None, Some("exec")) => (call.input.asks_for_access, call.input.asks_a_question),
        // A model that has no scripts calls the tool itself (read at 0.180.0 on 2026-12-30, not tried)
        (Some("permissions"), Some("request_permissions")) => (true, false),
        (Some("message_user"), Some("request_user_input")) => (false, true),
        _ => (false, false),
    };
    let access = access.then_some(Asks::Access);
    let question = question.then_some(Asks::Question);
    access.into_iter().chain(question).collect()
}

/// What sort of thread it is, and the name of its task where another agent gave it one.
fn sort(
    source: Source,
    kind: Option<&str>,
    parent: Option<String>,
    session: Option<String>,
) -> (Sort, Option<String>) {
    let made = match source {
        Source::Made(made) => made,
        Source::Missing | Source::Word(_) => Made::default(),
    };
    let by = made.subagent;
    let is_internal = by.is_some() || made.internal.is_some();
    let (spawn, other) = by.map_or((None, None), |by| (by.thread_spawn, by.other));
    let is_spawned = spawn.is_some();
    let spawn = spawn.unwrap_or_default();
    let parent = parent.or(spawn.parent_thread_id);
    let reviews = kind == Some("guardian_review")
        || [&other, &made.internal]
            .into_iter()
            .any(|by| by.as_deref() == Some("guardian"));
    let sort = match parent {
        Some(of) if reviews => Sort::Reviewer { of },
        Some(parent) if is_spawned || (kind == Some("subagent") && !is_internal) => {
            Sort::Subagent {
                session: session.unwrap_or_else(|| parent.clone()),
                parent,
            }
        }
        _ if is_internal || reviews || kind == Some("memory_consolidation") => Sort::Internal,
        _ => Sort::Chat,
    };
    (sort, spawn.agent_path)
}

/// The name of a subagent's task is the last one on the way to it, such as `inner` in `/root/outer/inner`.
fn last_name(path: &str) -> Option<String> {
    path.rsplit('/')
        .find(|name| !name.is_empty())
        .map(str::to_owned)
}

/// A second tool of Codex writes the same kind of line for a message that wants no answer, and that one has no questions.
fn is_question(delivery: Option<&str>, has_questions: bool) -> bool {
    delivery == Some("async") && has_questions
}

fn apply(thread: &mut Thread, settings: Settings) {
    keep(&mut thread.folder, settings.cwd);
    keep(&mut thread.model, settings.model);
    thread.effort = settings.reasoning_effort;
    thread.speed = match settings.service_tier.as_deref() {
        Some("default") => Some(Speed::Standard),
        Some("priority") => Some(Speed::Fast),
        Some("ultrafast") => Some(Speed::Ultrafast),
        _ => None,
    };
}

/// The last value counts, and a line that has none takes nothing back.
fn keep(place: &mut Option<String>, value: Option<String>) {
    if value.is_some() {
        *place = value;
    }
}

fn time(line: &Line) -> Option<Timestamp> {
    line.timestamp.as_deref()?.parse().ok()
}
