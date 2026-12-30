//! What a source speaks through in a drill.
//!
//! RFC 2119 keywords; the capitals are load-bearing.

use std::collections::BTreeMap;

use opsfloor_core::{
    agent::AgentKey,
    card::CardFacts,
    source::{
        Facts, FloorClosed, HEARTBEAT_EVERY, Report, Reporter, Running, Source, SourceInfo,
        SourceReport, reports,
    },
};
use tokio::{
    sync::{mpsc, watch},
    time::Instant,
};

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
            let (sender, said) = reports();
            let mut speaker = Speaker {
                reporter,
                silent,
                said,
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
                    Some(report) = speaker.said.recv() => speaker.hear(report.report).await,
                    ended = &mut work => {
                        // What it said right before its end counts too.
                        while let Ok(report) = speaker.said.try_recv() {
                            if speaker.hear(report.report).await.is_err() {
                                break;
                            }
                        }
                        return ended;
                    }
                };
                if passed_on == Err(FloorClosed) {
                    // By this the source hears that it is over, and ends by itself.
                    drop(speaker);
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
    /// What the source said, and what is not passed on yet.
    said: mpsc::Receiver<SourceReport>,
    known: Known,
    /// When the source itself last said something, in a silence too.
    heard: Option<Instant>,
    /// Whether it was silenced and has not said everything since.
    owes: bool,
}

impl Speaker {
    /// Takes in what the source says.
    async fn hear(&mut self, report: Report) -> Result<(), FloorClosed> {
        self.keep(&report);
        if *self.silent.borrow() {
            self.owes = true;
            return Ok(());
        }
        // The report is in there already.
        if let Some(everything) = self.owed() {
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
        if let Some(everything) = self.owed() {
            return self.reporter.send(everything).await;
        }
        Ok(())
    }

    fn keep(&mut self, report: &Report) {
        self.heard = Some(Instant::now());
        self.known.take(report);
    }

    /// Everything that the source knows, once after each silence.
    fn owed(&mut self) -> Option<Report> {
        if !self.owes {
            return None;
        }
        // It may have said already that something is over. Without that, the page would show it for a moment more. Only what lies there now is
        // read, since a source with a thread of its own can write as fast as this reads.
        for _ in 0..self.said.len() {
            if let Ok(report) = self.said.try_recv() {
                self.keep(&report.report);
            }
        }
        // A source that hangs MUST NOT look alive because a silence ended. So one that is late speaks for itself first.
        let heard = self.heard?;
        if heard.elapsed() > HEARTBEAT_EVERY {
            return None;
        }
        let everything = self.known.everything()?;
        self.owes = false;
        Some(everything)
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
