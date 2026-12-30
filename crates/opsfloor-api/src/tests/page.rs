//! A client that does what the page does with the events.

use std::collections::BTreeMap;

use axum::{
    Router,
    body::{Body, Bytes},
    http::{Method, Request, Response},
};
use futures::{Stream, StreamExt as _, stream::BoxStream};
use opsfloor_core::{
    agent::{Agent, AgentId, Status},
    description::EVENTS,
    event::Event,
    fake::key,
    light::{Light, Watched},
    place::{Site, SiteId},
};
use tower::ServiceExt as _;

/// Asks the router itself, with no connection.
pub(super) async fn ask(router: &Router, method: Method, path: &str) -> Response<Body> {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    router.clone().oneshot(request).await.unwrap()
}

/// One connection of `GET /events`, and what the page knows by it.
pub(super) struct Page {
    chunks: BoxStream<'static, Bytes>,
    unread: Vec<u8>,
    /// How many heartbeats in a row it takes, with no news between them. A test that waits for what never comes then fails, and does not
    /// hang. A slow computer that still gets news has all the time that it needs.
    patience: u32,
    /// How many heartbeats came since the last news.
    in_a_row: u32,
    pub(super) agents: BTreeMap<AgentId, Agent>,
    pub(super) sites: BTreeMap<SiteId, Site>,
    pub(super) light: Light,
    pub(super) is_drill: bool,
}

impl Page {
    /// Connects to the router itself.
    pub(super) async fn open(router: &Router) -> Self {
        let response = ask(router, Method::GET, EVENTS).await;
        assert_eq!(response.status(), 200);
        // On the paused clock, where that takes no time.
        Self::reading(response.into_body().into_data_stream(), 100)
    }

    /// Connects as a browser does.
    pub(super) async fn connect(address: &str) -> Self {
        let response = reqwest::get(format!("{address}{EVENTS}")).await.unwrap();
        assert_eq!(response.status(), 200);
        Self::reading(response.bytes_stream(), 3)
    }

    fn reading<E>(
        chunks: impl Stream<Item = Result<Bytes, E>> + Send + 'static,
        patience: u32,
    ) -> Self
    where
        E: std::fmt::Debug + 'static,
    {
        Self {
            chunks: chunks.map(Result::unwrap).boxed(),
            unread: Vec::new(),
            patience,
            in_a_row: 0,
            agents: BTreeMap::new(),
            sites: BTreeMap::new(),
            light: Light::default(),
            is_drill: false,
        }
    }

    /// The next message, as it was sent. `None` when the API ended the connection.
    pub(super) async fn next_text(&mut self) -> Option<String> {
        loop {
            if let Some(end) = self.unread.windows(2).position(|two| two == b"\n\n") {
                let message: Vec<u8> = self.unread.drain(..end + 2).collect();
                let message = String::from_utf8(message).unwrap();
                let data = message.trim_end().strip_prefix("data: ").unwrap();
                assert!(!data.contains('\n'), "One line of data is all there is");
                return Some(data.to_owned());
            }
            self.unread.extend(self.chunks.next().await?);
        }
    }

    /// The next event, a heartbeat too. The page then knows what it says.
    pub(super) async fn next(&mut self) -> Option<Event> {
        let event: Event = serde_json::from_str(&self.next_text().await?).unwrap();
        if matches!(event, Event::Heartbeat { .. }) {
            self.in_a_row += 1;
            assert!(self.in_a_row <= self.patience, "Heartbeats, and no news");
        } else {
            self.in_a_row = 0;
        }
        match event.clone() {
            Event::Snapshot {
                agents,
                sites,
                light,
                drill,
            } => {
                self.light = light;
                self.is_drill = drill;
                self.agents = agents.into_iter().map(|agent| (agent.id, agent)).collect();
                self.sites = sites
                    .into_iter()
                    .map(|site| (site.id.clone(), site))
                    .collect();
            }
            Event::Agent { agent } => {
                self.agents.insert(agent.id, agent);
            }
            Event::AgentLeft { id } => {
                self.agents.remove(&id);
            }
            Event::Site { site } => {
                self.sites.insert(site.id.clone(), site);
            }
            Event::Light { light } => self.light = light,
            Event::Heartbeat { .. } => {}
        }
        Some(event)
    }

    /// The next event that is no heartbeat.
    pub(super) async fn next_change(&mut self) -> Event {
        loop {
            let event = self.next().await.unwrap();
            if !matches!(event, Event::Heartbeat { .. }) {
                return event;
            }
        }
    }

    /// Reads on until the page knows this.
    pub(super) async fn until(&mut self, is_so: impl Fn(&Self) -> bool) {
        while !is_so(self) {
            self.next().await.unwrap();
        }
    }

    /// Whether the page has all that comes of the first report about the chat: the chat, and then a light that knows of the agents.
    pub(super) fn has_the_chat(&self) -> bool {
        let sees_agents = |light: &Light| {
            let mut gaps = light.gaps.iter();
            gaps.all(|gap| gap.watched != Watched::Agents)
        };
        self.status("chat").is_some() && sees_agents(&self.light)
    }

    /// What the page says of an agent of the first lab. `None` when it is not on the list.
    pub(super) fn status(&self, lab_id: &str) -> Option<Status> {
        let id = AgentId::of(&key("anthropic", lab_id));
        Some(self.agents.get(&id)?.status)
    }
}
