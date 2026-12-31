//! The scripts of a thread that ask a person by the name of a tool, for as long as they run.
//!
//! RFC 2119 keywords; the capitals are load-bearing. A script can go on when its call has an output: that says `Script running with cell ID …`, and the
//! model then calls `wait` with that ID. So a prompt that comes late in a script, or as the second one of it, is held by such a `wait`. Whether the
//! script asks while the `wait` is open, no line says. But a `wait` gives back what there is when its own time is over, unless a person is asked (read
//! in Codex's source at 0.180.0, and tried on 2026-12-30). So only one that is open for longer MUST be taken for a prompt.

use std::collections::BTreeMap;

use jiff::SignedDuration;

use super::{
    line::{Payload, Waits},
    script::Uses,
};
use crate::thread::Asks;

/// How long a `wait` lasts when the model names no time, and how much longer Codex lets one last that is at least so long (read at 0.180.0 on
/// 2026-12-30).
const WAITS_FOR: u64 = 10_000;
const GRACE: SignedDuration = SignedDuration::from_secs(1);

/// Nobody waits for longer, and with it no sum of times can be too large.
const LONGEST: u64 = 24 * 60 * 60 * 1000;

/// What a script asks a person for.
#[derive(Clone, Debug)]
struct Script {
    asks: Vec<Asks>,
    /// Whether it can take long without asking.
    does_more: bool,
}

/// Every script that asks, by the call that is open for it, and by its cell when it goes on without one.
#[derive(Debug, Default)]
pub(super) struct Scripts {
    calls: BTreeMap<String, Script>,
    /// Codex gives each cell another ID. One that is over stays here, since a `wait` for it ends at once.
    cells: BTreeMap<String, Script>,
}

impl Scripts {
    /// What this new call asks a person for, and how long it has to be open before that is sure. `refuses_access` says that Codex answers a call for
    /// more access by itself.
    pub(super) fn begin(
        &mut self,
        call: &Payload,
        refuses_access: bool,
    ) -> (Vec<Asks>, SignedDuration) {
        let of_script = |uses: Uses| Script {
            asks: [
                (uses.access && !refuses_access).then_some(Asks::Access),
                uses.question.then_some(Asks::Question),
            ]
            .into_iter()
            .flatten()
            .collect(),
            does_more: uses.more,
        };
        let mut sure_after = SignedDuration::ZERO;
        let script = match (call.namespace.as_deref(), call.name.as_deref()) {
            (None, Some("exec")) => of_script(call.input),
            (None, Some("wait")) => {
                let cell = call.arguments.cell_id.as_ref();
                let Some(script) = cell.and_then(|cell| self.cells.get(cell)) else {
                    return (Vec::new(), sure_after);
                };
                if script.does_more {
                    sure_after = lasts(&call.arguments);
                }
                script.clone()
            }
            // A model that has no scripts calls the tool itself (read at 0.180.0 on 2026-12-30, not tried)
            (Some("permissions"), Some("request_permissions")) => of_script(Uses {
                access: true,
                ..Uses::default()
            }),
            (Some("message_user"), Some("request_user_input")) => of_script(Uses {
                question: true,
                ..Uses::default()
            }),
            _ => return (Vec::new(), sure_after),
        };
        let asks = script.asks.clone();
        if let Some(id) = &call.call_id
            && !asks.is_empty()
        {
            self.calls.insert(id.clone(), script);
        }
        (asks, sure_after)
    }

    /// This call has its output. `cell` is that of its script when it still runs.
    pub(super) fn end(&mut self, call: &str, cell: Option<String>) {
        let script = self.calls.remove(call);
        if let Some(cell) = cell {
            // Codex counts anew when a chat is opened again, so an ID can be of another script now
            match script {
                Some(script) => self.cells.insert(cell, script),
                None => self.cells.remove(&cell),
            };
        }
    }
}

/// How long this `wait` lasts at most when nobody is asked.
fn lasts(wait: &Waits) -> SignedDuration {
    let time = wait.yield_time_ms.unwrap_or(WAITS_FOR);
    let grace = if time >= WAITS_FOR {
        GRACE
    } else {
        SignedDuration::ZERO
    };
    let time = i64::try_from(time.min(LONGEST)).unwrap_or_default();
    SignedDuration::from_millis(time) + grace
}
