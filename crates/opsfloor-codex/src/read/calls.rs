//! Whether a prompt was answered, by the calls of the turn in which Codex asked.
//!
//! RFC 2119 keywords; the capitals are load-bearing. No line says that a prompt was answered. But while any prompt of a thread waits for a person,
//! Codex holds back the output of each `exec` and of each `wait` of that thread (read in its source at 0.180.0, and tried on 2026-12-30). So such an
//! output says that nothing waits, unless it can have been on its way before the prompt was shown. An answer that comes too early here would take
//! a chat that waits off the light, so in doubt a prompt MUST count as open.
//!
//! The end of a command says nothing more: Codex holds that back too, and it can be the end of another one that ran beside it.

use jiff::{SignedDuration, Timestamp};

use super::line::Payload;

/// How long after the hook's note an output can still have been on its way before the prompt was there. Codex shows the prompt only when the hook
/// has ended, so what counts is the time from the note to that end. The start of PowerShell and of our program is over when the note is made. After it
/// come only their ends, which nobody has measured alone. A whole run took 1.2 seconds at the longest on a laptop with Windows, and nearly all of that
/// is PowerShell (measured on 2026-12-30). Nobody answers a prompt in half a second.
const SHOWN_WITHIN: SignedDuration = SignedDuration::from_millis(500);

/// The tools whose calls never ask for permission. The first ones speak with other agents, and are all in one namespace.
const COLLABORATION: &str = "collaboration";
const NEVER_ASK: [&str; 2] = ["request_user_input_async", "send_message_to_user_async"];

/// A call of a tool that may ask for permission.
#[derive(Debug)]
struct Call {
    /// Codex's own ID of it. It is empty once the call has ended, since nobody asks for it then.
    id: String,
    began_at: Timestamp,
    /// When the answer of the model was whole in which it made this call. Codex writes no output of the call before that, so one that comes right after
    /// can be older than it looks.
    answered_at: Option<Timestamp>,
    ended_at: Option<Timestamp>,
    /// Whether its output is held back while the thread waits for a person.
    held: bool,
}

impl Call {
    /// Its output counts only when it came after this.
    fn counts_after(&self, asked_at: Timestamp) -> Timestamp {
        if !self.held {
            return asked_at;
        }
        self.answered_at
            .map_or(asked_at, |answered_at| answered_at.max(asked_at))
            .saturating_add(SHOWN_WITHIN)
            .unwrap_or(Timestamp::MAX)
    }
}

/// The calls of a turn, in the order of their lines.
#[derive(Debug, Default)]
pub(super) struct Calls {
    of_turn: Vec<Call>,
    /// Whether this thread ever ran a script with `exec`. One can go on in the background when its call is over, and ask from there.
    has_scripts: bool,
}

impl Calls {
    /// Another turn begins.
    pub(super) fn new_turn(&mut self) {
        self.of_turn.clear();
    }

    pub(super) fn begin(&mut self, call: Payload, at: Timestamp) {
        let name = call.name.as_deref().unwrap_or_default();
        if call.namespace.as_deref() == Some(COLLABORATION) || NEVER_ASK.contains(&name) {
            return;
        }
        let held = call.namespace.is_none()
            && matches!(
                (call.kind.as_deref(), name),
                (Some("custom_tool_call"), "exec") | (Some("function_call"), "wait")
            );
        self.has_scripts |= held;
        if let Some(id) = call.call_id {
            self.of_turn.push(Call {
                id,
                began_at: at,
                answered_at: None,
                ended_at: None,
                held,
            });
        }
    }

    pub(super) fn end(&mut self, id: &str, at: Timestamp) {
        let call = self
            .of_turn
            .iter_mut()
            .rfind(|call| call.ended_at.is_none() && call.id == id);
        if let Some(call) = call {
            call.ended_at = Some(at);
            call.id = String::new();
        }
    }

    /// The model's answer is whole, with all of its calls.
    pub(super) fn answered(&mut self, at: Timestamp) {
        for call in self.of_turn.iter_mut().rev() {
            if call.answered_at.is_some() {
                break;
            }
            call.answered_at = Some(at);
        }
    }

    /// Whether nothing waits anymore of what the hook noted at this moment.
    pub(super) fn show_an_answer(&self, asked_at: Timestamp) -> bool {
        let shown_at = asked_at
            .saturating_add(SHOWN_WITHIN)
            .unwrap_or(Timestamp::MAX);
        // It asks nothing for as long as something waits, so one that began after the prompt came and has ended is enough
        let later = |call: &&Call| call.held && call.began_at > shown_at;
        if self
            .of_turn
            .iter()
            .filter(later)
            .any(|call| call.ended_at.is_some())
        {
            return true;
        }
        // The prompt is of one that was open then, and nothing says of which. So all of them have to be over.
        let open: Vec<&Call> = self
            .of_turn
            .iter()
            .filter(|call| call.began_at <= shown_at)
            .filter(|call| {
                call.ended_at
                    .is_none_or(|ended_at| ended_at > call.counts_after(asked_at))
            })
            .collect();
        // A script in the background can have asked too, and only what is held back says something about that
        let is_said = open.iter().any(|call| call.held || !self.has_scripts);
        is_said && open.iter().all(|call| call.ended_at.is_some())
    }
}
