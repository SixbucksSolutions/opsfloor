//! A made-up localswim. It answers as the real one did on 2026-12-30: the same addresses, members, times in whole seconds, pages that turn
//! stale at the next change, and a board that is closed. Nothing but GET gets an answer, and every request is noted.
//!
//! The example `made-up-localswim` and the tests of the program `opsfloor` have it too, by its path.

use std::{
    convert::Infallible,
    future, mem,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse as _, Response},
};
use futures::{StreamExt as _, stream};
use jiff::Timestamp;
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::broadcast, task::JoinHandle, time::sleep};

use crate::Credential;

/// The user that all agents are.
pub(super) const AGENT: &str = "the-bot";
/// Terry.
pub(super) const PERSON: &str = "the-human";
const HEARTBEAT_EVERY: Duration = Duration::from_millis(100);
/// How many entries a page has here, so that the tests see more than one.
const PAGE: usize = 4;

/// What it has, and how it is broken.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each is a fault of its own, and a test may want any of them together"
)]
pub(super) struct World {
    pub(super) boards: Vec<Board>,
    /// Only this one is let in.
    pub(super) token: String,
    /// Everything is written at the present moment, as in the real one. Otherwise each entry is a second later than the one before.
    pub(super) keeps_time: bool,
    /// How often the live events have a heartbeat, if not as often as a test wants it.
    pub(super) heartbeat_every: Option<Duration>,
    /// The live events have no heartbeat.
    pub(super) is_mute: bool,
    /// The live events end before their first heartbeat, when there was time for a look.
    pub(super) ends_early: bool,
    /// Asked for this address, with its query, it answers with this.
    pub(super) broken: Option<(&'static str, StatusCode, &'static str)>,
    /// Asked for this address, it never answers.
    pub(super) hangs: Option<&'static str>,
    /// Every answer leads to this other server.
    pub(super) leads_to: Option<String>,
    /// The answer for a whole board is as old as the one before the last change.
    pub(super) is_whole_behind: bool,
    /// The history of a card comes with the newest first.
    pub(super) is_history_backwards: bool,
    /// Something is written on this board while the next answer for this address is under way.
    pub(super) in_between: Option<(&'static str, InBetween)>,
    /// Entries of the activity about these comments and cards are left out.
    pub(super) without_entry: Vec<String>,
    /// Every request, with its method.
    pub(super) asked: Vec<(Method, String)>,
    /// By which each entry is a second later than the one before.
    clock: i64,
}

type InBetween = Box<dyn FnOnce(&mut World) + Send>;

#[derive(Default)]
pub(super) struct Board {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) availability: &'static str,
    pub(super) error_code: Option<&'static str>,
    revision: u64,
    lanes: Vec<(&'static str, &'static str)>,
    cards: Vec<Card>,
    comments: Vec<Comment>,
    activity: Vec<Entry>,
}

struct Card {
    ticket: u32,
    title: String,
    lane: String,
    is_archived: bool,
    made: String,
}

struct Comment {
    id: String,
    card: String,
    author: &'static str,
    text: String,
    at: String,
}

struct Entry {
    revision: u64,
    at: String,
    card: Option<String>,
    resource: (&'static str, String),
    field: Option<&'static str>,
    before: Option<String>,
    after: Option<String>,
}

impl World {
    pub(super) fn board(&mut self, name: &str) -> &mut Board {
        self.boards
            .iter_mut()
            .find(|board| board.name == name)
            .unwrap()
    }

    pub(super) fn add_board(&mut self, name: &str) {
        self.boards.push(Board {
            id: format!("id-of-{name}"),
            name: name.to_owned(),
            availability: "open",
            lanes: vec![
                ("backlog", "ordinary"),
                ("doing", "ordinary"),
                // Named otherwise on purpose: the role counts.
                ("any-name", "needs_input"),
                ("review", "ready_for_review"),
                ("done", "completed"),
            ],
            ..Board::default()
        });
        self.write(name, None, ("board", name.to_owned()), None);
    }

