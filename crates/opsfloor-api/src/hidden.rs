//! Finds subagents that nobody gets to see.
//!
//! A subagent is on the floor only while its session is. When a source names a session that never comes, the page shows neither, and
//! looks as if all were well. So the log says it, once for each subagent.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use opsfloor_core::{
    agent::{AgentId, AgentKey},
    event::Event,
    source::{Facts, Report, SILENT_AFTER, SourceId, SourceReport, State},
};
use tokio::time::Instant;
use tracing::warn;

/// How long a subagent may be ahead of its session. Two sources see the two, and either can be first.
pub(crate) const PATIENCE: Duration = SILENT_AFTER;

/// A subagent that a source reported and that is not on the floor.
struct Missing {
    key: AgentKey,
    session: AgentKey,
    since: Instant,
}

/// Which subagents are hidden, and which of them the log has named.
#[derive(Default)]
pub(crate) struct Hidden {
    on_floor: BTreeSet<AgentId>,
    /// By the source that reported them. A source is in here from its first snapshot on, as on the floor.
    missing: BTreeMap<SourceId, BTreeMap<AgentId, Missing>>,
    told: BTreeSet<AgentId>,
}

impl Hidden {
    /// Takes in a report, before the floor does.
    pub(crate) fn hear(&mut self, report: &SourceReport, now: Instant) {
        let source = &report.source;
        match &report.report {
            Report::Snapshot(all) => {
                let before = self.missing.remove(source).unwrap_or_default();
                let missing = all
                    .iter()
                    .filter_map(|facts| self.missing_one(facts, &before, now))
                    .collect();
                self.missing.insert(source.clone(), missing);
            }
            Report::Changed(facts) => {
                if let Some(mut missing) = self.missing.remove(source) {
                    let found = self.missing_one(facts, &missing, now);
                    missing.remove(&AgentId::of(&facts.key));
                    missing.extend(found);
                    self.missing.insert(source.clone(), missing);
                }
            }
            Report::Gone(key) => {
                if let Some(missing) = self.missing.get_mut(source) {
                    missing.remove(&AgentId::of(key));
                }
            }
            // Cards have no subagents.
            Report::Cards(_) | Report::Heartbeat => {}
        }
    }

    /// Takes in what the floor made of it.
    pub(crate) fn follow(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Agent { agent } => {
                    self.on_floor.insert(agent.id);
                    for missing in self.missing.values_mut() {
                        missing.remove(&agent.id);
                    }
                }
                Event::AgentLeft { id } => {
                    self.on_floor.remove(id);
                    // The floor forgets the subagents of a session that leaves. They are over, and not hidden.
                    for missing in self.missing.values_mut() {
                        missing.retain(|_, one| AgentId::of(&one.session) != *id);
                    }
                }
                Event::Snapshot { .. }
                | Event::Site { .. }
                | Event::Light { .. }
                | Event::Heartbeat { .. } => {}
            }
        }
    }

    /// When [`Self::tell`] has something to say, unless the session comes first.
    pub(crate) fn next_look(&self) -> Option<Instant> {
        self.missing
            .values()
            .flat_map(BTreeMap::values)
            .map(|one| one.since + PATIENCE)
            .min()
    }

    /// Names in the log each subagent that was hidden for too long.
    pub(crate) fn tell(&mut self, now: Instant) {
        for (source, missing) in &mut self.missing {
            missing.retain(|id, one| {
                if now < one.since + PATIENCE {
                    return true;
                }
                if self.told.insert(*id) {
                    warn!(
                        %source,
                        lab = one.key.lab.as_str(),
                        subagent = ?one.key.lab_id,
                        session = ?one.session.lab_id,
                        "A subagent is not shown, since no source says that its session runs"
                    );
                }
                false
            });
        }
    }

    /// Whether the page lacks this one. One that has ended, or of which nobody says what it does, would not be missed.
    fn missing_one(
        &self,
        facts: &Facts,
        before: &BTreeMap<AgentId, Missing>,
        now: Instant,
    ) -> Option<(AgentId, Missing)> {
        let session = facts.kind.session()?;
        let id = AgentId::of(&facts.key);
        let is_no_loss = matches!(facts.state, None | Some(State::Ended));
        if is_no_loss || self.on_floor.contains(&id) {
            return None;
        }
        let missing = Missing {
            key: facts.key.clone(),
            session: session.clone(),
            since: before.get(&id).map_or(now, |one| one.since),
        };
        Some((id, missing))
    }
}
