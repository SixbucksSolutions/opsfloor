//! The picture of who runs and who needs a person, made of what every source said.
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
    card::{Card, CardFacts, CardKey, Signature},
    event::Event,
    light::{Call, CallId, Gap, Light, Watched},
    place::{Project, Site, SiteId},
    source::{
        Facts, Parent, Report, SILENT_AFTER, SourceId, SourceInfo, SourceReport, SourceSite, State,
        Watches,
    },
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

/// Why the floor did not take a report.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Refused {
    /// Nobody added the source.
    #[error("No source is named {0}")]
    Unknown(SourceId),
    /// A source of agents reported cards, or the other way round. It does not count as a sign of life either.
    #[error("{0} reported something that it does not watch")]
    Misplaced(SourceId),
}

/// One source, and all that it said.
#[derive(Debug)]
struct Held {
    watches: Watches,
    /// Empty for a source of cards.
    facts: BTreeMap<AgentId, Facts>,
    /// Empty for a source of agents.
    cards: BTreeMap<CardKey, CardFacts>,
    /// When it last reported. `None` until its first snapshot.
    heard: Option<Now>,
    /// Whether it reports. It does not before its first snapshot, nor after [`SILENT_AFTER`] without a report.
    reporting: bool,
}

impl Held {
    /// The machine whose agents it watches. `None` for a source of cards.
    const fn site(&self) -> Option<&SourceSite> {
        match &self.watches {
            Watches::Agents(site) => Some(site),
            Watches::Cards { .. } => None,
        }
    }

    /// What a person calls the place that it watches.
    fn name(&self) -> &str {
        match &self.watches {
            Watches::Agents(site) => &site.name,
            Watches::Cards { name } => name,
        }
    }
}

/// Who runs, where, and who calls.
#[derive(Debug, Default)]
pub struct Floor {
    /// In the order of their names, which decides when two of them state the same field.
    sources: BTreeMap<SourceId, Held>,
    agents: BTreeMap<AgentId, Agent>,
    sites: BTreeMap<SiteId, Site>,
    /// Since when each agent waits, by what its source last said. A source that falls silent does not end that.
    waiting_since: BTreeMap<AgentId, Timestamp>,
    light: Light,
    is_drill: bool,
}

impl Floor {
    /// A floor with no source and no agent.
    #[must_use]
    pub fn new() -> Self {
        let mut floor = Self::default();
        // Nobody watches yet, and it says so.
        floor.light = floor.merged_light(&BTreeMap::new());
        floor
    }

    /// The same for a drill, in which somebody can make a source silent on purpose. It only says so.
    #[must_use]
    pub fn for_a_drill() -> Self {
        Self {
            is_drill: true,
            ..Self::new()
        }
    }

    /// Adds a source, before its first report. Until its first snapshot, its machine is shown as one that does not report. A source
    /// that is there already stays as it is.
    pub fn add_source(&mut self, info: SourceInfo, now: Now) -> Vec<Event> {
        self.sources.entry(info.id.clone()).or_insert(Held {
            watches: info.watches,
            facts: BTreeMap::new(),
            cards: BTreeMap::new(),
            heard: None,
            reporting: false,
        });
        self.refresh(now)
    }