    fn write(
        &mut self,
        board: &str,
        card: Option<u32>,
        resource: (&'static str, String),
        change: Option<(&'static str, String, String)>,
    ) -> String {
        self.clock += 1;
        let at = if self.keeps_time {
            written(Timestamp::now())
        } else {
            written(at(self.clock))
        };
        let board = self.board(board);
        board.revision += 1;
        let (field, before, after) = change.map_or((None, None, None), |(field, before, after)| {
            (Some(field), Some(before), Some(after))
        });
        board.activity.push(Entry {
            revision: board.revision,
            at: at.clone(),
            card: card.map(|card| board.card_id(card)),
            resource,
            field,
            before,
            after,
        });
        at
    }

    pub(super) fn add_card(&mut self, board: &str, title: &str, lane: &str) -> u32 {
        let ticket = u32::try_from(self.board(board).cards.len()).unwrap() + 1;
        let id = self.board(board).card_id(ticket);
        let made = self.write(board, Some(ticket), ("card", id), None);
        self.board(board).cards.push(Card {
            ticket,
            title: title.to_owned(),
            lane: lane.to_owned(),
            is_archived: false,
            made,
        });
        ticket
    }

    pub(super) fn move_card(&mut self, board: &str, card: u32, lane: &str) {
        let id = self.board(board).card_id(card);
        let before = mem::replace(&mut self.board(board).find(card).lane, lane.to_owned());
        self.write(
            board,
            Some(card),
            ("card", id),
            Some(("lane_id", before, lane.to_owned())),
        );
    }

    pub(super) fn rename_card(&mut self, board: &str, card: u32, title: &str) {
        let id = self.board(board).card_id(card);
        let before = mem::replace(&mut self.board(board).find(card).title, title.to_owned());
        self.write(
            board,
            Some(card),
            ("card", id),
            Some(("title", before, title.to_owned())),
        );
    }

    pub(super) fn archive(&mut self, board: &str, card: u32) {
        let id = self.board(board).card_id(card);
        self.board(board).find(card).is_archived = true;
        self.write(
            board,
            Some(card),
            ("card", id),
            Some(("archived", "false".to_owned(), "true".to_owned())),
        );
    }

    /// Gives the ID of the comment.
    pub(super) fn comment(
        &mut self,
        board: &str,
        card: u32,
        author: &'static str,
        text: &str,
    ) -> String {
        let id = format!(
            "comment-{}-of-{board}",
            self.board(board).comments.len() + 1
        );
        let at = self.write(board, Some(card), ("comment", id.clone()), None);
        let card = self.board(board).card_id(card);
        self.board(board).comments.push(Comment {
            id: id.clone(),
            card,
            author,
            text: text.to_owned(),
            at,
        });
        id
    }

    pub(super) fn rename_board(&mut self, board: &str, name: &str) {
        self.write(board, None, ("board", board.to_owned()), None);
        name.clone_into(&mut self.board(board).name);
    }

    pub(super) fn add_lane(&mut self, board: &str, id: &'static str, role: &'static str) {
        self.board(board).lanes.push((id, role));
        self.write(board, None, ("lane", id.to_owned()), None);
    }

    fn answer(&self, path: &str, query: &[(String, String)]) -> (StatusCode, Value) {
        const NOT_FOUND: (StatusCode, Value) = (StatusCode::NOT_FOUND, Value::Null);
        let get = |name: &str| {
            query
                .iter()
                .find(|(found, _)| found == name)
                .map(|(_, value)| value.as_str())
        };
        let Some(path) = path.strip_prefix("/api/2026-11-10/") else {
            return NOT_FOUND;
        };
        if path == "boards" {
            let boards = self.boards.iter().map(Board::listed).collect();
            // This list is short on the real one too.
            return (
                StatusCode::OK,
                json!({"boards": Value::Array(boards), "next_cursor": null}),
            );
        }
        if let Some(card) = path.strip_prefix("cards/") {
            return self
                .boards
                .iter()
                .flat_map(|board| board.cards.iter().map(move |one| (board, one)))
                .find(|(board, one)| board.card_id(one.ticket) == card)
                .map_or(NOT_FOUND, |(board, one)| (StatusCode::OK, board.shown(one)));
        }
        let whole = path.strip_prefix("boards/");
        let Some(board) = self
            .boards
            .iter()
            .find(|board| Some(board.id.as_str()) == whole.or_else(|| get("board_id")))
        else {
            return NOT_FOUND;
        };
        if board.availability != "open" {
            return (StatusCode::SERVICE_UNAVAILABLE, Value::Null);
        }
        let card = get("card_id");
        match path {
            "users" => {
                let users = [
                    json!({"id": AGENT, "kind": "bot"}),
                    json!({"id": PERSON, "kind": "human"}),
                ];
                (StatusCode::OK, json!({"users": users, "next_cursor": null}))
            }
            "comments" => {
                let comments = board
                    .comments
                    .iter()
                    .rev()
                    .filter(|comment| card.is_none_or(|card| card == comment.card))
                    .map(|comment| {
                        json!({
                            "id": comment.id, "created_at": comment.at, "text": comment.text,
                            "author_id": comment.author, "card_id": comment.card,
                        })
                    })
                    .collect();
                board.page("comments", comments, get("cursor"))
            }
            "activities" => {
                let (Some(from), Some(to)) = (get("from"), get("to")) else {
                    return (StatusCode::BAD_REQUEST, Value::Null);
                };
                let is_full = get("view") == Some("full");
                let mut entries: Vec<_> = board
                    .activity
                    .iter()
                    .filter(|entry| (from..=to).contains(&entry.at.as_str()))
                    .filter(|entry| card.is_none_or(|card| entry.card.as_deref() == Some(card)))
                    .filter(|entry| !self.without_entry.contains(&entry.resource.1))
                    .map(|entry| if is_full { entry.full() } else { entry.short() })
                    .collect();
                if is_full && self.is_history_backwards {
                    entries.reverse();
                }
                board.page("activities", entries, get("cursor"))
            }
            _ if whole.is_some() && get("view") == Some("lanes") => {
                let mut whole = board.whole();
                if self.is_whole_behind {
                    whole["board"]["revision"] = json!(board.revision - 1);
                }
                (StatusCode::OK, whole)
            }
            _ => NOT_FOUND,
        }
    }
}

impl Board {
    fn card_id(&self, ticket: u32) -> String {
        // It stays when the board gets another name.
        let board = self.id.strip_prefix("id-of-").unwrap();
        format!("card-{ticket}-of-{board}")
    }

    fn find(&mut self, ticket: u32) -> &mut Card {
        self.cards
            .iter_mut()
            .find(|card| card.ticket == ticket)
            .unwrap()
    }

    fn listed(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "revision": self.revision, "availability": self.availability,
            "error_code": self.error_code,
        })
    }

