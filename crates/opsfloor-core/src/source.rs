//! The interface by which a source pushes what it sees.
//!
//! RFC 2119 keywords; the capitals are load-bearing.

use std::{error::Error, fmt, pin::Pin, time::Duration};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::{
    agent::{AgentKey, Kind, Owner, ParentFrom, Speed, Status, WaitingFor},
    card::CardFacts,
    light::Watched,
    place::{SiteId, SiteKind},
};

/// How often a source MUST report, with a heartbeat when there is nothing else.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(15);

/// After this long without a report, a source counts as silent.
pub const SILENT_AFTER: Duration = Duration::from_secs(45);

/// How many reports may wait to be read. A source that is faster waits too.
const REPORTS_IN_FLIGHT: usize = 256;

/// The machine that a source reports from.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceSite {
    /// Its ID.
    pub id: SiteId,
    /// What sort of machine it is.
    pub kind: SiteKind,
    /// What a person calls it.
    pub name: String,
}

/// The name of a source, such as `claude-sessions@laptop`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SourceId(String);

impl SourceId {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What a source watches, and where.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Watches {
    /// The agents on this machine. All those that it states the status of run there.
    Agents(SourceSite),
    /// The cards of a service that has boards.
    Cards {
        /// What a person calls that service. It is what the page names when the source is silent.
        name: String,
    },
}

impl Watches {
    /// The field of the API that this stands for.
    #[must_use]
    pub const fn watched(&self) -> Watched {
        match self {
            Self::Agents(_) => Watched::Agents,
            Self::Cards { .. } => Watched::Cards,
        }
    }
}

/// Who a source is, and what it watches.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceInfo {
    /// Its name.
    pub id: SourceId,
    /// What it watches. The floor takes from it what belongs to that, and nothing else.
    pub watches: Watches,
}

impl SourceInfo {
    /// Describes a source of agents: `what` on a machine. The same `what` on two machines is two sources.
    #[must_use]
    pub fn new(what: &str, site: SourceSite) -> Self {
        Self {
            id: SourceId(format!("{what}@{}", site.id.as_str())),
            watches: Watches::Agents(site),
        }
    }

    /// Describes a source of cards. `what` MUST be unique among all sources, and `name` is what a person calls the service.
    #[must_use]
    pub fn of_cards(what: &str, name: &str) -> Self {
        Self {
            id: SourceId(what.to_owned()),
            watches: Watches::Cards {
                name: name.to_owned(),
            },
        }
    }
}

/// Who started an agent, and how we know.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Parent {
    /// The one that started it.
    pub key: AgentKey,
    /// How we know.
    pub from: ParentFrom,
}

/// What an agent does, as a source sees it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// It works.
    Working,
    /// It cannot go on without a person. `None` when the record does not say what for.
    Waiting(Option<WaitingFor>),
    /// It has finished its turn.
    Idle,
    /// It is over, and is still to be shown. For an agent that leaves the list, report [`Report::Gone`] instead.
    Ended,
    /// It is there, and its record does not say what it does.
    Unknown,
}

impl State {
    /// The two fields of the API that this stands for.
    #[must_use]
    pub const fn fields(self) -> (Status, Option<WaitingFor>) {
        match self {
            Self::Working => (Status::Working, None),
            Self::Waiting(what) => (Status::Waiting, what),
            Self::Idle => (Status::Idle, None),
            Self::Ended => (Status::Ended, None),
            Self::Unknown => (Status::Unknown, None),
        }
    }
}

/// What sort of agent it is, as a source sees it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// A chat of its own.
    Session,
    /// An agent that runs inside a session, and ends with it.
    Subagent {
        /// The session that it runs in, also when another subagent started it. It is on the floor only while that session is.
        session: AgentKey,
    },
}

impl AgentKind {
    /// The field of the API that this stands for.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Session => Kind::Session,
            Self::Subagent { .. } => Kind::Subagent,
        }
    }

    /// The session that a subagent runs in. `None` for a session.
    #[must_use]
    pub const fn session(&self) -> Option<&AgentKey> {
        match self {
            Self::Session => None,
            Self::Subagent { session } => Some(session),
        }
    }
}

/// Everything that one source knows about one agent. `None` means that this source does not know, and never that there is none.
///
/// Two sources SHOULD NOT both state a field. When they do, one that reports beats a silent one, and then the one whose
/// [`SourceId`] comes first in the alphabet wins. So the answer never depends on who spoke first.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Facts {
    /// Which agent.
    pub key: AgentKey,
    /// A session, or a subagent and its session.
    pub kind: AgentKind,
    /// What it does. The agent is on the floor only while some source states this.
    pub state: Option<State>,
    /// Who started it. It says nothing about when a subagent ends: that follows from the session in `kind`.
    pub parent: Option<Parent>,
    /// The model, as the lab writes it.
    pub model: Option<String>,
    /// How hard the model thinks, as the lab writes it.
    pub effort: Option<String>,
    /// How fast the model answers. `None` for a word of the lab that this source does not know.
    pub speed: Option<Speed>,
    /// The project that it works on.
    pub project: Option<String>,
    /// The folder that it works in.
    pub folder: Option<String>,
    /// The title of its session.
    pub title: Option<String>,
    /// How many shell commands run under it now.
    pub commands: Option<u32>,
    /// Who may write to its chat.
    pub owner: Option<Owner>,
    /// The link that opens it in its own app.
    pub open_url: Option<String>,
    /// Whether this source knows that a prompt of this agent would not be noticed, such as when the hook that tells of one does not run.
    /// It is `false` when a prompt would be noticed, when none can come, and when this source cannot say. It never changes the light's
    /// state (docs/adr/0004).
    pub prompts_unseen: bool,
}

