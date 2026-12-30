//! What every reader of Claude Code's records shares.
//!
//! Two sources read them: `opsfloor-claude-sessions` knows what each session does, and `opsfloor-claude-details` knows the rest.
//! Both MUST name an agent with the functions here, so that what they say meets in one agent. RFC 2119 keywords; the capitals are
//! load-bearing.

use opsfloor_core::agent::{AgentKey, Lab};

/// The lab of every agent that Claude Code runs.
pub const LAB: &str = "anthropic";

/// Names a session, by the ID that Claude Code gave it.
#[must_use]
pub fn session(session_id: &str) -> AgentKey {
    AgentKey {
        lab: Lab::new(LAB),
        lab_id: session_id.to_owned(),
    }
}

/// Names a subagent, by the ID of the session that it runs in and its own. Its own may be unique only within the session.
#[must_use]
pub fn subagent(session_id: &str, agent_id: &str) -> AgentKey {
    AgentKey {
        lab: Lab::new(LAB),
        lab_id: format!("{session_id}/{agent_id}"),
    }
}

#[cfg(test)]
mod tests {
    use opsfloor_core::agent::AgentId;

    use super::*;

    #[test]
    fn a_subagent_is_not_its_session() {
        assert_ne!(
            AgentId::of(&session("made-up")),
            AgentId::of(&subagent("made-up", "helper"))
        );
    }

    #[test]
    fn subagents_with_one_id_in_two_sessions_are_two() {
        assert_ne!(
            AgentId::of(&subagent("first", "helper")),
            AgentId::of(&subagent("second", "helper"))
        );
    }
}
