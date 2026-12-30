//! What a source speaks through in a drill.
//!
//! RFC 2119 keywords; the capitals are load-bearing.

use std::collections::BTreeMap;

use opsfloor_core::{
    agent::AgentKey,
    card::CardFacts,
    source::{
        Facts, FloorClosed, HEARTBEAT_EVERY, Report, Reporter, Running, Source, SourceInfo, reports,
    },
};
use tokio::{sync::watch, time::Instant};

/// A source that can be silenced from outside.
///
/// The source itself goes on in a silence, and does not notice it. What it says is kept here and not passed on, its heartbeat neither. So for
/// the floor it is as silent as one that hangs.
pub(super) struct Mouth {
    source: Box<dyn Source>,
    silent: watch::Receiver<bool>,
}

impl Mouth {
    pub(super) fn new(source: Box<dyn Source>, silent: watch::Receiver<bool>) -> Self {
        Self { source, silent }
    }
}

impl Source for Mouth {
    fn info(&self) -> SourceInfo {
        self.source.info()
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        let Self { source, silent } = *self;
        Box::pin(async move {
            let (sender, mut said) = reports();
            let mut speaker = Speaker {
                reporter,
                silent,
                known: Known::Nothing,
                heard: None,
                owes: false,
            };
            let itself = Reporter::new(source.info().id, sender);
            let mut work = source.run(itself);
            loop {
                let passed_on = tokio::select! {
                    biased;
                    () = speaker.reporter.closed() => Err(FloorClosed),
                    Ok(()) = speaker.silent.changed() => speaker.switched().await,
                    Some(report) = said.recv() => speaker.hear(report.report).await,
                    ended = &mut work => {
                        // What it said right before its end counts too.
                        while let Ok(report) = said.try_recv() {
                            if speaker.hear(report.report).await.is_err() {
                                break;
                            }
                        }
                        return ended;
                    }
                };
                if passed_on == Err(FloorClosed) {
                    // By this the source hears that it is over, and ends by itself.
                    drop(said);
                    return work.await;
                }
            }
        })
    }
}

/// Passes on what the source says, unless it is to be silent.
struct Speaker {
    reporter: Reporter,
    silent: watch::Receiver<bool>,
    known: Known,
    /// When the source itself last said something, in a silence too.
    heard: Option<Instant>,
    /// Whether it was silenced and has not said everything since.
    owes: bool,
}

impl Speaker {
    /// Takes in what the source says.
    async fn hear(&mut self, report: Report) -> Result<(), FloorClosed> {
        self.heard = Some(Instant::now());
        self.known.take(&report);
        if *self.silent.borrow() {
            self.owes = true;
            return Ok(());
        }
        if self.owes
            && let Some(everything) = self.known.everything()
        {
            self.owes = false;
            // The report is in there already.
            return self.reporter.send(everything).await;
        }
        self.reporter.send(report).await
    }

    /// Takes in that it is to be silent from now on, or to speak again.
    async fn switched(&mut self) -> Result<(), FloorClosed> {
        if *self.silent.borrow() {
            self.owes = true;
            return Ok(());
        }
        // A source that hangs MUST NOT look alive because a silence ended. So one that is late speaks for itself first.
        let is_alive = self
            .heard
            .is_some_and(|heard| heard.elapsed() <= HEARTBEAT_EVERY);
        if self.owes
            && is_alive
            && let Some(everything) = self.known.everything()
        {
            self.owes = false;
            return self.reporter.send(everything).await;
        }
        Ok(())
    }
}

/// All that the source has said so far, put together as the floor does it.
enum Known {
    /// It has not said everything yet, and what comes before that counts for nothing.
    Nothing,
    Agents(BTreeMap<AgentKey, Facts>),
    Cards(Vec<CardFacts>),
}

impl Known {
    fn take(&mut self, report: &Report) {
        match (report, &mut *self) {
            (Report::Snapshot(all), _) => {
                *self = Self::Agents(
                    all.iter()
                        .map(|facts| (facts.key.clone(), facts.clone()))
                        .collect(),
                );
            }
            (Report::Cards(all), _) => *self = Self::Cards(all.clone()),
            (Report::Changed(facts), Self::Agents(agents)) => {
                agents.insert(facts.key.clone(), (**facts).clone());
            }
            (Report::Gone(key), Self::Agents(agents)) => {
                agents.remove(key);
            }
            (Report::Changed(_) | Report::Gone(_) | Report::Heartbeat, _) => {}
        }
    }

    /// One report that holds all of it.
    fn everything(&self) -> Option<Report> {
        match self {
            Self::Nothing => None,
            Self::Agents(agents) => Some(Report::Snapshot(agents.values().cloned().collect())),
            Self::Cards(cards) => Some(Report::Cards(cards.clone())),
        }
    }
}
