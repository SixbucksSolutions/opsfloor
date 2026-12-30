//! Where agents run, what they work on, and who of them needs a person.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::agent::{AgentId, WaitingFor};

/// The ID of a machine, chosen by whoever sets it up, such as `laptop`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, ToSchema)]
#[serde(transparent)]
#[schema(examples("laptop"))]
pub struct SiteId(String);

impl SiteId {
    /// Names a machine.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self(id.to_owned())
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What sort of machine it is, for its logo.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    /// The computer that OpsFloor itself runs on.
    Laptop,
    /// A host at AWS.
    Aws,
    /// Any other machine.
    Other,
}

/// A machine that agents run on.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Site {
    /// Its ID, which an agent names as its `site`.
    pub id: SiteId,
    /// What sort of machine it is.
    pub kind: SiteKind,
    /// What a person calls it.
    pub name: String,
    /// Whether every source on it reports. When one is silent, the list of its agents may lack some, and MUST NOT be shown as
    /// calm, even when it is empty.
    pub reporting: bool,
    /// When the source on it that has been silent for longest last reported. `null` when one never has. No event is sent for a
    /// change of this alone.
    #[schema(required, value_type = Option<String>, format = DateTime)]
    pub seen_at: Option<Timestamp>,
}

/// Something that agents work on.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Project {
    /// Its name, as an agent's `project` has it.
    pub name: String,
    /// How many agents work on it now, subagents too.
    pub agents: u32,
}

/// An agent that cannot go on without a person.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Call {
    /// Who calls.
    pub agent: AgentId,
    /// What it needs.
    #[schema(required)]
    pub waiting_for: Option<WaitingFor>,
    /// Since when, as far as OpsFloor saw it.
    #[schema(value_type = String, format = DateTime)]
    pub began_at: Timestamp,
}
