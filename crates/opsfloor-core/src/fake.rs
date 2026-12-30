//! A source with made-up agents, for tests and for working on the page.
//!
//! It says what it is told to, in the order that it is told, and sends its heartbeats by itself. Under Tokio's paused clock its
//! waits take no time, and always end in the same order.

use std::{convert::Infallible, pin::pin, time::Duration};

use jiff::Timestamp;
use serde::Serialize;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until},
};

use crate::{
    agent::{AgentKey, Lab, ParentFrom, WaitingFor},
    event::Event,
    floor::{Floor, Now},
    place::{SiteId, SiteKind},
    source::{
        AgentKind, Facts, FloorClosed, HEARTBEAT_EVERY, Parent, Report, Reporter, Running, Source,
        SourceInfo, SourceSite, State, reports,
    },
};

/// One thing that a fake source does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// It reports this. A source that was silent sends its heartbeats again from here on.
    Say(Report),
    /// It says nothing new for this long. Its heartbeats go on, unless it is silent.
    Wait(Duration),
    /// It sends no heartbeat anymore, as if it hung.
    GoSilent,
}

/// A source that says what it is told to. After its last step it stays, with its heartbeats, until nobody reads them.
#[derive(Debug)]
pub struct FakeSource {
    info: SourceInfo,
    steps: mpsc::UnboundedReceiver<Step>,
}

/// Tells a [`FakeSource`] what to do next.
#[derive(Clone, Debug)]
pub struct Director {
    steps: mpsc::UnboundedSender<Step>,
}

impl Director {
    /// Adds a step after those that are still to come. It does nothing when the source has ended.
    pub fn tell(&self, step: Step) {
        // The source ends when nobody reads its reports, and then no step matters.
        drop(self.steps.send(step));
    }
}

impl FakeSource {
    /// A source that a test tells what to do, step by step.
    #[must_use]
    pub fn directed(info: SourceInfo) -> (Self, Director) {
        let (sender, steps) = mpsc::unbounded_channel();
        (Self { info, steps }, Director { steps: sender })
    }

    /// A source that does all of these steps, in this order.
    #[must_use]
    pub fn scripted(info: SourceInfo, steps: Vec<Step>) -> Self {
        let (source, director) = Self::directed(info);
        for step in steps {
            director.tell(step);
        }
        source
    }

    /// Does each step, and never ends before nobody reads the reports.
    async fn play(mut self, reporter: Reporter) -> Result<Infallible, FloorClosed> {
        let mut heartbeat = interval(HEARTBEAT_EVERY);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // The first tick comes at once, and the first report has to be the script's.
        heartbeat.tick().await;
        let mut silent = false;
        let mut more = true;
        let mut wait = pin!(sleep(Duration::ZERO));
        let mut waiting = false;
        loop {
            tokio::select! {
                // In this order, so that two things at the same moment always happen in the same order.
                biased;
                () = reporter.closed() => return Err(FloorClosed),
                () = &mut wait, if waiting => waiting = false,
                _ = heartbeat.tick(), if !silent => reporter.send(Report::Heartbeat).await?,
                step = self.steps.recv(), if more && !waiting => match step {
                    Some(Step::Say(report)) => {
                        silent = false;
                        heartbeat.reset();
                        reporter.send(report).await?;
                    }
                    Some(Step::Wait(time)) => {
                        waiting = true;
                        wait.as_mut().reset(Instant::now() + time);
                    }
                    Some(Step::GoSilent) => silent = true,
                    None => more = false,
                },
            }
        }
    }
}

impl Source for FakeSource {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            match self.play(reporter).await {
                Err(FloorClosed) => Ok(()),
            }
        })
    }
}

/// The made-up laptop that the [`story`] happens on.
#[must_use]
pub fn laptop() -> SourceSite {
    SourceSite {
        id: SiteId::new("laptop"),
        kind: SiteKind::Laptop,
        name: "Laptop".to_owned(),
    }
}

/// The key of a made-up agent.
#[must_use]
pub fn key(lab: &str, lab_id: &str) -> AgentKey {
    AgentKey {
        lab: Lab::new(lab),
        lab_id: lab_id.to_owned(),
    }
}

/// The title of the visitor in the [`story`]. A page that runs any of it has a hole.
pub const TITLE_WITH_HTML: &str =
    "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

