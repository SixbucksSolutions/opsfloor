//! The paths of the API, and what they answer.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response, Sse, sse},
    routing::get,
};
use futures::{Stream, stream};
use opsfloor_core::{
    agent::Agent,
    description::{AGENTS, CALLS, EVENTS, PROJECTS, Problem, SITES},
    event::Event,
    floor::Floor,
    place::{Call, Project, Site},
};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::driver::{Asker, Stopped};

/// What a call answers, or that the loop is over.
type Answer<T> = Result<Json<T>, Stopped>;

/// Every path, answered by the loop behind `asker`.
pub(crate) fn router(asker: Asker) -> Router {
    Router::new()
        .route(AGENTS, get(agents))
        .route(PROJECTS, get(projects))
        .route(SITES, get(sites))
        .route(CALLS, get(calls))
        .route(EVENTS, get(events))
        .method_not_allowed_fallback(wrong_method)
        .with_state(asker)
}

impl IntoResponse for Stopped {
    fn into_response(self) -> Response {
        let message = "OpsFloor lost track of who runs. Start OpsFloor again.".to_owned();
        (StatusCode::SERVICE_UNAVAILABLE, Json(Problem { message })).into_response()
    }
}

async fn wrong_method() -> impl IntoResponse {
    let message = "This call can only be read, with GET.".to_owned();
    (StatusCode::METHOD_NOT_ALLOWED, Json(Problem { message }))
}

async fn agents(State(asker): State<Asker>) -> Answer<Vec<Agent>> {
    asker.read(Floor::agents).await.map(Json)
}

async fn projects(State(asker): State<Asker>) -> Answer<Vec<Project>> {
    asker.read(Floor::projects).await.map(Json)
}

async fn sites(State(asker): State<Asker>) -> Answer<Vec<Site>> {
    asker.read(Floor::sites).await.map(Json)
}

async fn calls(State(asker): State<Asker>) -> Answer<Vec<Call>> {
    asker.read(Floor::calls).await.map(Json)
}

async fn events(
    State(asker): State<Asker>,
) -> Result<Sse<impl Stream<Item = Result<sse::Event, axum::Error>>>, Stopped> {
    let (everything, changes) = asker.follow().await?;
    let client = Client {
        asker,
        first: Some(everything),
        changes,
    };
    // axum's own way to keep a connection alive stays off. It would go on while the loop hangs.
    Ok(Sse::new(stream::unfold(client, async |mut client| {
        let event = client.next().await?;
        Some((sse::Event::default().json_data(&*event), client))
    })))
}

/// One connection of `GET /events`.
struct Client {
    asker: Asker,
    first: Option<Event>,
    changes: Receiver<Arc<Event>>,
}

impl Client {
    /// What to send next, which is asked for only when the client has taken in what came before. `None` when the loop is over.
    async fn next(&mut self) -> Option<Arc<Event>> {
        if let Some(everything) = self.first.take() {
            return Some(Arc::new(everything));
        }
        match self.changes.recv().await {
            Ok(event) => Some(event),
            Err(RecvError::Closed) => None,
            Err(RecvError::Lagged(_)) => {
                let (everything, changes) = self.asker.follow().await.ok()?;
                self.changes = changes;
                Some(Arc::new(everything))
            }
        }
    }
}
