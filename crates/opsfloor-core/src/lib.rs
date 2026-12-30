//! What every part of OpsFloor shares.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! # Who does what
//!
//! | Part | Does |
//! |---|---|
//! | A [source](source::Source) | Watches one kind of record on one machine, or the cards of one service, and [reports](source::Report) what it knows |
//! | The [floor](floor::Floor) | Keeps what each source said, makes one agent of it, finds who needs a person, and says what changed as [events](event::Event) |
//! | The API | Owns the floor and the clock: it feeds the reports in, asks when to look for silence, and sends the events out |
//! | The page | Reads the API, and nothing else |
//!
//! # Several sources, one agent
//!
//! - An agent's ID is made from its lab and the lab's own ID ([`agent::AgentId::of`]). So two sources that see the same agent
//!   name the same one, and neither has to know of the other.
//! - A source reports everything that it knows about an agent, each time ([`source::Facts`]). What it does not know is `None`, and
//!   never a guess. The floor keeps the facts of each source apart, so none can overwrite those of another.
//! - An agent is on the floor once some source states its status. Facts without one wait until then. So the order in which
//!   sources speak does not matter.
//!
//! # Who needs a person
//!
//! - A [call](light::Call) comes from a card in a lane for that, or from an agent that waits at a prompt. One that does both is one call.
//! - The floor finds the agent of a card by the link that the card is signed with, compared letter by letter with the agent's `open_url`.
//!   It never guesses. When no agent has that link, or more than one, the call has no agent.
//! - The [light](light::Light) is on while a call is known, also when a source is silent. It is calm only when every source reports, those
//!   of the cards and those of the agents, when no agent is `unknown`, and nobody calls. Otherwise it is not known.
//! - An agent whose prompts nobody would notice ([`source::Facts::prompts_unseen`]) is named in the light, and does not change its state.
//!
//! # Silence
//!
//! - A source sends a heartbeat at least every [`source::HEARTBEAT_EVERY`]. Any report counts as one.
//! - The floor notices when a source has said nothing for [`source::SILENT_AFTER`], and makes its agents `unknown`. The API MUST call
//!   [`floor::Floor::notice_silence`] at the moment that [`floor::Floor::next_silence`] names. No source has to notice it itself.
//! - What a silent source said calls nobody, since nobody knows whether it is still so.
//! - A source that starts again reports everything first. What is not in it is gone.

pub mod agent;
pub mod card;
pub mod description;
pub mod event;
pub mod fake;
pub mod floor;
pub mod light;
pub mod place;
pub mod project;
pub mod source;
