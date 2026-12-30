//! What a client sees of the API.
//!
//! The tests in [`clock`] run on Tokio's paused clock, where 45 seconds take no time. There the loop shares the test's runtime. Those
//! in [`live`] use the real clock and a real connection, and start the API as the program does.

mod clock;
mod description;
mod end;
mod live;
mod page;

use opsfloor_core::{
    agent::{Agent, AgentKey},
    card::{Board, Card, CardCall, CardFacts, CardNumber},
    event::Event,
    fake::{Director, FakeSource, Step, key, laptop},
    source::{AgentKind, Facts, Report, Source, SourceInfo, State},
};

/// A source that the test tells what to do.
fn directed(what: &str) -> (Box<dyn Source>, Director) {
    let (source, director) = FakeSource::directed(SourceInfo::new(what, laptop()));
    (Box::new(source), director)
}

fn chat() -> AgentKey {
    key("anthropic", "chat")
}

/// The chat works, and has this title.
fn titled(title: &str) -> Facts {
    Facts {
        state: Some(State::Working),
        title: Some(title.to_owned()),
        ..Facts::new(chat(), AgentKind::Session)
    }
}

/// The same for a source of cards.
fn directed_cards() -> (Box<dyn Source>, Director) {
    let (source, director) = FakeSource::directed(SourceInfo::of_cards("cards", "Boards"));
    (Box::new(source), director)
}

fn cards(all: Vec<CardFacts>) -> Step {
    Step::Say(Report::Cards(all))
}

/// The card with this number, which calls with this signature.
fn calls(number: u32, signed: Option<&str>) -> CardFacts {
    let since = "2026-01-01T12:00:00Z".parse().unwrap();
    let card = Card {
        board: Board {
            id: "lighthouse".to_owned(),
            name: "Lighthouse".to_owned(),
        },
        number: CardNumber::new(number),
        title: "Make the lamp turn".to_owned(),
        url: "http://127.0.0.1:8811/board/lighthouse".to_owned(),
    };
    CardFacts {
        call: Some(CardCall {
            what: signed.map(|_| "Choose a color".to_owned()),
            signed: signed.map(str::to_owned),
            since,
        }),
        ..CardFacts::new(card)
    }
}

fn snapshot(facts: Vec<Facts>) -> Step {
    Step::Say(Report::Snapshot(facts))
}

fn changed(facts: Facts) -> Step {
    Step::Say(Report::Changed(Box::new(facts)))
}

/// The title of the only agent in an event, as a number. The tests count with it.
fn number(event: &Event) -> usize {
    let agent: &Agent = match event {
        Event::Snapshot { agents, .. } => {
            assert_eq!(agents.len(), 1);
            &agents[0]
        }
        Event::Agent { agent } => agent,
        other => panic!("It is about no agent: {other:?}"),
    };
    agent.title.as_deref().unwrap().trim().parse().unwrap()
}
