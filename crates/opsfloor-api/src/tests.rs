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