/// Two sources that tell one story together, as the two readers of a lab's records do: one knows what each session does and in
/// which folder, and the other knows all the rest.
///
/// | After | What happens |
/// |---|---|
/// | 0 s | The architect works, and the dev lead of another lab, which the architect started, is idle |
/// | 0.5 s | Both get their title, project, model and effort, and the architect has a helper |
/// | 1 s | The architect waits for permission |
/// | 2 s | The architect works again, with two commands |
/// | 3 s | A visitor comes, idle, with HTML in its title |
/// | 4 s | The helper ends |
/// | 5 s | The visitor ends |
/// | 6 s | The first source goes silent. It last spoke at 5 s, so its agents are unknown at 50 s |
#[must_use]
pub fn story() -> Vec<FakeSource> {
    let architect = key("anthropic", "made-up-architect");
    let helper = key("anthropic", "made-up-architect/helper");
    let dev_lead = key("openai", "made-up-dev-lead");
    let visitor = key("anthropic", "made-up-visitor");

    let does = |key: &AgentKey, state| Facts {
        state: Some(state),
        folder: Some("/work/lighthouse".to_owned()),
        ..Facts::new(key.clone(), AgentKind::Session)
    };
    let changed = |facts| Step::Say(Report::Changed(Box::new(facts)));
    let sessions = vec![
        Step::Say(Report::Snapshot(vec![
            does(&architect, State::Working),
            does(&dev_lead, State::Idle),
        ])),
        Step::Wait(Duration::from_secs(1)),
        changed(does(
            &architect,
            State::Waiting(Some(WaitingFor::Permission)),
        )),
        Step::Wait(Duration::from_secs(1)),
        changed(does(&architect, State::Working)),
        Step::Wait(Duration::from_secs(1)),
        changed(does(&visitor, State::Idle)),
        Step::Wait(Duration::from_secs(2)),
        Step::Say(Report::Gone(visitor.clone())),
        Step::Wait(Duration::from_secs(1)),
        Step::GoSilent,
    ];

    let about = |key: &AgentKey, title: &str, model: &str, effort: &str| Facts {
        title: Some(title.to_owned()),
        model: Some(model.to_owned()),
        effort: Some(effort.to_owned()),
        project: Some("Lighthouse".to_owned()),
        commands: Some(0),
        ..Facts::new(key.clone(), AgentKind::Session)
    };
    let architect_facts = about(&architect, "Lighthouse architect", "opus", "high");
    let details = vec![
        Step::Wait(Duration::from_millis(500)),
        Step::Say(Report::Snapshot(vec![
            architect_facts.clone(),
            Facts {
                state: Some(State::Working),
                kind: AgentKind::Subagent {
                    session: architect.clone(),
                },
                folder: Some("/work/lighthouse".to_owned()),
                parent: Some(Parent {
                    key: architect.clone(),
                    from: ParentFrom::Lab,
                }),
                ..about(&helper, "Read the lamp's manual", "sonnet", "medium")
            },
            Facts {
                parent: Some(Parent {
                    key: architect,
                    from: ParentFrom::Person,
                }),
                ticket: Some("#0007".to_owned()),
                ..about(&dev_lead, "Lamp dev lead", "astra", "high")
            },
        ])),
        Step::Wait(Duration::from_millis(1500)),
        changed(Facts {
            commands: Some(2),
            ..architect_facts
        }),
        Step::Wait(Duration::from_secs(1)),
        changed(about(&visitor, TITLE_WITH_HTML, "haiku", "low")),
        Step::Wait(Duration::from_secs(1)),
        Step::Say(Report::Gone(helper)),
        Step::Wait(Duration::from_secs(1)),
        Step::Say(Report::Gone(visitor)),
    ];

    vec![
        FakeSource::scripted(SourceInfo::new("fake-sessions", laptop()), sessions),
        FakeSource::scripted(SourceInfo::new("fake-details", laptop()), details),
    ]
}

/// An event, and when it came.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Recorded {
    /// How long after the start, in milliseconds.
    pub after_ms: u64,
    /// What a client gets.
    pub event: Event,
}

/// Runs sources together for a while, and gives every event that a client connected from the start would have got.
///
/// It MUST run under Tokio's paused clock, on a runtime with one thread. The time that people see begins at `start`, so that the
/// answer is always the same.
///
/// A test of a real source MAY use this for what the source finds at its start. A test of a change that the system reports, such as
/// a file that is written, MUST use the real clock and a [`Floor`]: the paused clock jumps ahead while the notice is on its way.
///
/// # Panics
///
/// When a source ends before its time, or names itself otherwise than its reports do.
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "It is for tests, and a source that does either is broken"
)]
pub async fn record(
    sources: Vec<Box<dyn Source>>,
    start: Timestamp,
    how_long: Duration,
) -> Vec<Recorded> {
    let began = Instant::now();
    let now = || Now {
        wall: start + began.elapsed(),
        instant: Instant::now(),
    };
    let (sender, mut incoming) = reports();
    let mut floor = Floor::new();
    let mut running = JoinSet::new();
    for source in sources {
        let info = source.info();
        let reporter = Reporter::new(info.id.clone(), sender.clone());
        floor.add_source(info, now());
        running.spawn(source.run(reporter));
    }
    let mut recorded = vec![Recorded {
        after_ms: 0,
        event: floor.snapshot(),
    }];
    let mut heartbeat = interval(HEARTBEAT_EVERY);
    heartbeat.tick().await;
    let end = began + how_long;
    loop {
        let silence = floor.next_silence().unwrap_or(end).min(end);
        let events = tokio::select! {
            biased;
            Some(report) = incoming.recv() => floor
                .take(report, now())
                .expect("A source reports under its own name"),
            _ = heartbeat.tick() => vec![Event::Heartbeat { at: now().wall }],
            () = sleep_until(silence) => {
                if silence == end {
                    return recorded;
                }
                floor.notice_silence(now())
            }
            Some(ended) = running.join_next() => panic!("A source ended before its time: {ended:?}"),
        };
        let after_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        recorded.extend(events.into_iter().map(|event| Recorded { after_ms, event }));
    }
}
