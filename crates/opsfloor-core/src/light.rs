//! The light that says whether anybody needs a person, and who.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    agent::{AgentId, WaitingFor},
    card::{Card, CardKey},
};

/// OpsFloor's own ID of a call. A client MUST NOT read anything out of it.
///
/// It stays the same for as long as the call lasts, also when an agent that waits at a prompt gets a card for it, or when one of the
/// two is over before the other.
#[derive(
    Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, ToSchema,
)]
#[serde(transparent)]
pub struct CallId(Uuid);

impl CallId {
    const NAMESPACE: Uuid = Uuid::from_u128(0x0b0d_7a53_53f6_4f0e_8f3b_6d1c_94a2_c717);

    /// The ID of the call that begins with this card.
    pub(crate) fn of_card(card: &CardKey) -> Self {
        Self::named(&format!("card\n{}\n{}", card.board, card.number.as_str()))
    }

    /// The ID of the call that begins with this agent at a prompt.
    pub(crate) fn of_agent(agent: AgentId) -> Self {
        Self::named(&format!("agent\n{agent}"))
    }

    /// Another ID, for a call whose own one is taken.
    pub(crate) fn next(self) -> Self {
        Self::named(&format!("next\n{}", self.0))
    }

    fn named(name: &str) -> Self {
        Self(Uuid::new_v5(&Self::NAMESPACE, name.as_bytes()))
    }
}

/// Something that cannot go on without a person: a card in a lane for that, an agent that waits at a prompt, or both at once.
///
/// At least one of `card` and `agent` is there. A card is one call. An agent that waits is a call of its own only when none of its
/// cards calls.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Call {
    /// OpsFloor's own ID.
    pub id: CallId,
    /// Who calls. It is always in the list of agents. `null` when nobody signed the card, or when the agent that did is not in the
    /// list: `answer_url` is `null` in the first case alone.
    #[schema(required)]
    pub agent: Option<AgentId>,
    /// The card that calls. `null` when an agent waits and none of its cards calls.
    #[schema(required)]
    pub card: Option<Card>,
    /// What the person has to do, as an agent wrote it on the card. `null` when nobody wrote it: the card's title says it then, or
    /// `waiting_for`. It is text from an agent: a client MUST show it as text, and MUST NOT run it.
    #[schema(required)]
    pub what: Option<String>,
    /// What the agent waits for at a prompt. `null` when it does not wait at one, or when its lab does not say what for. The agent's
    /// own `status` tells the two apart.
    #[schema(required)]
    pub waiting_for: Option<WaitingFor>,
    /// The link that opens the chat of whoever calls: the one that the card is signed with, or else the agent's own. `null` when there
    /// is none. A client MUST NOT follow one that begins with `javascript:` or `data:`.
    #[schema(required)]
    pub answer_url: Option<String>,
    /// Since when: the moment when the card came into its lane or when the agent began to wait, whichever was first.
    #[schema(value_type = String, format = DateTime)]
    pub began_at: Timestamp,
}

/// What a source watches.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Watched {
    /// The agents on a machine.
    Agents,
    /// The cards of a service that has boards.
    Cards,
}

/// Something that OpsFloor cannot see right now, so that a call there would not be known.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Gap {
    /// What it cannot see.
    pub watched: Watched,
    /// What a person calls the machine or the service that does not report. `null` when OpsFloor has no source at all for this.
    #[schema(required)]
    pub name: Option<String>,
    /// When it last reported. `null` when it never has.
    #[schema(required, value_type = Option<String>, format = DateTime)]
    pub seen_at: Option<Timestamp>,
}

/// Whether anybody needs a person.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LightState {
    /// Somebody does. When `gaps` or `unclear` holds anything, there may be more than `calls` says, and a client MUST say so.
    On,
    /// Nobody does, every source reports, and OpsFloor can tell what each agent does. When `prompts_unseen` holds anything, a client MUST
    /// say so beside it.
    Calm,
    /// No call is known, and `gaps` and `unclear` say what OpsFloor cannot see. A client MUST NOT show this as calm.
    #[default]
    Unknown,
}

/// The light, with everybody who needs a person and all that OpsFloor cannot see.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Light {
    /// Whether it is on. It is `on` whenever there is a call. Without one, it is `calm` when `gaps` and `unclear` are
    /// empty, and `unknown` when not.
    pub state: LightState,
    /// Everybody who needs a person, the one that has waited longest first. It never holds what a source said that is silent now.
    pub calls: Vec<Call>,
    /// Why the light is not known, or why there may be more calls.
    pub gaps: Vec<Gap>,
    /// Agents that are `unknown` although their source reports: it cannot tell what they do, so one of them may wait. Those of a source
    /// that is silent are not in here, since a gap stands for them. Each is in the list of agents.
    pub unclear: Vec<AgentId>,
    /// Agents that OpsFloor sees, and whose prompts it would not notice: one of them may wait and look as if it worked. They do not change
    /// `state`, so a client MUST say in words which they are, also when the light is calm. Each is in the list of agents, and none is in
    /// `unclear`.
    pub prompts_unseen: Vec<AgentId>,
}

impl Light {
    /// The light for these. A known call wins over all that OpsFloor cannot see, and `prompts_unseen` does not count for the state.
    pub(crate) const fn of(
        calls: Vec<Call>,
        gaps: Vec<Gap>,
        unclear: Vec<AgentId>,
        prompts_unseen: Vec<AgentId>,
    ) -> Self {
        let state = if !calls.is_empty() {
            LightState::On
        } else if gaps.is_empty() && unclear.is_empty() {
            LightState::Calm
        } else {
            LightState::Unknown
        };
        Self {
            state,
            calls,
            gaps,
            unclear,
            prompts_unseen,
        }
    }
}