    /// Takes in a report, and says what changed. What comes before a source's first snapshot counts for nothing, not even as a sign
    /// of life: nobody knows yet what the source has not seen.
    ///
    /// # Errors
    ///
    /// [`Refused`] when nobody added the source, or when it reports what it does not watch. Nothing changed then.
    pub fn take(&mut self, report: SourceReport, now: Now) -> Result<Vec<Event>, Refused> {
        let Some(held) = self.sources.get_mut(&report.source) else {
            return Err(Refused::Unknown(report.source));
        };
        let watched = match report.report {
            Report::Snapshot(_) | Report::Changed(_) | Report::Gone(_) => Some(Watched::Agents),
            Report::Cards(_) => Some(Watched::Cards),
            Report::Heartbeat => None,
        };
        if watched.is_some_and(|watched| watched != held.watches.watched()) {
            return Err(Refused::Misplaced(report.source));
        }
        if held.heard.is_none() && !matches!(report.report, Report::Snapshot(_) | Report::Cards(_))
        {
            return Ok(Vec::new());
        }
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
            Report::Cards(all) => {
                held.cards = all
                    .into_iter()
                    .map(|facts| (facts.card.key(), facts))
                    .collect();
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

    /// Makes the agents of each source that has been silent for too long `unknown`, ends its calls, and says what changed.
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
            light: self.light(),
            drill: self.is_drill,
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

    /// Everybody who cannot go on without a person, the one that has waited longest first.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        self.light.calls.clone()
    }

    /// Whether anybody needs a person, who, and what nobody can see.
    #[must_use]
    pub fn light(&self) -> Light {
        self.light.clone()
    }

    /// Makes the picture anew, and says what is different from the last one.
    fn refresh(&mut self, now: Now) -> Vec<Event> {
        self.end_subagents();
        self.waiting_since = self.waits(now);
        let sites = self.merged_sites();
        let agents = self.merged_agents();
        let light = self.merged_light(&agents);
        let mut events = Vec::new();
        for (id, site) in &sites {
            let before = self.sites.get(id);
            if before.is_none_or(|before| !same_site(before, site)) {
                events.push(Event::Site { site: site.clone() });
            }
        }
        // A session comes before its subagents and leaves after them, so a client never has one whose session it does not know.
        for kind in [Kind::Session, Kind::Subagent] {
            for (id, agent) in agents.iter().filter(|(_, agent)| agent.kind == kind) {
                let before = self.agents.get(id);
                if before.is_none_or(|before| !same_agent(before, agent)) {
                    events.push(Event::Agent {
                        agent: agent.clone(),
                    });
                }
            }
        }
        // Between who came and who left, so a client never has a call whose agent it does not know.
        if self.light != light {
            events.push(Event::Light {
                light: light.clone(),
            });
        }
        for kind in [Kind::Subagent, Kind::Session] {
            let left = self.agents.values().filter(|agent| agent.kind == kind);
            for agent in left.filter(|agent| !agents.contains_key(&agent.id)) {
                events.push(Event::AgentLeft { id: agent.id });
            }
        }
        self.sites = sites;
        self.agents = agents;
        self.light = light;
        events
    }

    /// A subagent runs inside its session, and the source that sees it may not know that the session is over. So when a session
    /// leaves, what was said about its subagents goes too, and does not come back with it. When a session has ended and is still
    /// shown, its subagents have ended as well.
    fn end_subagents(&mut self) {
        let shown = |status: fn(State) -> bool| -> BTreeSet<AgentId> {
            self.known()
                .filter(|id| self.kind_of(*id) == Some(Kind::Session))
                .filter(|id| self.state_of(*id).is_some_and(|(_, state)| status(state)))
                .collect()
        };
        let here = shown(|_| true);
        let ended = shown(|state| state == State::Ended);
        let left: BTreeSet<AgentId> = self
            .agents
            .values()
            .filter(|agent| agent.kind == Kind::Session && !here.contains(&agent.id))
            .map(|agent| agent.id)
            .collect();
        for held in self.sources.values_mut() {
            held.facts.retain(|_, facts| {
                let session = facts.kind.session().map(AgentId::of);
                session.is_none_or(|session| !left.contains(&session))
            });
            for facts in held.facts.values_mut() {
                let session = facts.kind.session().map(AgentId::of);
                if facts.state.is_some() && session.is_some_and(|session| ended.contains(&session))
                {
                    facts.state = Some(State::Ended);
                }
            }
        }
    }

    /// Since when each agent waits. One that waited already keeps its moment.
    fn waits(&self, now: Now) -> BTreeMap<AgentId, Timestamp> {
        self.known()
            .filter(|id| self.is_on_floor(*id))
            .filter(|id| matches!(self.state_of(*id), Some((_, State::Waiting(_)))))
            .map(|id| (id, self.waiting_since.get(&id).copied().unwrap_or(now.wall)))
            .collect()
    }

    fn merged_sites(&self) -> BTreeMap<SiteId, Site> {
        let mut sites = BTreeMap::<SiteId, Site>::new();
        for held in self.sources.values() {
            let Some(site) = held.site() else {
                continue;
            };
            let heard = held.heard.map(|heard| heard.wall);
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
        let mut agents: BTreeMap<AgentId, Agent> = self
            .known()
            .filter(|id| self.is_on_floor(*id))
            .filter_map(|id| Some((id, self.merged_agent(id)?)))
            .collect();
        for (id, card) in self.tickets(&by_link(&agents)) {
            if let Some(agent) = agents.get_mut(&id) {
                agent.ticket = Some(card);
            }
        }
        agents
    }

    /// Every card that some source knows, each once. One that reports beats a silent one.
    fn cards(&self) -> BTreeMap<&CardKey, (&Held, &CardFacts)> {
        let mut cards = BTreeMap::new();
        for reporting in [true, false] {
            for held in self.sources.values() {
                if held.reporting == reporting {
                    for (key, facts) in &held.cards {
                        cards.entry(key).or_insert((held, facts));
                    }
                }
            }
        }
        cards
    }

    /// The card that each agent works on: the one that it signed last. One from a silent source stays, as an old title does.
    fn tickets(&self, agents: &BTreeMap<&str, AgentId>) -> BTreeMap<AgentId, Card> {
        let mut last = BTreeMap::<AgentId, (&Signature, &Card)>::new();
        for (_, facts) in self.cards().into_values() {
            for signature in &facts.worked_on {
                let Some(id) = agents.get(&*signature.link) else {
                    continue;
                };
                let known = last.get(id);
                if known.is_none_or(|(known, _)| signature.at > known.at) {
                    last.insert(*id, (signature, &facts.card));
                }
            }
        }
        last.into_iter()
            .map(|(id, (_, card))| (id, card.clone()))
            .collect()
    }

    /// Who needs a person, and what nobody can see.
    fn merged_light(&self, agents: &BTreeMap<AgentId, Agent>) -> Light {
        let mut calls = self.card_calls(agents);
        let have_a_card: BTreeSet<AgentId> = calls.iter().filter_map(|call| call.agent).collect();
        for agent in agents.values() {
            if let Some(began_at) = agent.waiting_since
                && !have_a_card.contains(&agent.id)
            {
                // A subagent runs inside of its session, and its prompt is answered there.
                let session = agent.session.and_then(|id| agents.get(&id));
                let link = agent.open_url.as_ref();
                calls.push(Call {
                    id: CallId::of_agent(agent.id),
                    agent: Some(agent.id),
                    card: None,
                    what: None,
                    waiting_for: agent.waiting_for,
                    answer_url: link.or_else(|| session?.open_url.as_ref()).cloned(),
                    began_at,
                });
            }
        }
        name_as_before(&mut calls, &self.light.calls);
        calls.sort_by_key(|call| (call.began_at, call.id));
        Light::of(
            calls,
            self.gaps(),
            self.unclear(agents),
            self.prompts_unseen(agents),
        )
    }

    /// Of whom a source says that a prompt would not be noticed. One that is unknown is in `unclear`, or a gap stands for it, and one that
    /// has ended asks nothing.
    fn prompts_unseen(&self, agents: &BTreeMap<AgentId, Agent>) -> Vec<AgentId> {
        agents
            .values()
            .filter(|agent| !matches!(agent.status, Status::Unknown | Status::Ended))
            .map(|agent| agent.id)
            .filter(|id| {
                self.said_of(*id)
                    .any(|(held, facts)| held.reporting && facts.prompts_unseen)
            })
            .collect()
    }

    /// Whose source reports and cannot tell what the agent does. Such an agent may wait, and nobody would know.
    fn unclear(&self, agents: &BTreeMap<AgentId, Agent>) -> Vec<AgentId> {
        agents
            .keys()
            .copied()
            .filter(|id| {
                self.state_of(*id)
                    .is_some_and(|(held, state)| held.reporting && state == State::Unknown)
            })
            .collect()
    }

    /// A call for each card that needs a person. When its agent waits at a prompt as well, that is the same call.
    fn card_calls(&self, agents: &BTreeMap<AgentId, Agent>) -> Vec<Call> {
        let by_link = by_link(agents);
        self.cards()
            .into_iter()
            .filter(|(_, (held, _))| held.reporting)
            .filter_map(|(key, (_, facts))| {
                let call = facts.call.as_ref()?;
                let link = call.signed.as_deref();
                let agent = link.and_then(|link| agents.get(by_link.get(link)?));
                let waits = agent.and_then(|agent| agent.waiting_since);
                Some(Call {
                    id: CallId::of_card(key),
                    agent: agent.map(|agent| agent.id),
                    card: Some(facts.card.clone()),
                    what: call.what.clone(),
                    waiting_for: agent.and_then(|agent| agent.waiting_for),
                    answer_url: call.signed.clone(),
                    began_at: waits.map_or(call.since, |waits| waits.min(call.since)),
                })
            })
            .collect()
    }

    /// What nobody can see now: each machine and each service with a silent source, and what no source watches at all.
    fn gaps(&self) -> Vec<Gap> {
        let mut gaps = BTreeMap::<(Watched, Option<&str>), Gap>::new();
        for watched in [Watched::Agents, Watched::Cards] {
            let is_watched = |held: &Held| held.watches.watched() == watched;
            if !self.sources.values().any(is_watched) {
                gaps.insert(
                    (watched, None),
                    Gap {
                        watched,
                        name: None,
                        seen_at: None,
                    },
                );
            }
        }
        for (id, held) in self.sources.iter().filter(|(_, held)| !held.reporting) {
            let watched = held.watches.watched();
            // Two machines can have the same name, and two sources can watch one machine.
            let place = held.site().map_or(id.as_str(), |site| site.id.as_str());
            let seen_at = held.heard.map(|heard| heard.wall);
            gaps.entry((watched, Some(place)))
                // `None` is smaller than any time, and means that one never reported.
                .and_modify(|gap| gap.seen_at = gap.seen_at.min(seen_at))
                .or_insert_with(|| Gap {
                    watched,
                    name: Some(held.name().to_owned()),
                    seen_at,
                });
        }
        gaps.into_values().collect()
    }

    /// Every agent that some source said anything about, each once.
    fn known(&self) -> impl Iterator<Item = AgentId> {
        let ids: BTreeSet<AgentId> = self
            .sources
            .values()
            .flat_map(|held| held.facts.keys().copied())
            .collect();
        ids.into_iter()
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

    fn kind_of(&self, id: AgentId) -> Option<Kind> {
        let (_, facts) = self.said_of(id).next()?;
        Some(facts.kind.kind())
    }

    /// What an agent does, and who says so.
    fn state_of(&self, id: AgentId) -> Option<(&Held, State)> {
        self.said_of(id)
            .find_map(|(held, facts)| Some((held, facts.state?)))
    }

    /// Whether some source states what this agent does, and for a subagent, also what its session does. The session is the one that
    /// its facts name. Its parents do not count: one of them can end before it, and records can name each other in a circle.
    fn is_on_floor(&self, id: AgentId) -> bool {
        let Some((_, facts)) = self.said_of(id).next() else {
            return false;
        };
        self.state_of(id).is_some()
            && facts.kind.session().map(AgentId::of).is_none_or(|session| {
                self.kind_of(session) == Some(Kind::Session) && self.state_of(session).is_some()
            })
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
        let (stated_by, state) = self.state_of(id)?;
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
            kind: first.kind.kind(),
            session: first.kind.session().map(AgentId::of),
            parent: parent.map(|parent| AgentId::of(&parent.key)),
            parent_from: parent.map(|parent| parent.from),
            model: text(|facts| &facts.model),
            effort: text(|facts| &facts.effort),
            speed: self.said_of(id).find_map(|(_, facts)| facts.speed),
            site: stated_by.site()?.id.clone(),
            project: text(|facts| &facts.project),
            folder: text(|facts| &facts.folder),
            // No source of agents knows it.
            ticket: None,
            title: text(|facts| &facts.title),
            status,
            waiting_for,
            waiting_since: self
                .waiting_since
                .get(&id)
                .copied()
                .filter(|_| status == Status::Waiting),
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

/// Which agent has which link. A link that two agents have names neither, since nobody can tell which one signed with it. A subagent
/// that has the link of its own session does not count: the link opens the session.
fn by_link(agents: &BTreeMap<AgentId, Agent>) -> BTreeMap<&str, AgentId> {
    let mut found = BTreeMap::<&str, Option<AgentId>>::new();
    for agent in agents.values() {
        let session = agent.session.and_then(|id| agents.get(&id));
        if let Some(link) = &agent.open_url
            && session.is_none_or(|session| session.open_url.as_ref() != Some(link))
        {
            found
                .entry(link)
                .and_modify(|id| *id = None)
                .or_insert(Some(agent.id));
        }
    }
    found
        .into_iter()
        .filter_map(|(link, id)| Some((link, id?)))
        .collect()
}

/// Gives each call the ID that it had before, so that a page can keep it in its place.
///
/// It is the same call when it has the same card. It is so too when an agent that waited gets a card for it, and when the card is over
/// and the agent still waits.
fn name_as_before(calls: &mut [Call], before: &[Call]) {
    let key = |call: &Call| call.card.as_ref().map(Card::key);
    let mut taken = BTreeSet::new();
    let mut new = Vec::new();
    for call in calls.iter_mut() {
        let same = before
            .iter()
            .find(|old| call.card.is_some() && key(old) == key(call));
        match same {
            Some(old) => {
                call.id = old.id;
                taken.insert(old.id);
            }
            None => new.push(call),
        }
    }
    let mut unnamed = Vec::new();
    for call in new {
        let same = before.iter().find(|old| {
            old.agent.is_some()
                && old.agent == call.agent
                && (old.card.is_none() || call.card.is_none())
                && !taken.contains(&old.id)
        });
        match same {
            Some(old) => {
                call.id = old.id;
                taken.insert(old.id);
            }
            None => unnamed.push(call),
        }
    }
    for call in unnamed {
        // An older call can still have the ID, when it began with this card and goes on without it.
        while !taken.insert(call.id) {
            call.id = call.id.next();
        }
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
