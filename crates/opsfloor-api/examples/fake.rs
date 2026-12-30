//! Serves the made-up story of `opsfloor_core::fake`, again and again, for working on the page.
//!
//! `cargo run -p opsfloor-api --example fake` listens on 127.0.0.1:8822, where `npm run dev` in `web/` asks. `OPSFLOOR_API_PORT`
//! names another port.

use std::{env, error::Error, net::Ipv4Addr, time::Duration};

use jiff::Timestamp;
use opsfloor_api::start;
use opsfloor_core::{
    fake::{STORY_LASTS, story},
    source::{Reporter, Running, Source, SourceInfo},
};
use tokio::{net::TcpListener, time::timeout};

/// How long one round takes.
const ROUND: Duration = STORY_LASTS;

/// One source of the story, which starts over after each round.
struct Again {
    info: SourceInfo,
    /// Its place in the story.
    place: usize,
}

impl Source for Again {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            loop {
                let source = story(Timestamp::now())
                    .into_iter()
                    .nth(self.place)
                    .ok_or("The story lost a source")?;
                let round = Box::new(source).run(reporter.clone());
                if let Ok(ended) = timeout(ROUND, round).await {
                    return ended;
                }
            }
        })
    }
}

#[tokio::main]
#[expect(clippy::print_stdout, reason = "It tells a person where to look")]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt().init();
    let port = match env::var("OPSFLOOR_API_PORT") {
        Ok(port) => port.parse()?,
        Err(_) => 8822,
    };
    let sources = story(Timestamp::now())
        .iter()
        .enumerate()
        .map(|(place, source)| -> Box<dyn Source> {
            Box::new(Again {
                info: source.info(),
                place,
            })
        })
        .collect();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!(
        "The API with made-up agents is on http://{}/api/v1/agents",
        listener.local_addr()?
    );
    println!("It has NO GUARD: every program and every web page on this machine can read it.");
    println!(
        "The story begins again every {} seconds. Its table is at `story` in crates/opsfloor-core/src/fake.rs.",
        ROUND.as_secs()
    );
    axum::serve(listener, start(sources).0).await?;
    Ok(())
}
