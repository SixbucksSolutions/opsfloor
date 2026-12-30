//! The paths of the API, and what they answer.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response, Sse, sse},
    routing::{any, get},
};
use futures::{Stream, stream};
use opsfloor_core::{
    agent::Agent,
    description::{AGENTS, CALLS, EVENTS, LIGHT, PROJECTS, Problem, SITES},
    event::Event,
    floor::Floor,
    light::{Call, Light},
    place::{Project, Site},
};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::driver::{Asker, Stopped};

/// Every path of the API's own part that is no call. What lies outside of it is not ours.
const NO_CALLS: [&str; 3] = ["/api", "/api/", "/api/{*rest}"];

/// What a call answers, or that the loop is over or hangs.
type Answer<T> = Result<Json<T>, Stopped>;

/// Every path, answered by the loop behind `asker`.
pub(crate) fn router(asker: Asker) -> Router {
    let no_calls = NO_CALLS.into_iter().fold(Router::new(), |router, path| {
        router.route(path, any(no_such_call))
    });
    no_calls
        .route(AGENTS, get(agents))
        .route(PROJECTS, get(projects))
        .route(SITES, get(sites))
        .route(CALLS, get(calls))
        .route(LIGHT, get(light))
        .route(EVENTS, get(events))
        .method_not_allowed_fallback(wrong_method)
        .with_state(asker)
}

impl IntoResponse for Stopped {
    fn into_response(self) -> Response {
        let message = "OpsFloor does not know who runs right now. If this is still here in a minute, start OpsFloor again.".to_owned();
        (StatusCode::SERVICE_UNAVAILABLE, Json(Problem { message })).into_response()
    }
}

async fn no_such_call() -> impl IntoResponse {
    let message = "OpsFloor's API has no call with this path.".to_owned();
    (StatusCode::NOT_FOUND, Json(Problem { message }))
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

async fn light(State(asker): State<Asker>) -> Answer<Light> {
    asker.read(Floor::light).await.map(Json)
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
    /// What to send next, which is asked for only when the client has taken in what came before. `None` when the loop is over or hangs.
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
