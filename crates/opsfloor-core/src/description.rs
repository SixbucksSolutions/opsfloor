//! The API's description, made from the shared types.
//!
//! `npm run generate` writes it to `api/openapi.json`, and makes the page's types from that. The API's own crate serves these
//! paths. A call that comes later is added here, in the same way.

use serde::{Deserialize, Serialize};
use utoipa::{
    Modify, OpenApi, ToSchema,
    openapi::{OpenApi as Document, RefOr, Schema},
};

use crate::{
    agent::Agent,
    event::Event,
    light::{Call, Light},
    place::{Project, Site},
};

/// Every agent.
pub const AGENTS: &str = "/api/v1/agents";
/// Every project that an agent works on.
pub const PROJECTS: &str = "/api/v1/projects";
/// Every machine.
pub const SITES: &str = "/api/v1/sites";
/// Everybody who needs a person.
pub const CALLS: &str = "/api/v1/calls";
/// Whether anybody needs a person.
pub const LIGHT: &str = "/api/v1/light";
/// Each change, as it happens.
pub const EVENTS: &str = "/api/v1/events";

/// The body of every answer that is no success.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Problem {
    /// What went wrong, for a person to read. It MUST NOT hold a secret, nor say which part of a secret was wrong.
    pub message: String,
}

/// The description of the whole API.
#[derive(Clone, Copy, Debug, OpenApi)]
#[openapi(
    modifiers(&FieldsExplained),
    info(
        title = "OpsFloor",
        description = "Who runs, where, on what, and who needs a person. A client MUST pass over a field and a kind of event that it \
                       does not know: new ones can come without a new version.",
        version = "1.0.0",
        license(name = "MIT", identifier = "MIT"),
    ),
    paths(
        calls::agents,
        calls::projects,
        calls::sites,
        calls::calls,
        calls::light,
        calls::events
    )
)]
pub struct Description;

/// Puts the explanation of a field that can be `null` where the page's types are made from. utoipa writes it beside the type that the
/// field has when it is not `null`, and openapi-typescript leaves it out there.
struct FieldsExplained;

impl Modify for FieldsExplained {
    fn modify(&self, document: &mut Document) {
        let schemas = document
            .components
            .iter_mut()
            .flat_map(|components| components.schemas.values_mut());
        for schema in schemas {
            let RefOr::T(Schema::Object(object)) = schema else {
                continue;
            };
            for property in object.properties.values_mut() {
                let RefOr::T(Schema::OneOf(one_of)) = property else {
                    continue;
                };
                for item in &mut one_of.items {
                    if let RefOr::Ref(reference) = item
                        && !reference.description.is_empty()
                    {
                        one_of.description = Some(std::mem::take(&mut reference.description));
                    }
                }
            }
        }
    }
}

/// One function for each call, for its description alone. The API's own crate has those that answer.
#[expect(
    dead_code,
    reason = "The macro reads these functions, and nobody calls them"
)]
mod calls {
    use super::{Agent, Call, Event, Light, Problem, Project, Site};

    #[utoipa::path(
        get,
        path = "/api/v1/agents",
        description = "Every agent that is on the floor now.",
        responses(
            (status = 200, description = "Every agent, in no order that means anything.", body = Vec<Agent>),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn agents() {}

    #[utoipa::path(
        get,
        path = "/api/v1/projects",
        description = "Every project that an agent works on now.",
        responses(
            (status = 200, description = "Every project, by name.", body = Vec<Project>),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn projects() {}

    #[utoipa::path(
        get,
        path = "/api/v1/sites",
        description = "Every machine that OpsFloor knows, and whether it reports.",
        responses(
            (status = 200, description = "Every machine.", body = Vec<Site>),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn sites() {}

    #[utoipa::path(
        get,
        path = "/api/v1/calls",
        description = "Everybody who cannot go on without a person, as far as OpsFloor can see. An empty list MUST NOT be shown as calm: \
                       that is for the light to say.",
        responses(
            (status = 200, description = "The one that has waited longest comes first.", body = Vec<Call>),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn calls() {}

    #[utoipa::path(
        get,
        path = "/api/v1/light",
        description = "Whether anybody needs a person, who, and what OpsFloor cannot see.",
        responses(
            (status = 200, description = "The light as it is now.", body = Light),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn light() {}

    #[utoipa::path(
        get,
        path = "/api/v1/events",
        description = "Everything there is now, and then each change as it happens, as server-sent events.",
        responses(
            (status = 200, description = "Each event's data is one Event as JSON.", body = Event, content_type = "text/event-stream"),
            (status = 403, description = "The caller is not OpsFloor's own page.", body = Problem),
        )
    )]
    pub(super) const fn events() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_are_the_paths_of_the_description() {
        let described: Vec<String> = Description::openapi().paths.paths.into_keys().collect();
        let mut constants = [AGENTS, PROJECTS, SITES, CALLS, LIGHT, EVENTS].map(str::to_owned);
        constants.sort();
        assert_eq!(described, constants);
    }
}
