//! Runs the source against the localswim of this computer, and prints each report with its time: `watch-cards [--titles]`.
//!
//! It reads the cards of every open board. So it prints numbers and no words of a card, unless it is told to with `--titles`. With
//! `RUST_LOG=opsfloor_localswim=debug`, it also says what it reads from localswim.

#![expect(
    clippy::print_stdout,
    reason = "A command talks to the one who runs it"
)]

use std::{env, error::Error};

use jiff::Timestamp;
use opsfloor_core::{
    card::CardFacts,
    source::{Report, Reporter, Source as _, reports},
};
use opsfloor_localswim::Localswim;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_unset| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let with_titles = env::args().skip(1).any(|word| word == "--titles");

    let source = Localswim::new();
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    while let Some(report) = incoming.recv().await {
        let now = Timestamp::now();
        match report.report {
            Report::Cards(cards) => {
                println!("{now:.3} Cards: {}", cards.len());
                for facts in &cards {
                    println!("  {}", line(facts, with_titles));
                }
            }
            Report::Heartbeat => println!("{now:.3} Heartbeat"),
            Report::Snapshot(_) | Report::Changed(_) | Report::Gone(_) => {
                println!("{now:.3} A report of agents, which it does not have");
            }
        }
    }
    running.await?
}

fn line(facts: &CardFacts, with_titles: bool) -> String {
    let board = &facts.card.board;
    let name = if with_titles {
        &board.name
    } else {
        // Enough of an ID to tell two boards apart
        board.id.get(..8).unwrap_or(&board.id)
    };
    let mut line = format!("{name} {}", facts.card.number.as_str());
    for work in &facts.worked_on {
        line = format!("{line}, signed at {} by {}", work.at, work.link);
    }
    if let Some(call) = &facts.call {
        let signed = call.signed.as_deref().unwrap_or("nobody");
        line = format!("{line}, in Needs Terry since {}, by {signed}", call.since);
        if with_titles {
            let what = call.what.as_deref().unwrap_or(&facts.card.title);
            line = format!("{line}: {what}");
        }
    }
    line
}
