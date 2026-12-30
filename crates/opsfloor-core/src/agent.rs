//! An agent, with the same fields for every lab.

use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{card::Card, place::SiteId};

/// The lab that made an agent, such as `anthropic` or `openai`. It is open text and no fixed list, so that another lab fits without
/// a change of the API.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, ToSchema)]
#[serde(transparent)]
#[schema(examples("anthropic"))]
pub struct Lab(String);

impl Lab {
    /// Names a lab, in lowercase.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How a source names an agent: by its lab and the lab's own ID.
///
/// `lab_id` MUST be unique within the lab, on all machines. Where a lab's ID for a subagent is unique only within its session, the
/// key MUST hold both. The adapter of a lab has one function for this, which all of its sources use.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct AgentKey {
    /// Who made it.
    pub lab: Lab,
    /// The lab's own ID.
    pub lab_id: String,
}

/// OpsFloor's own ID of an agent. A client MUST NOT read anything out of it.
#[derive(
    Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, ToSchema,
)]
#[serde(transparent)]
pub struct AgentId(Uuid);

impl AgentId {
    /// What our IDs are derived from. It MUST NOT change, or every stored link to an agent breaks.
    const NAMESPACE: Uuid = Uuid::from_u128(0x6f0a_9f5e_1c0b_4c7d_9e64_5b1f_7a3d_2e88);

    /// The ID of the agent with this key. The same key gives the same ID on every machine and after every start.
    #[must_use]
    pub fn of(key: &AgentKey) -> Self {
        // No lab has a line break in its name, so two different keys never give the same text.
        let text = format!("{}\n{}", key.lab.as_str(), key.lab_id);
        Self(Uuid::new_v5(&Self::NAMESPACE, text.as_bytes()))
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// What sort of agent it is.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A chat of its own.
    Session,
    /// An agent that runs inside a session, and ends with it.
    Subagent,
}

/// What an agent does right now.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// It works.
    Working,
    /// It cannot go on without a person.
    Waiting,
    /// It has finished its turn.
    Idle,
    /// It is over, and still shown. An agent that leaves the list has no status, and an `agent_left` event instead.
    Ended,
    /// Nobody can tell. A client MUST NOT show this as calm.
    Unknown,
}

/// What an agent waits for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitingFor {
    /// Leave to do something.
    Permission,
    /// An answer to a question.
    Answer,
    /// Something else, which its lab names and we do not.
    Other,
}

/// How fast its model answers, by what its lab was asked for. Each source puts the word of its lab into one of these, and what it does
/// not know into none: never into `standard`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    /// The usual one.
    Standard,
    /// Faster than the usual one. Codex writes `priority` for it.
    Fast,
    /// Faster still.
    Ultrafast,
}

/// How we know who started an agent. A later one in this list beats an earlier one, when two sources differ.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParentFrom {
    /// The lab's own record says so.
    Lab,
    /// OpsFloor started it.
    Opsfloor,
    /// A person set it by hand.
    Person,
}

/// Who may write to an agent's chat.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// OpsFloor started it, and may write to it.
    Opsfloor,
    /// Another program started it. OpsFloor only shows it.
    Other,
}

/// One agent, as the API gives it. A field that is not known is `null`, and never guessed.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Agent {
    /// OpsFloor's own ID.
    pub id: AgentId,
    /// The lab's ID.
    pub lab_id: String,
    /// Who made it.
    pub lab: Lab,
    /// A session or a subagent.
    pub kind: Kind,
    /// The session that a subagent runs in. It is always in the list while the subagent is. It is `null` for a session itself.
    #[schema(required)]
    pub session: Option<AgentId>,
    /// Who started it, of any lab and on any machine. That agent may not be in the list, or not yet or not anymore, and records can
    /// name each other as parents in a circle. A client MUST still show every agent. It can place a subagent by its `session`.
    #[schema(required)]
    pub parent: Option<AgentId>,
    /// How we know the parent.
    #[schema(required)]
    pub parent_from: Option<ParentFrom>,
    /// The model, as the lab writes it.
    #[schema(required)]
    pub model: Option<String>,
    /// How hard the model thinks, as the lab writes it.
    #[schema(required)]
    pub effort: Option<String>,
    /// How fast the model answers. `null` when nobody knows, which a client MUST NOT show as `standard`.
    #[schema(required)]
    pub speed: Option<Speed>,
    /// Where it runs.
    pub site: SiteId,
    /// The project that it works on.
    #[schema(required)]
    pub project: Option<String>,
    /// The folder that it works in.
    #[schema(required)]
    pub folder: Option<String>,
    /// The card that it works on: the one that it signed last with its `open_url`. No other sign counts.
    #[schema(required)]
    pub ticket: Option<Card>,
    /// The title of its session. It is text from an agent: a client MUST show it as text, and MUST NOT run it.
    #[schema(required)]
    pub title: Option<String>,
    /// What it does right now.
    pub status: Status,
    /// What it waits for. It is `null` unless the status is `waiting`.
    #[schema(required)]
    pub waiting_for: Option<WaitingFor>,
    /// Since when it waits, as far as OpsFloor saw it. It is `null` unless the status is `waiting`.
    #[schema(required, value_type = Option<String>, format = DateTime)]
    pub waiting_since: Option<Timestamp>,
    /// How many shell commands run under it now.
    #[schema(required)]
    pub commands: Option<u32>,
    /// Who may write to its chat.
    #[schema(required)]
    pub owner: Option<Owner>,
    /// The link that opens it in its own app. A client MUST NOT follow one that begins with `javascript:` or `data:`.
    #[schema(required)]
    pub open_url: Option<String>,
    /// When the source that knows its status last reported. No event is sent for a change of this alone, so in an event it is
    /// the time of that event's cause.
    #[schema(value_type = String, format = DateTime)]
    pub seen_at: Timestamp,
}