    fn whole(&self) -> Value {
        let lanes: Vec<_> = self
            .lanes
            .iter()
            .map(|(id, role)| json!({"id": id, "role": role}))
            .collect();
        let cards: Vec<_> = self
            .cards
            .iter()
            .filter(|card| !card.is_archived)
            .map(|card| self.shown(card))
            .collect();
        json!({
            "board": {
                "id": self.id, "name": self.name, "revision": self.revision,
                "updated_at": self.activity.last().unwrap().at,
            },
            "lanes": lanes,
            "cards": cards,
        })
    }

    fn shown(&self, card: &Card) -> Value {
        let id = self.card_id(card.ticket);
        let count = self
            .comments
            .iter()
            .filter(|comment| comment.card == id)
            .count();
        json!({
            "id": id, "created_at": card.made, "ticket": card.ticket, "title": card.title,
            "description": "Not used", "lane_id": card.lane, "archived": card.is_archived,
            "comment_count": count,
        })
    }

    /// A cursor holds for one revision of the board alone.
    fn page(&self, name: &str, all: Vec<Value>, cursor: Option<&str>) -> (StatusCode, Value) {
        let start = match cursor.map(|cursor| cursor.split_once(':').unwrap()) {
            None => 0,
            Some((revision, start)) if revision == self.revision.to_string() => {
                start.parse().unwrap()
            }
            Some(_) => return (StatusCode::BAD_REQUEST, Value::Null),
        };
        let next = start + PAGE;
        let cursor = (next < all.len()).then(|| format!("{}:{next}", self.revision));
        let page: Vec<_> = all.into_iter().skip(start).take(PAGE).collect();
        (
            StatusCode::OK,
            json!({name: page, "next_cursor": cursor, "board_revision": self.revision}),
        )
    }
}

impl Entry {
    fn short(&self) -> Value {
        let cards: Vec<_> = self
            .card
            .iter()
            .map(|card| json!({"card_id": card}))
            .collect();
        json!({"revision": self.revision, "at": self.at, "cards": cards})
    }