impl Facts {
    /// Facts that say only that this agent exists. Fill in what is known: `Facts { title, ..Facts::new(key, kind) }`.
    #[must_use]
    pub const fn new(key: AgentKey, kind: AgentKind) -> Self {
        Self {
            key,
            kind,
            state: None,
            parent: None,
            model: None,
            effort: None,
            speed: None,
            project: None,
            folder: None,
            title: None,
            commands: None,
            owner: None,
            open_url: None,
            prompts_unseen: false,
        }
    }
}

/// What a source says. The first three are for a source of agents, and [`Self::Cards`] is for a source of cards.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Report {
    /// Everything that this source knows now. It replaces all that it said before. It MUST be a source's first report, and it is how
    /// a source starts over. The floor passes over whatever comes before it.
    Snapshot(Vec<Facts>),
    /// Everything that this source knows about one agent, new or changed. It replaces what it said about that one.
    Changed(Box<Facts>),
    /// This source no longer knows the agent, because it ended.
    Gone(AgentKey),
    /// Every card that an agent works on or that needs a person, on every board. It replaces all that this source said before. A source of
    /// cards has no other report beside its heartbeat, and says everything again at each change.
    ///
    /// It MUST NOT be sent while the source could not read all of it, since a card that is left out calls nobody anymore. The source
    /// says nothing then, and falls silent.
    Cards(Vec<CardFacts>),
    /// Nothing changed, and the source is alive.
    Heartbeat,
}

/// A report, and who made it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceReport {
    /// Who made it.
    pub source: SourceId,
    /// What it says.
    pub report: Report,
}

/// Nobody reads the reports anymore, because OpsFloor stops. A source MUST end when it gets this.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("Nobody reads the reports anymore")]
pub struct FloorClosed;

/// How a source sends its reports.
#[derive(Clone, Debug)]
pub struct Reporter {
    source: SourceId,
    sender: mpsc::Sender<SourceReport>,
}

impl Reporter {
    /// A reporter for the source `source`, which sends into `sender`.
    #[must_use]
    pub const fn new(source: SourceId, sender: mpsc::Sender<SourceReport>) -> Self {
        Self { source, sender }
    }

    /// Sends a report, and waits when too many are still unread.
    ///
    /// # Errors
    ///
    /// [`FloorClosed`] when nobody reads them anymore. The source MUST end then.
    pub async fn send(&self, report: Report) -> Result<(), FloorClosed> {
        self.sender
            .send(SourceReport {
                source: self.source.clone(),
                report,
            })
            .await
            .map_err(|_unread| FloorClosed)
    }

    /// Waits until nobody reads the reports anymore.
    pub async fn closed(&self) {
        self.sender.closed().await;
    }
}

/// The two ends of the way from all sources to the floor. Each source gets a [`Reporter`] with a clone of the sender.
#[must_use]
pub fn reports() -> (mpsc::Sender<SourceReport>, mpsc::Receiver<SourceReport>) {
    mpsc::channel(REPORTS_IN_FLIGHT)
}

/// A source at work. It ends with `Ok` when it got [`FloorClosed`], and with an error when it can never go on: nobody
/// starts it again.
pub type Running = Pin<Box<dyn Future<Output = Result<(), Box<dyn Error + Send + Sync>>> + Send>>;

/// Something that watches the agents of one machine, or the cards of one service.
///
/// - It MUST push a change when it happens. It MUST NOT ask on a timer where the system can tell it.
/// - Its first report MUST be a [`Report::Snapshot`], also when it knows of no agent. For a source of cards it is a [`Report::Cards`].
/// - It MUST get over by itself what it can get over, such as a lost event: it reads everything again and reports all of it anew. It MUST end with an error only when it cannot go on, since nobody starts it again.
/// - It MUST report at least every [`HEARTBEAT_EVERY`]. The heartbeat MUST come from the same loop that watches, so that a source
///   that hangs falls silent.
/// - It MUST NOT send any text of a chat, except a session's title (docs/adr/0006). What an agent wrote on a card is no chat.
pub trait Source: Send {
    /// Who it is, and where. The answer MUST always be the same.
    fn info(&self) -> SourceInfo;

    /// Watches until nobody reads the reports anymore.
    fn run(self: Box<Self>, reporter: Reporter) -> Running;
}
