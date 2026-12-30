//! What `GET /events` sends.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    agent::{Agent, AgentId},
    light::Light,
    place::Site,
};

/// One message of `GET /events`. Each is the `data` of one server-sent event, as JSON, with no `event` and no `id` of its own.
///
/// The first message on each connection is a `snapshot`, so a client that comes back needs nothing from before. Projects
/// have no event, since they follow from the agents. A client MUST pass over a `type` that it does not know. It SHOULD take the
/// connection for lost after 45 seconds with no message.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case", tag = "type")]
#[expect(
    clippy::large_enum_variant,
    reason = "Nearly every event holds an agent, and each is made, sent and gone"
)]
pub enum Event {
    /// Everything there is now. It replaces all that the client has, and may come at any time.
    Snapshot {
        /// Every agent, in no order that means anything.
        agents: Vec<Agent>,
        /// Every machine.
        sites: Vec<Site>,
        /// Whether anybody needs a person, and who.
        light: Light,
        /// Whether this is a drill: somebody can make a source silent on purpose. It never changes while OpsFloor runs. A client MUST
        /// say so the whole time.
        drill: bool,
    },
    /// An agent is new, or something about it changed. It holds the whole agent.
    Agent {
        /// The agent as it is now.
        agent: Agent,
    },
    /// An agent ended, or its machine no longer knows it.
    AgentLeft {
        /// Which one.
        id: AgentId,
    },
    /// A machine is new, fell silent, or reports again.
    Site {
        /// The machine as it is now.
        site: Site,
    },
    /// Something about the light changed: a call began, changed or is over, or OpsFloor sees less or more than before. It holds the whole
    /// light, so a client never has a call without its state.
    Light {
        /// The light as it is now.
        light: Light,
    },
    /// Nothing happened, and the connection is alive. It comes at least every 15 seconds.
    Heartbeat {
        /// When it was sent.
        #[schema(value_type = String, format = DateTime)]
        at: Timestamp,
    },
}
