//! The loop that owns the floor and its clock.

use std::{collections::HashMap, error::Error, future::pending, io, sync::Arc, time::Duration};

use opsfloor_core::{
    event::Event,
    floor::{Floor, Now},
    source::{Reporter, Source, SourceId, SourceReport, reports},
};
use tokio::{
    runtime::Handle,
    sync::{broadcast, mpsc, oneshot},
    task::{Id, JoinError, JoinSet},
    time::{Instant, MissedTickBehavior, interval, sleep_until, timeout},
};
use tracing::{error, warn};

use crate::hidden::Hidden;

/// How often every client gets a heartbeat. The API promises one at least every 15 seconds, and this leaves room for a slow moment.
pub(crate) const HEARTBEAT_EVERY: Duration = Duration::from_secs(10);

/// How many events a client can be behind before it loses its place and gets everything anew.
pub(crate) const BACKLOG: usize = 1024;

/// How many questions may wait for the loop. Whoever asks one more waits too.
const QUESTIONS_IN_FLIGHT: usize = 64;

/// How long whoever asks waits for the loop. It answers at once unless it hangs, and then nobody knows who runs.
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(3);

/// How long the sources have to end by themselves, once nobody reads their reports.
const END_WITHIN: Duration = Duration::from_secs(1);

/// What a source's work ends with.
type Ended = Result<(), Box<dyn Error + Send + Sync>>;

/// Something to do with the floor between two reports.
type Question = Box<dyn FnOnce(&Picture) + Send>;

/// The loop is over or hangs, and nobody knows anymore who runs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stopped;

/// What questions are asked about.
struct Picture {
    floor: Floor,
    changes: broadcast::Sender<Arc<Event>>,
}

/// Asks the loop. It runs as long as somebody has one of these.
#[derive(Clone)]
pub(crate) struct Asker(mpsc::Sender<Question>);

impl Asker {
    /// Reads something from the floor.
    pub(crate) async fn read<T>(
        &self,
        what: impl FnOnce(&Floor) -> T + Send + 'static,
    ) -> Result<T, Stopped>
    where
        T: Send + 'static,
    {
        self.ask(|picture| what(&picture.floor)).await
    }

    /// Everything there is now, and the place in the queue where the changes after it begin.
    pub(crate) async fn follow(&self) -> Result<(Event, broadcast::Receiver<Arc<Event>>), Stopped> {
        // Both in one question, so that no report comes in between.
        self.ask(|picture| (picture.floor.snapshot(), picture.changes.subscribe()))
            .await
    }

    async fn ask<T>(&self, what: impl FnOnce(&Picture) -> T + Send + 'static) -> Result<T, Stopped>
    where
        T: Send + 'static,
    {
        timeout(ANSWER_WITHIN, self.wait_for(what))
            .await
            .map_err(|_elapsed| Stopped)?
    }

    async fn wait_for<T>(
        &self,
        what: impl FnOnce(&Picture) -> T + Send + 'static,
    ) -> Result<T, Stopped>
    where
        T: Send + 'static,
    {
        let (sender, answer) = oneshot::channel();
        let question: Question = Box::new(|picture| {
            // Whoever asked may have left meanwhile, and then nobody needs the answer.
            drop(sender.send(what(picture)));
        });
        self.0.send(question).await.map_err(|_unasked| Stopped)?;
        answer.await.map_err(|_unanswered| Stopped)
    }
}

/// The loop, with all that it owns.
pub(crate) struct Driver {
    picture: Picture,
    hidden: Hidden,
    reports: mpsc::Receiver<SourceReport>,
    questions: mpsc::Receiver<Question>,
    running: JoinSet<Ended>,
    names: HashMap<Id, SourceId>,
}

impl Driver {
    /// Starts each source on the runtime that `room` gives for it. Nothing is read from them before [`Self::run`]. `floor` is one that
    /// has no source yet.
    pub(crate) fn new(
        mut floor: Floor,
        sources: Vec<Box<dyn Source>>,
        mut room: impl FnMut(&SourceId) -> io::Result<Handle>,
    ) -> (Asker, Self) {
        let (sender, reports) = reports();
        let (asker, questions) = mpsc::channel(QUESTIONS_IN_FLIGHT);
        let mut running = JoinSet::new();
        let mut names = HashMap::new();
        for source in sources {
            let info = source.info();
            let name = info.id.clone();
            let reporter = Reporter::new(name.clone(), sender.clone());
            // Nobody is connected yet, so nobody misses these events.
            drop(floor.add_source(info, Now::read()));
            let runtime = match room(&name) {
                Ok(runtime) => runtime,
                Err(why) => {
                    // Its machine is on the floor, as one that does not report.
                    error!(source = %name, %why, "A source has no thread, and does not run");
                    continue;
                }
            };
            // `run` is called in there too, so that a panic in it ends only this source.
            let work = running.spawn_on(async move { source.run(reporter).await }, &runtime);
            names.insert(work.id(), name);
        }
        let driver = Self {
            picture: Picture {
                floor,
                changes: broadcast::Sender::new(BACKLOG),
            },
            hidden: Hidden::default(),
            reports,
            questions,
            running,
            names,
        };
        (Asker(asker), driver)
    }

