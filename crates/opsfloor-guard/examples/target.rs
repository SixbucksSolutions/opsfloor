//! A small program behind the guard, to try to break into: `target <folder> [port]`. The port is 8850 if none is named.
//!
//! It has a page, a list to read, a stream of events, and an order that is counted. Whoever makes the count go up without the secret
//! has broken in.

#![expect(
    clippy::print_stdout,
    reason = "It talks to the one who runs it on the command line"
)]

use std::{
    convert::Infallible,
    env,
    error::Error,
    net::{Ipv4Addr, Ipv6Addr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Json, Router,
    response::{
        Html, Sse,
        sse::{Event, KeepAlive},
    },
    routing::get,
};
use futures::{Stream, StreamExt as _};
use opsfloor_guard::Guard;
use tokio::{net::TcpListener, time::interval};
use tokio_stream::wrappers::IntervalStream;

const PAGE: &str = include_str!("target.html");
const SCRIPT: &str = include_str!("target.js");

fn events() -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let ticks = IntervalStream::new(interval(Duration::from_secs(1))).enumerate();
    Sse::new(ticks.map(|(number, _)| Ok(Event::default().data(number.to_string()))))
        .keep_alive(KeepAlive::default())
}

fn program() -> Router {
    let orders = Arc::new(AtomicU64::new(0));
    let count = Arc::clone(&orders);
    Router::new()
        .route("/", get(async || Html(PAGE)))
        .route(
            "/target.js",
            get(async || ([("content-type", "text/javascript")], SCRIPT)),
        )
        .route(
            "/api/v1/agents",
            get(async || Json(["What only Terry may read"])),
        )
        .route("/api/v1/events", get(async || events()))
        .route(
            "/api/v1/orders",
            get(async move || Json(count.load(Ordering::SeqCst)))
                .post(async move || Json(orders.fetch_add(1, Ordering::SeqCst).wrapping_add(1))),
        )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt().init();
    let mut arguments = env::args_os().skip(1);
    let folder = PathBuf::from(
        arguments
            .next()
            .ok_or("Name a folder for the guard alone")?,
    );
    let port = arguments
        .next()
        .map_or(Ok(8850), |port| port.to_string_lossy().parse::<u16>())?;

    // First the port, on both of this machine's own addresses, and only then the secret.
    let old = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    // A computer without ::1 does not let anybody listen there, at any port. Systems name that error differently, so it is tried. On every
    // other computer our port MUST be free there too: the browser could give the secret to whoever has it.
    let new = if TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).await.is_ok() {
        Some(TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await?)
    } else {
        None
    };

    let guard = Guard::new(&folder, port)?;
    println!("The page: {}", guard.address());
    println!(
        "Open this file in a browser to be let in: {}",
        guard.door().display()
    );
    let service = guard.around(program(), ["/".to_owned(), "/target.js".to_owned()])?;
    if let Some(new) = new {
        tokio::try_join!(
            axum::serve(old, service.clone()).into_future(),
            axum::serve(new, service).into_future()
        )?;
    } else {
        axum::serve(old, service).await?;
    }
    Ok(())
}
