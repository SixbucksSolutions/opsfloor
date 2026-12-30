//! A source that watches a made-up localswim, and what it reports.

use std::{iter, sync::Arc, time::Duration};

use opsfloor_core::{
    card::CardFacts,
    source::{Report, Reporter, Source as _, SourceReport, reports},
};
use tokio::{
    sync::mpsc,
    task::JoinHandle,
    time::{sleep, timeout},
};

use super::{
    log,
    made_up::{AGENT, MadeUp, World},
};
use crate::{Localswim, watch::Pace};

/// Nothing here takes that long. It only ends a test that would hang.
const PATIENCE: Duration = Duration::from_secs(30);
/// More than any answer here takes.
pub(super) const LIMIT: Duration = PATIENCE;
const FAST: Pace = Pace {
    mute_after: Duration::from_secs(1),
    answers_within: LIMIT,
    between_looks: Duration::from_millis(1),
    first_pause: Duration::from_millis(5),
    longest_pause: Duration::from_millis(20),
};

pub(super) const A: &str = "claude://claude.ai/epitaxy/local_a-1";
pub(super) const B: &str = "claude://claude.ai/epitaxy/local_b-2";

/// Two boards. On `One`, card 1 is worked on by A, and card 2 lies there with a comment that says nothing.
pub(super) fn two_boards() -> World {
    let mut world = World::default();
    world.add_board("One");
    world.add_board("Two");
    world.add_card("One", "First", "doing");
    world.comment("One", 1, AGENT, &format!("Signed: {A}"));
    world.add_card("One", "Second", "backlog");
    world.comment("One", 2, AGENT, "Free text");
    world.add_card("Two", "Third", "backlog");
    world
}

/// The source at work. It ends when this is dropped.
pub(super) struct Watched {
    pub(super) localswim: Arc<MadeUp>,
    incoming: mpsc::Receiver<SourceReport>,
    task: JoinHandle<()>,
}

impl Watched {
    pub(super) async fn start(world: World) -> Self {
        Self::start_at(FAST, world).await
    }

    /// Without heartbeats, and without missing them. So only an event leads to a look.
    pub(super) async fn start_without_heartbeats(mut world: World) -> Self {
        world.is_mute = true;
        let pace = Pace {
            mute_after: PATIENCE * 2,
            ..FAST
        };
        Self::start_at(pace, world).await
    }

    /// With little time for an answer.
    pub(super) async fn start_in_a_hurry(world: World) -> Self {
        let pace = Pace {
            answers_within: Duration::from_millis(300),
            ..FAST
        };
        Self::start_at(pace, world).await
    }

    async fn start_at(pace: Pace, world: World) -> Self {
        log::keep();
        let localswim = MadeUp::start(world).await;
        let named = Arc::clone(&localswim);
        let mut source = Localswim::with_credentials(move || Ok(named.ask_credential()));
        source.pace = pace;
        let (sender, incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        let running = Box::new(source).run(reporter);
        Self {
            localswim,
            incoming,
            task: tokio::spawn(async { running.await.unwrap() }),
        }
    }

    pub(super) async fn next(&mut self) -> Report {
        let report = timeout(PATIENCE, self.incoming.recv()).await;
        report.expect("It says nothing").unwrap().report
    }

    /// The next report of cards, whatever heartbeats come before it.
    pub(super) async fn cards(&mut self) -> Vec<CardFacts> {
        loop {
            if let Report::Cards(cards) = self.next().await {
                return cards;
            }
        }
    }

    /// Waits until it says this of the cards, in the words of [`words`].
    pub(super) async fn until(&mut self, expected: &[&str]) {
        let mut last = Vec::new();
        let found = timeout(PATIENCE, async {
            loop {
                last = words(&self.cards().await);
                if last == expected {
                    return;
                }
            }
        })
        .await;
        assert!(found.is_ok(), "It says {last:?}, and not {expected:?}");
    }

    /// Waits until localswim was asked for this address so many times from now on.
    pub(super) async fn asks(&self, address: &str, times: usize) {
        self.localswim.asked();
        let mut found = 0;
        timeout(PATIENCE, async {
            while found < times {
                sleep(Duration::from_millis(2)).await;
                let asked = self.localswim.asked();
                found += asked.iter().filter(|one| one.contains(address)).count();
            }
        })
        .await
        .expect("It does not ask");
    }

    /// Shows that it says nothing, although it tries: localswim is asked for this address again and again meanwhile.
    pub(super) async fn is_silent(&mut self, address: &str) {
        // What was under way may still be said.
        self.asks(address, 2).await;
        while self.incoming.try_recv().is_ok() {}
        self.asks(address, 4).await;
        let said = self.incoming.try_recv();
        assert!(said.is_err(), "It says {said:?}");
    }

    /// What it has said of the cards and nobody has read yet.
    pub(super) fn unread(&mut self) -> Vec<Vec<String>> {
        iter::from_fn(|| self.incoming.try_recv().ok())
            .filter_map(|report| match report.report {
                Report::Cards(cards) => Some(words(&cards)),
                _ => None,
            })
            .collect()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.task.abort();
        // This looks at the method of each request.
        self.localswim.asked();
        assert_eq!(shown(&log::said()), None, "It is in the log");
    }
}

/// What the log shows of a token or a card. The titles, the comments and the tokens of the tests have one of these in them.
pub(super) fn shown(log: &str) -> Option<&'static str> {
    [
        "Made-up_token",
        "First",
        "Second",
        "Third",
        "Signed",
        "Needs Terry",
    ]
    .into_iter()
    .find(|private| log.contains(private))
}

/// Each card in a few words: its board and number, who works on it, and what it calls for.
pub(super) fn words(cards: &[CardFacts]) -> Vec<String> {
    let name = |link: &str| link.rsplit('_').next().unwrap().to_owned();
    cards
        .iter()
        .map(|facts| {
            let mut words = format!("{} {}", facts.card.board.name, facts.card.number.as_str());
            for work in &facts.worked_on {
                words = format!("{words}, work of {}", name(&work.link));
            }
            if let Some(call) = &facts.call {
                let what = call.what.as_deref().unwrap_or("its title");
                let who = call.signed.as_deref().map_or("nobody".to_owned(), name);
                words = format!("{words}, {who} calls: {what}");
            }
            words
        })
        .collect()
}
