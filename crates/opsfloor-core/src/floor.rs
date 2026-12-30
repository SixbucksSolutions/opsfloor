//! The picture of who runs, made of what every source said.
//!
//! It has no clock and no thread of its own. Whoever owns it hands in each report with the time, and sends out the events that
//! come back. In OpsFloor that is the API.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use jiff::Timestamp;
use tokio::time::Instant;

use crate::{
    agent::{Agent, AgentId, Kind, Status},
    event::Event,
    place::{Call, Project, Site, SiteId},
    source::{Facts, Parent, Report, SILENT_AFTER, SourceId, SourceInfo, SourceReport},
};

/// The time, twice. One clock is for people. The other never jumps, and is what silence is measured with. A test can move that one
/// forward with Tokio's `advance`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Now {
    /// For people.
    pub wall: Timestamp,
    /// For measuring.
    pub instant: Instant,
}

impl Now {
    /// Reads both clocks.
    #[must_use]
    pub fn read() -> Self {
        Self {
            wall: Timestamp::now(),
            instant: Instant::now(),
        }
    }
}

/// A report came from a source that nobody added.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("No source is named {0}")]
pub struct UnknownSource(pub SourceId);

/// One source, and all that it said.
#[derive(Debug)]
struct Held {
    info: SourceInfo,
    facts: BTreeMap<AgentId, Facts>,
    /// When it last reported. `None` until its first report.
    heard: Option<Now>,
    /// Whether it reports. It does not before its first report, nor after [`SILENT_AFTER`] without one.
    reporting: bool,
}

/// Who runs, where, and who calls.
#[derive(Debug, Default)]
pub struct Floor {
    /// In the order of their names, which decides when two of them state the same field.
    sources: BTreeMap<SourceId, Held>,
    agents: BTreeMap<AgentId, Agent>,
    sites: BTreeMap<SiteId, Site>,
    /// Since when each agent that waits does so.
    waiting_since: BTreeMap<AgentId, Timestamp>,
}

impl Floor {
    /// A floor with no source and no agent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a source, before its first report. Until that report, its machine is shown as one that does not report. A source that is
    /// there already stays as it is.
    pub fn add_source(&mut self, info: SourceInfo, now: Now) -> Vec<Event> {
        self.sources.entry(info.id.clone()).or_insert(Held {
            info,
            facts: BTreeMap::new(),
            heard: None,
            reporting: false,
        });
        self.refresh(now)
    }

    /// Takes in a report, and says what changed.
    ///
    /// # Errors
    ///
    /// [`UnknownSource`] when nobody added the source. Nothing changed then.
    pub fn take(&mut self, report: SourceReport, now: Now) -> Result<Vec<Event>, UnknownSource> {
        let Some(held) = self.sources.get_mut(&report.source) else {
            return Err(UnknownSource(report.source));
        };
        held.heard = Some(now);
        held.reporting = true;
        match report.report {
            Report::Snapshot(all) => {
                held.facts = all
                    .into_iter()
                    .map(|facts| (AgentId::of(&facts.key), facts))
                    .collect();
            }
            Report::Changed(facts) => {
                held.facts.insert(AgentId::of(&facts.key), *facts);
            }
            Report::Gone(key) => {
                held.facts.remove(&AgentId::of(&key));
            }
            Report::Heartbeat => {}
        }
        Ok(self.refresh(now))
    }

    /// When [`Self::notice_silence`] has to be called next, unless a report comes first. `None` while no source reports.
    #[must_use]
    pub fn next_silence(&self) -> Option<Instant> {
        self.sources
            .values()
            .filter(|held| held.reporting)
            .filter_map(|held| held.heard?.instant.checked_add(SILENT_AFTER))
            .min()
    }

    /// Makes the agents of each source that has been silent for too long `unknown`, and says what changed.
    pub fn notice_silence(&mut self, now: Now) -> Vec<Event> {
        for held in self.sources.values_mut() {
            let silent_for = held.heard.map_or(Duration::ZERO, |heard| {
                now.instant.saturating_duration_since(heard.instant)
            });
            if silent_for >= SILENT_AFTER {
                held.reporting = false;
            }
        }
        self.refresh(now)
    }

    /// The event that a client gets first.
    #[must_use]
    pub fn snapshot(&self) -> Event {
        Event::Snapshot {
            agents: self.agents(),
            sites: self.sites(),
        }
    }

    /// Every agent.
    #[must_use]
    pub fn agents(&self) -> Vec<Agent> {
        self.agents.values().cloned().collect()
    }

    /// Every machine.
    #[must_use]
    pub fn sites(&self) -> Vec<Site> {
        self.sites.values().cloned().collect()
    }

    /// Every project that an agent works on now, by name.
    #[must_use]
    pub fn projects(&self) -> Vec<Project> {
        let mut counts = BTreeMap::<&str, u32>::new();
        for name in self
            .agents
            .values()
            .filter_map(|agent| agent.project.as_deref())
        {
            let count = counts.entry(name).or_default();
            *count = count.saturating_add(1);
        }
        counts
            .into_iter()
            .map(|(name, agents)| Project {
                name: name.to_owned(),
                agents,
            })
            .collect()
    }

