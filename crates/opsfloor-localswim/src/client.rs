//! Asks localswim. It can send nothing but GET, and it is the only place that uses the token.

use std::time::Duration;

use opsfloor_core::card;
use reqwest::{
    Response, StatusCode, Url,
    header::{AUTHORIZATION, HeaderMap, HeaderValue},
    redirect::Policy,
};
use serde::de::DeserializeOwned;
use tokio::{sync::Semaphore, time::timeout};
use tracing::debug;

use crate::{
    credential::Credential,
    problem::{Problem, What},
    wire::{Card, Page, Whole},
};

/// The version of the API that all of this was tried with.
const API: [&str; 2] = ["api", "2026-11-10"];
/// The most that localswim gives in one page.
const PAGE: &str = "200";
/// No list of localswim is near that long. It stops us when a cursor leads in a circle.
const PAGES: usize = 1_000;
/// How often a list is begun again, because something was written while its pages were read.
const LIST_TRIES: usize = 4;
/// How many requests are under way at once.
const AT_ONCE: usize = 8;
const CONNECTS_WITHIN: Duration = Duration::from_secs(5);

pub(crate) struct Client {
    http: reqwest::Client,
    base: Url,
    slots: Semaphore,
    /// How long an answer may take. For the live events, that is its beginning.
    answers_within: Duration,
}

/// Pairs of a name and a value, for the query of an address.
type Query<'text> = &'text [(&'text str, &'text str)];

impl Client {
    pub(crate) fn new(credential: &Credential, answers_within: Duration) -> Result<Self, Problem> {
        let mut token = HeaderValue::from_str(&format!("Bearer {}", credential.token()))
            .map_err(|_shows_it| Problem::Refused)?;
        // It is then left out wherever the header is printed.
        token.set_sensitive(true);
        let http = reqwest::Client::builder()
            .default_headers(HeaderMap::from_iter([(AUTHORIZATION, token)]))
            // Neither a proxy of the environment nor another address MUST get the token.
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(CONNECTS_WITHIN)
            .build()
            .map_err(|_why| Problem::NotThere)?;
        Ok(Self {
            http,
            base: Url::parse(credential.base()).map_err(|_why| Problem::NotThere)?,
            slots: Semaphore::new(AT_ONCE),
            answers_within,
        })
    }

    /// Opens the live events. They have no end, so only their beginning has a limit.
    pub(crate) async fn events(&self) -> Result<Response, Problem> {
        const WHAT: What = "its live events";
        let request = self.http.get(self.api(&["events"], &[])).send();
        let response = timeout(self.answers_within, request)
            .await
            .map_err(|_elapsed| Problem::NotThere)?
            .map_err(|_why| Problem::NotThere)?;
        checked(&response, WHAT)?;
        let is_stream = response
            .headers()
            .get("content-type")
            .is_some_and(|kind| kind.as_bytes().starts_with(b"text/event-stream"));
        is_stream.then_some(response).ok_or(Problem::Form(WHAT))
    }

    /// Reads a list to its end.
    pub(crate) async fn list<P>(
        &self,
        resource: &str,
        query: Query<'_>,
    ) -> Result<Vec<P::Item>, Problem>
    where
        P: Page,
    {
        for _try in 0..LIST_TRIES {
            if let Some(items) = self.list_once::<P>(resource, query).await? {
                return Ok(items);
            }
        }
        Err(Problem::Moving)
    }

    /// `None` when the list changed between two pages: localswim refuses the cursor then.
    async fn list_once<P>(
        &self,
        resource: &str,
        query: Query<'_>,
    ) -> Result<Option<Vec<P::Item>>, Problem>
    where
        P: Page,
    {
        let mut items = Vec::new();
        let mut cursor: Option<String> = None;
        for _page in 0..PAGES {
            let mut query = query.to_vec();
            query.push(("limit", PAGE));
            query.extend(cursor.as_deref().map(|cursor| ("cursor", cursor)));
            let page = match self.get::<P>(P::WHAT, &[resource], &query).await {
                Err(Problem::Status { status: 400, .. }) if cursor.is_some() => return Ok(None),
                page => page?,
            };
            cursor = page.next_cursor().map(str::to_owned);
            items.extend(page.items());
            if cursor.is_none() {
                return Ok(Some(items));
            }
        }
        Err(Problem::Form(P::WHAT))
    }

    /// The whole board. It is by far the largest answer, since it has the description of each card.
    pub(crate) async fn whole(&self, board: &str) -> Result<Whole, Problem> {
        self.get("a board", &["boards", board], &[("view", "lanes")])
            .await
    }

    /// One card. `None` when it is not there anymore.
    pub(crate) async fn card(&self, card: &str) -> Result<Option<Card>, Problem> {
        match self.get("a card", &["cards", card], &[]).await {
            Err(Problem::Status { status: 404, .. }) => Ok(None),
            card => card.map(Some),
        }
    }

    /// The board, as the page shows it, with the link that opens it. A card has no link of its own.
    pub(crate) fn link(&self, board: &card::Board) -> String {
        self.at(&["board", &board.id], &[]).into()
    }

    async fn get<T>(&self, what: What, path: &[&str], query: Query<'_>) -> Result<T, Problem>
    where
        T: DeserializeOwned,
    {
        // Nobody closes it.
        let _slot = self.slots.acquire().await;
        let response = self
            .http
            .get(self.api(path, query))
            .timeout(self.answers_within)
            .send()
            .await
            .map_err(|why| {
                // The live events notice it when localswim is gone. One request that fails is tried again.
                if why.is_connect() {
                    Problem::NotThere
                } else {
                    Problem::Broken(what)
                }
            })?;
        checked(&response, what)?;
        let body = response
            .bytes()
            .await
            .map_err(|_why| Problem::Broken(what))?;
        debug!(what, bytes = body.len(), "Read from localswim");
        // The text of such an error can quote a card.
        serde_json::from_slice(&body).map_err(|_quotes_it| Problem::Form(what))
    }

    fn api(&self, path: &[&str], query: Query<'_>) -> Url {
        self.at(&[&API, path].concat(), query)
    }

    fn at(&self, path: &[&str], query: Query<'_>) -> Url {
        let mut url = self.base.clone();
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.clear().extend(path);
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        url
    }
}

fn checked(response: &Response, what: What) -> Result<(), Problem> {
    match response.status() {
        StatusCode::OK => Ok(()),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Problem::Refused),
        status => Err(Problem::Status {
            what,
            status: status.as_u16(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library prints the headers that it was given, unless they are marked.
    #[test]
    fn the_token_is_not_printed_with_the_client() {
        const TOKEN: &str = "Made-up_token_1";
        let credential = Credential::new("http://127.0.0.1:1", TOKEN).unwrap();
        let client = Client::new(&credential, CONNECTS_WITHIN).unwrap();
        let request = client.http.get("http://127.0.0.1:1");
        for printed in [format!("{:?}", client.http), format!("{request:?}")] {
            assert!(!printed.contains(TOKEN), "{printed}");
        }
        // The header is there, so it could have been printed.
        assert!(format!("{:?}", client.http).contains("authorization"));
    }
}