    fn full(&self) -> Value {
        json!({
            "revision": self.revision, "at": self.at, "resource_type": self.resource.0,
            "resource_id": self.resource.1, "field": self.field, "before": self.before, "after": self.after,
        })
    }
}

/// As localswim writes it.
fn written(at: Timestamp) -> String {
    at.strftime("%Y-%m-%d %H:%M:%S+00:00").to_string()
}

/// The moment of the entry with this number, counted over all boards from 1.
pub(super) fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

/// What its answers and its tests share.
#[derive(Clone)]
struct Shared {
    world: Arc<Mutex<World>>,
    changes: broadcast::Sender<()>,
}

/// A localswim that runs. It stops when it is dropped.
pub(super) struct MadeUp {
    shared: Shared,
    /// Where it listens, and its task.
    running: Mutex<Option<(u16, JoinHandle<()>)>>,
}

impl MadeUp {
    pub(super) async fn start(world: World) -> Arc<Self> {
        let made_up = Arc::new(Self {
            shared: Shared {
                world: Arc::new(Mutex::new(world)),
                changes: broadcast::channel(1_000).0,
            },
            running: Mutex::new(None),
        });
        made_up.start_again("Made-up_token_1").await;
        made_up
    }

    /// A cold start: another port and another token, and the same boards.
    pub(super) async fn start_again(&self, token: &str) {
        self.stop();
        token.clone_into(&mut self.world().token);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = Router::new()
            .fallback(answer)
            .with_state(self.shared.clone());
        let task = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
        *self.running.lock().unwrap() = Some((port, task));
    }

    /// Ends it as a crash does: every connection ends too.
    pub(super) fn stop(&self) {
        if let Some((_, task)) = self.running.lock().unwrap().take() {
            task.abort();
        }
        self.world().token.clear();
        // The live events have tasks of their own, which end when they see that.
        let _nobody_listens = self.shared.changes.send(()).is_err();
    }

    pub(super) fn world(&self) -> MutexGuard<'_, World> {
        self.shared.world.lock().unwrap()
    }

    /// Changes something, and says so in the live events.
    pub(super) fn change<T>(&self, change: impl FnOnce(&mut World) -> T) -> T {
        let result = change(&mut self.world());
        let _nobody_listens = self.shared.changes.send(()).is_err();
        result
    }

    /// Where it is now, for the source. That is noted as a request for `credential`.
    pub(super) fn ask_credential(&self) -> Credential {
        self.world()
            .asked
            .push((Method::GET, "credential".to_owned()));
        self.credential()
    }