    /// Every agent that cannot go on without a person, the one that has waited longest first.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        let mut calls: Vec<Call> = self
            .waiting_since
            .iter()
            .map(|(id, began_at)| Call {
                agent: *id,
                waiting_for: self.agents.get(id).and_then(|agent| agent.waiting_for),
                began_at: *began_at,
            })
            .collect();
        calls.sort_by_key(|call| call.began_at);
        calls
    }

    /// Makes the picture anew, and says what is different from the last one.
    fn refresh(&mut self, now: Now) -> Vec<Event> {
        let sites = self.merged_sites();
        let agents = self.merged_agents();
        let mut events = Vec::new();
        for (id, site) in &sites {
            let before = self.sites.get(id);
            if before.is_none_or(|before| !same_site(before, site)) {
                events.push(Event::Site { site: site.clone() });
            }
        }
        for (id, agent) in &agents {
            let before = self.agents.get(id);
            if before.is_none_or(|before| !same_agent(before, agent)) {
                events.push(Event::Agent {
                    agent: agent.clone(),
                });
            }
        }
        for id in self.agents.keys().filter(|id| !agents.contains_key(id)) {
            events.push(Event::AgentLeft { id: *id });
        }
        self.waiting_since = agents
            .iter()
            .filter(|(_, agent)| agent.status == Status::Waiting)
            .map(|(id, _)| (*id, self.waiting_since.get(id).copied().unwrap_or(now.wall)))
            .collect();
        self.sites = sites;
        self.agents = agents;
        events
    }

    fn merged_sites(&self) -> BTreeMap<SiteId, Site> {
        let mut sites = BTreeMap::<SiteId, Site>::new();
        for held in self.sources.values() {
            let heard = held.heard.map(|heard| heard.wall);
            let site = &held.info.site;
            sites
                .entry(site.id.clone())
                .and_modify(|known| {
                    known.reporting &= held.reporting;
                    // `None` is smaller than any time, and means that one never reported.
                    known.seen_at = known.seen_at.min(heard);
                })
                .or_insert_with(|| Site {
                    id: site.id.clone(),
                    kind: site.kind,
                    name: site.name.clone(),
                    reporting: held.reporting,
                    seen_at: heard,
                });
        }
        sites
    }

    fn merged_agents(&self) -> BTreeMap<AgentId, Agent> {
        let ids: BTreeSet<AgentId> = self
            .sources
            .values()
            .flat_map(|held| held.facts.keys().copied())
            .collect();
        ids.into_iter()
            .filter(|id| !self.session_is_over(*id))
            .filter_map(|id| Some((id, self.merged_agent(id)?)))
            .collect()
    }

    /// What each source says about one agent: first those that report, then the silent ones, each in the order of their names.
    fn said_of(&self, id: AgentId) -> impl Iterator<Item = (&Held, &Facts)> {
        let with = move |reporting: bool| {
            self.sources
                .values()
                .filter(move |held| held.reporting == reporting)
                .filter_map(move |held| Some((held, held.facts.get(&id)?)))
        };
        with(true).chain(with(false))
    }

    /// Whether this is a subagent of a session that is known and not on the floor. A subagent runs inside its session. So when a
    /// session's program is killed, its subagents leave with it, though the source that sees them may not know why.
    fn session_is_over(&self, id: AgentId) -> bool {
        let mut seen = BTreeSet::new();
        let mut at = id;
        // Records that name each other as parents would go around forever.
        while seen.insert(at) {
            let Some((_, facts)) = self.said_of(at).next() else {
                return false;
            };
            if facts.kind == Kind::Session {
                return self.said_of(at).all(|(_, facts)| facts.state.is_none());
            }
            let Some(parent) = self.parent_of(at) else {
                return false;
            };
            at = AgentId::of(&parent.key);
        }
        false
    }

    /// The parent that we are surest of.
    fn parent_of(&self, id: AgentId) -> Option<&Parent> {
        let mut best: Option<&Parent> = None;
        for parent in self
            .said_of(id)
            .filter_map(|(_, facts)| facts.parent.as_ref())
        {
            if best.is_none_or(|best| parent.from > best.from) {
                best = Some(parent);
            }
        }
        best
    }

    /// One agent, made of what all sources say. `None` when none states its status.
    fn merged_agent(&self, id: AgentId) -> Option<Agent> {
        let (stated_by, state) = self
            .said_of(id)
            .find_map(|(held, facts)| Some((held, facts.state?)))?;
        let (_, first) = self.said_of(id).next()?;
        let (status, waiting_for) = if stated_by.reporting {
            state.fields()
        } else {
            (Status::Unknown, None)
        };
        let parent = self.parent_of(id);
        let text = |field: fn(&Facts) -> &Option<String>| {
            self.said_of(id).find_map(|(_, facts)| field(facts).clone())
        };
        Some(Agent {
            id,
            lab_id: first.key.lab_id.clone(),
            lab: first.key.lab.clone(),
            kind: first.kind,
            parent: parent.map(|parent| AgentId::of(&parent.key)),
            parent_from: parent.map(|parent| parent.from),
            model: text(|facts| &facts.model),
            effort: text(|facts| &facts.effort),
            site: stated_by.info.site.id.clone(),
            project: text(|facts| &facts.project),
            folder: text(|facts| &facts.folder),
            ticket: text(|facts| &facts.ticket),
            title: text(|facts| &facts.title),
            status,
            waiting_for,
            // A count of what runs now. From a silent source it would be a guess.
            commands: self
                .said_of(id)
                .filter(|(held, _)| held.reporting)
                .find_map(|(_, facts)| facts.commands),
            owner: self.said_of(id).find_map(|(_, facts)| facts.owner),
            open_url: text(|facts| &facts.open_url),
            seen_at: stated_by.heard?.wall,
        })
    }
}

/// Whether nothing changed that a client has to hear of.
fn same_agent(before: &Agent, after: &Agent) -> bool {
    let seen_at = after.seen_at;
    *after
        == Agent {
            seen_at,
            ..before.clone()
        }
}

/// Whether nothing changed that a client has to hear of.
fn same_site(before: &Site, after: &Site) -> bool {
    let seen_at = after.seen_at;
    *after
        == Site {
            seen_at,
            ..before.clone()
        }
}
