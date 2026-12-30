//! A localswim with made-up cards, to try OpsFloor with: `made-up-localswim <folder> [<port for the orders>]`.
//!
//! It never touches the real one. An OpsFloor finds it in the environment that this prints: on Windows that is another `LOCALAPPDATA`, the folder,
//! which holds the two files that localswim writes. Such an OpsFloor has its secret in there too, and nothing in common with the person's own.
//!
//! It has three cards, and none of them calls. An order is a POST, by default to port 18812, and the answer says when it was done:
//!
//! - `/sign?by=<link>` signs the first card, as an agent does that starts on it.
//! - `/call?by=<link>&what=<words>` signs a call and moves the first card to Needs Terry. Without `by`, nobody signs. `card=2` is another card.
//! - `/answer` moves every card out of that lane.
//! - `/stop` ends localswim as a crash does, and `/start` is a cold start, with another address. Only on Windows can a program follow that.

#![expect(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "A command talks to the one who runs it, and this one stops at a surprise, like the tests that share its localswim"
)]

#[expect(dead_code, reason = "The tests need more of it")]
#[path = "../../src/tests/made_up.rs"]
mod made_up;
mod named;

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    extract::{self, Query, State},
    http::StatusCode,
    routing::post,
};
use jiff::Timestamp;
use opsfloor_localswim::Credential;
use tokio::net::TcpListener;

use crate::made_up::{AGENT, MadeUp, World};

/// It is a part of an address, so it has no space.
const BOARD: &str = "Made-up";
const CARDS: [&str; 3] = [
    "Pick a name for the lamp",
    "Count the chairs",
    "Paint the door",
];
const ORDERS_PORT: u16 = 18812;

struct Rig {
    localswim: Arc<MadeUp>,
    folder: PathBuf,
}

#[tokio::main]
async fn main() {
    let mut words = env::args_os().skip(1);
    let folder = words.next().expect("Name a folder for its files");
    let folder = env::current_dir().unwrap().join(folder);
    fs::create_dir_all(&folder).unwrap();
    let port = words.next().map_or(ORDERS_PORT, |port| {
        port.to_str().unwrap().parse().expect("A port is a number")
    });

    let mut world = World::default();
    world.keeps_time = true;
    // As often as the real one.
    world.heartbeat_every = Some(Duration::from_secs(15));
    world.add_board(BOARD);
    for title in CARDS {
        world.add_card(BOARD, title, "doing");
    }
    let localswim = MadeUp::start(world).await;
    let orders = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
    start(&localswim, &folder).await;

    let app = Router::new()
        .route("/{order}", post(obey))
        .with_state(Arc::new(Rig { localswim, folder }));
    println!("Orders go to http://127.0.0.1:{port}");
    axum::serve(orders, app).await.unwrap();
}

/// A cold start, and the environment for an `OpsFloor`.
async fn start(localswim: &MadeUp, folder: &Path) {
    localswim.start_again(named::TOKEN).await;
    for (variable, value) in named::name(folder, &localswim.credential()) {
        println!("{variable}={}", value.display());
    }
}

async fn obey(
    State(rig): State<Arc<Rig>>,
    extract::Path(order): extract::Path<String>,
    Query(words): Query<HashMap<String, String>>,
) -> (StatusCode, String) {
    let card = words
        .get("card")
        .and_then(|card| card.parse().ok())
        .filter(|card| (1..=CARDS.len()).contains(card))
        .unwrap_or(1);
    let card = u32::try_from(card).unwrap();
    let signature = words
        .get("by")
        .map_or_else(String::new, |link| format!("\nSigned: {link}"));
    match order.as_str() {
        "sign" => rig.localswim.change(|world| {
            world.comment(BOARD, card, AGENT, signature.trim_start());
        }),
        "call" => rig.localswim.change(|world| {
            if let Some(what) = words.get("what") {
                let call = format!("Needs Terry: {what}{signature}");
                world.comment(BOARD, card, AGENT, &call);
            }
            world.move_card(BOARD, card, "any-name");
        }),
        "answer" => rig.localswim.change(|world| {
            for card in 1..=u32::try_from(CARDS.len()).unwrap() {
                world.move_card(BOARD, card, "doing");
            }
        }),
        "stop" => rig.localswim.stop(),
        "start" => start(&rig.localswim, &rig.folder).await,
        _ => {
            return (
                StatusCode::NOT_FOUND,
                format!("There is no order {order}\n"),
            );
        }
    }
    let done = format!("{:.3} {order}\n", Timestamp::now());
    print!("{done}");
    (StatusCode::OK, done)
}