    /// Runs until nobody can ask anymore. The sources then get to know that nobody reads their reports, and end by themselves.
    pub(crate) async fn run(mut self) {
        let mut heartbeat = interval(HEARTBEAT_EVERY);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let look = [self.picture.floor.next_silence(), self.hidden.next_look()]
                .into_iter()
                .flatten()
                .min();
            tokio::select! {
                // A source that never stops talking comes last, so that it cannot hold up the rest.
                biased;
                question = self.questions.recv() => match question {
                    Some(question) => question(&self.picture),
                    None => break,
                },
                _ = heartbeat.tick() => self.send(vec![Event::Heartbeat { at: Now::read().wall }]),
                () = at(look) => self.look(),
                Some(ended) = self.running.join_next_with_id() => self.say_why(ended),
                Some(report) = self.reports.recv() => self.take(report),
            }
        }
        drop(self.reports);
        let all_ended = async { while self.running.join_next().await.is_some() {} };
        // One that takes longer is stopped with its runtime.
        if timeout(END_WITHIN, all_ended).await.is_err() {
            warn!("A source did not end in time, and is left behind");
        }
    }

    fn take(&mut self, report: SourceReport) {
        let now = Now::read();
        self.hidden.hear(&report, now.instant);
        match self.picture.floor.take(report, now) {
            Ok(events) => {
                self.hidden.follow(&events);
                self.send(events);
            }
            Err(why) => error!(%why, "A report was passed over"),
        }
    }

    /// Looks for silence, and for subagents that are still hidden.
    fn look(&mut self) {
        // When the loop itself was held up, a report may lie here since before the silence. It counts first.
        for _ in 0..self.reports.len() {
            if let Ok(report) = self.reports.try_recv() {
                self.take(report);
            }
        }
        let now = Now::read();
        let events = self.picture.floor.notice_silence(now);
        self.hidden.follow(&events);
        self.send(events);
        self.hidden.tell(now.instant);
    }

    fn send(&self, events: Vec<Event>) {
        for event in events {
            // It fails when no client is connected, and then nobody misses it.
            drop(self.picture.changes.send(Arc::new(event)));
        }
    }

    /// Says in the log which source ended, and why. Its agents turn unknown by its silence.
    fn say_why(&mut self, ended: Result<(Id, Ended), JoinError>) {
        let (id, why) = match ended {
            Ok((id, Ok(()))) => (id, "It ended by itself, with no error".to_owned()),
            Ok((id, Err(error))) => (id, with_causes(error.as_ref())),
            // The runtime stops, and OpsFloor with it.
            Err(error) if error.is_cancelled() => return,
            // The text of a panic can quote what the source was reading, such as a title. So it stays out of the log.
            Err(error) => (
                error.id(),
                "It panicked. Rust wrote where to the error output".to_owned(),
            ),
        };
        if let Some(source) = self.names.remove(&id) {
            error!(
                %source,
                why,
                "A source ended, and is not started again. What it saw is unknown 45 seconds after its last report"
            );
        }
    }
}

/// Waits for a moment, or for ever when there is none.
async fn at(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => pending().await,
    }
}

/// An error, and what led to it.
fn with_causes(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}