    /// Where it is now. When it does not run, it is the address of nobody.
    pub(super) fn credential(&self) -> Credential {
        let port = self
            .running
            .lock()
            .unwrap()
            .as_ref()
            .map_or(1, |(port, _)| *port);
        let world = self.world();
        let token = if world.token.is_empty() {
            "none"
        } else {
            &world.token
        };
        Credential::new(&format!("http://127.0.0.1:{port}"), token).unwrap()
    }

    /// What it was asked for since the last time, without the version of the API.
    pub(super) fn asked(&self) -> Vec<String> {
        mem::take(&mut self.world().asked)
            .into_iter()
            .map(|(method, address)| {
                assert_eq!(method, Method::GET, "{address}");
                address.replace("/api/2026-11-10/", "")
            })
            .collect()
    }
}

impl Drop for MadeUp {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn answer(State(shared): State<Shared>, request: Request) -> Response {
    let address = request.uri().to_string();
    let hangs = shared.world.lock().unwrap().hangs;
    let answer = respond(&shared, &request, &address);
    if hangs.is_some_and(|at| address.contains(at)) {
        return future::pending().await;
    }
    answer
}

fn respond(shared: &Shared, request: &Request, address: &str) -> Response {
    let changes = shared.changes.subscribe();
    let mut world = shared.world.lock().unwrap();
    world
        .asked
        .push((request.method().clone(), address.to_owned()));
    if request.method() != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let expected = format!("Bearer {}", world.token);
    let given = request.headers().get(header::AUTHORIZATION);
    if world.token.is_empty() || given.is_none_or(|given| given.as_bytes() != expected.as_bytes()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Some(other) = &world.leads_to {
        let there = [(header::LOCATION, format!("{other}{address}"))];
        return (StatusCode::TEMPORARY_REDIRECT, there).into_response();
    }
    if let Some((_, status, body)) = world.broken.filter(|(at, ..)| address.contains(at)) {
        return (status, body).into_response();
    }
    if request.uri().path().ends_with("/events") {
        let token = world.token.clone();
        let (is_mute, ends_early) = (world.is_mute, world.ends_early);
        let pause = world.heartbeat_every.unwrap_or(HEARTBEAT_EVERY);
        drop(world);
        return events(shared.clone(), changes, token, pause, is_mute, ends_early);
    }
    let url = reqwest::Url::parse(&format!("http://made.up{address}")).unwrap();
    let query: Vec<_> = url.query_pairs().into_owned().collect();
    let (status, body) = world.answer(url.path(), &query);
    if world
        .in_between
        .as_ref()
        .is_some_and(|(at, _)| address.contains(at))
    {
        let (_, write) = world.in_between.take().unwrap();
        write(&mut world);
        let _nobody_listens = shared.changes.send(()).is_err();
    }
    (status, Json(body)).into_response()
}

fn events(
    shared: Shared,
    changes: broadcast::Receiver<()>,
    token: String,
    pause: Duration,
    is_mute: bool,
    ends_early: bool,
) -> Response {
    const START: &str = "data: {\"type\":\"snapshot\",\"resource\":\"workspace\",\"workspace_revision\":1}\n\n\
                         data: {\"type\":\"snapshot\",\"resource\":\"catalog\"}\n\n";
    let start = stream::iter([START]);
    let news = stream::unfold(changes, move |mut changes| {
        let shared = shared.clone();
        let token = token.clone();
        async move {
            if ends_early {
                sleep(pause).await;
                return None;
            }
            let text = tokio::select! {
                _ = changes.recv() => "data: {\"type\":\"change\",\"resource\":\"catalog\"}\n\n",
                () = sleep(pause), if !is_mute => ": heartbeat\n\n",
            };
            // It was stopped or started again.
            let is_over = shared.world.lock().unwrap().token != token;
            (!is_over).then_some((text, changes))
        }
    });
    let body = start.chain(news).map(Ok::<_, Infallible>);
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        axum::body::Body::from_stream(body),
    )
        .into_response()
}
