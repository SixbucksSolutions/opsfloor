//! A source with made-up agents or cards, for tests and for working on the page.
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
    agent::{AgentKey, Lab, ParentFrom, Speed, WaitingFor},
    card::{Board, Card, CardCall, CardFacts, CardNumber, Signature},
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

/// The title of the visitor, and of a card, in the [`story`]. A page that runs any of it has a hole.
pub const TITLE_WITH_HTML: &str =
    "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

/// How long the [`story`] takes. Its last moment is a few seconds before the end.
pub const STORY_LASTS: Duration = Duration::from_secs(115);

/// The links of those that sign a card in the [`story`]. Each but the last is an agent's `open_url`.
const KEEPER_CHAT: &str = "claude://claude.ai/epitaxy/made-up-keeper";
const ARCHITECT_CHAT: &str = "claude://claude.ai/epitaxy/made-up-architect";
const DEV_LEAD_CHAT: &str = "https://example.com/made-up-dev-lead";
const STRANGER_CHAT: &str = "claude://claude.ai/epitaxy/made-up-stranger";

/// Three sources that tell one story together. Two are as the readers of a lab's records: one knows what each session does, in which
/// folder and by which link it opens, and the other knows all the rest. The third knows the cards.
///
/// It is the demo of sprint 02, with what can go wrong beside it. The tree has four levels: the keeper started the architect, that one
/// the dev lead of another lab, and that one a reader. The architect has a helper too.
///
/// | After | What happens | The light |
/// |---|---|---|
/// | 0 s | The keeper is idle, and the architect and the dev lead work. The cards are not read yet | Not known |
/// | 0.5 s | Each gets its title, project, model and effort, and both subagents are there | Not known |
/// | 1 s | The cards are there: the architect works on `#0003`, and the dev lead on `#0007`. **Step 1 of the demo** | Calm |
/// | 2 s | The dev lead is idle, and its card needs a person. **Step 2** | On, 1 call |
/// | 3 s | The architect waits for permission. **Steps 3 and 4:** its branch can be folded | On, 2 calls |
/// | 4 s | The architect's card needs a person too. That is the same call as its prompt | On, 2 calls |
/// | 5 s | The architect works again, with two commands, and its card needs nobody | On, 1 call |
/// | 6 s | Two more cards on another board: one that nobody signed, with HTML in its title, and one signed by a chat that is not in the list | On, 3 calls |
/// | 7 s | A visitor comes, idle, with HTML in its title | On, 3 calls |
/// | 8 s | The helper ends | On, 3 calls |
/// | 9 s | The visitor ends, and everything is answered. **Step 5** | Calm |
/// | 10 s | The source of the sessions goes silent. It last spoke at 9 s | Calm |
/// | 54 s | So its agents are unknown. **Step 6** | Not known, for the agents |
/// | 56 s | The dev lead's card needs a person again | On, 1 call, and maybe more |
/// | 58 s | It is answered | Not known, for the agents |
/// | 60 s | The source of the sessions is back. **Step 7.** The source of the cards goes silent. It last spoke at 58 s | Calm |
/// | 103 s | So nobody knows the cards | Not known, for the cards |
/// | 105 s | The architect waits for an answer | On, 1 call, and maybe more |
/// | 107 s | It works again | Not known, for the cards |
/// | 109 s | The source of the cards is back | Calm |
/// | 111 s | Nobody can tell what the keeper does, although its source reports | Not known, for the keeper |
/// | 113 s | The keeper is idle again | Calm |
///
/// Prompts of the reader, a subagent of the dev lead, would not be noticed from 0.5 s to 5 s and from 54 s to 60 s. The light keeps its state
/// then. So the story has each state of the light with such an agent and without one.
///
/// There is an agent at each speed: the keeper and the helper are at the standard one, the architect and the reader in Fast, the dev lead is
/// in Ultrafast, and nobody knows that of the visitor.
///
/// Each model has its lab's full name. The reader's is not the latest of its family, and all others are.
///
/// `start` is when the story begins, for the times that the cards have.
#[must_use]
pub fn story(start: Timestamp) -> Vec<FakeSource> {
    vec![
        FakeSource::scripted(
            SourceInfo::new("fake-sessions", laptop()),
            at_moments(story_of_the_sessions()),
        ),
        FakeSource::scripted(
            SourceInfo::new("fake-details", laptop()),
            at_moments(story_of_the_details()),
        ),
        FakeSource::scripted(
            SourceInfo::of_cards("fake-cards", "Made-up boards"),
            at_moments(story_of_the_cards(start)),
        ),
    ]
}

/// The steps with the waits between them. Each has its moment, in milliseconds after the start.
fn at_moments(moments: Vec<(u64, Step)>) -> Vec<Step> {
    let mut now = 0;
    let mut steps = Vec::new();
    for (moment, step) in moments {
        if moment > now {
            steps.push(Step::Wait(Duration::from_millis(moment - now)));
            now = moment;
        }
        steps.push(step);
    }
    steps
}

fn changed(facts: Facts) -> Step {
    Step::Say(Report::Changed(Box::new(facts)))
}

fn keeper() -> AgentKey {
    key("anthropic", "made-up-keeper")
}

fn architect() -> AgentKey {
    key("anthropic", "made-up-architect")
}

fn helper() -> AgentKey {
    key("anthropic", "made-up-architect/helper")
}

fn dev_lead() -> AgentKey {
    key("openai", "made-up-dev-lead")
}

fn reader() -> AgentKey {
    key("openai", "made-up-dev-lead/reader")
}

fn visitor() -> AgentKey {
    key("anthropic", "made-up-visitor")
}

/// What each session does.
fn story_of_the_sessions() -> Vec<(u64, Step)> {
    let does = |key: AgentKey, link: Option<&str>, state| Facts {
        state: Some(state),
        folder: Some("/work/lighthouse".to_owned()),
        open_url: link.map(str::to_owned),
        ..Facts::new(key, AgentKind::Session)
    };
    let the_keeper = |state| does(keeper(), Some(KEEPER_CHAT), state);
    let the_architect = |state| does(architect(), Some(ARCHITECT_CHAT), state);
    let the_dev_lead = |state| does(dev_lead(), Some(DEV_LEAD_CHAT), state);
    vec![
        (
            0,
            Step::Say(Report::Snapshot(vec![
                the_keeper(State::Idle),
                the_architect(State::Working),
                the_dev_lead(State::Working),
            ])),
        ),
        (2000, changed(the_dev_lead(State::Idle))),
        (
            3000,
            changed(the_architect(State::Waiting(Some(WaitingFor::Permission)))),
        ),
        (5000, changed(the_architect(State::Working))),
        (7000, changed(does(visitor(), None, State::Idle))),
        (9000, Step::Say(Report::Gone(visitor()))),
        (10_000, Step::GoSilent),
        (
            60_000,
            Step::Say(Report::Snapshot(vec![
                the_keeper(State::Idle),
                the_architect(State::Working),
                the_dev_lead(State::Idle),
            ])),
        ),
        (
            105_000,
            changed(the_architect(State::Waiting(Some(WaitingFor::Answer)))),
        ),
        (107_000, changed(the_architect(State::Working))),
        (111_000, changed(the_keeper(State::Unknown))),
        (113_000, changed(the_keeper(State::Idle))),
    ]
}

/// What each session runs on, who started it, and the subagents.
fn story_of_the_details() -> Vec<(u64, Step)> {
    let about = |key: AgentKey, title: &str, model: &str, effort: &str, speed| Facts {
        speed,
        title: Some(title.to_owned()),
        model: Some(model.to_owned()),
        effort: Some(effort.to_owned()),
        project: Some("Lighthouse".to_owned()),
        commands: Some(0),
        ..Facts::new(key, AgentKind::Session)
    };
    let started_by = |key, from| Some(Parent { key, from });
    let works_for = |session: AgentKey, facts: Facts| Facts {
        kind: AgentKind::Subagent {
            session: session.clone(),
        },
        state: Some(State::Working),
        folder: Some("/work/lighthouse".to_owned()),
        parent: started_by(session, ParentFrom::Lab),
        ..facts
    };
    let the_architect = Facts {
        parent: started_by(keeper(), ParentFrom::Lab),
        ..about(
            architect(),
            "Lighthouse architect",
            "claude-opus-5-6",
            "high",
            Some(Speed::Fast),
        )
    };
    let the_reader = |prompts_unseen| Facts {
        prompts_unseen,
        ..works_for(
            dev_lead(),
            about(
                reader(),
                "Count the lamp's steps",
                "gpt-6.1-sol",
                "low",
                Some(Speed::Fast),
            ),
        )
    };
    vec![
        (
            500,
            Step::Say(Report::Snapshot(vec![
                about(
                    keeper(),
                    "Lighthouse keeper",
                    "claude-sonnet-5-6",
                    "medium",
                    Some(Speed::Standard),
                ),
                the_architect.clone(),
                works_for(
                    architect(),
                    about(
                        helper(),
                        "Read the lamp's manual",
                        "claude-sonnet-5-6",
                        "medium",
                        Some(Speed::Standard),
                    ),
                ),
                Facts {
                    parent: started_by(architect(), ParentFrom::Person),
                    ..about(
                        dev_lead(),
                        "Lamp dev lead",
                        "gpt-6.3-astra",
                        "high",
                        Some(Speed::Ultrafast),
                    )
                },
                the_reader(true),
            ])),
        ),
        (
            5000,
            changed(Facts {
                commands: Some(2),
                ..the_architect
            }),
        ),
        (5000, changed(the_reader(false))),
        (
            7000,
            changed(about(
                visitor(),
                TITLE_WITH_HTML,
                "claude-haiku-5-5",
                "low",
                None,
            )),
        ),
        (8000, Step::Say(Report::Gone(helper()))),
        (9000, Step::Say(Report::Gone(visitor()))),
        (54_000, changed(the_reader(true))),
        (60_000, changed(the_reader(false))),
    ]
}

/// The two cards that agents work on, and those that need a person.
fn story_of_the_cards(start: Timestamp) -> Vec<(u64, Step)> {
    let card = |board: &str, number, title: &str| {
        let id = format!("made-up-{}", board.to_lowercase());
        CardFacts::new(Card {
            url: format!("http://127.0.0.1:8811/board/{id}"),
            board: Board {
                id,
                name: board.to_owned(),
            },
            number: CardNumber::new(number),
            title: title.to_owned(),
        })
    };
    let worked_on = |link: &str, facts: CardFacts| CardFacts {
        worked_on: vec![Signature {
            link: link.to_owned(),
            at: start,
        }],
        ..facts
    };
    let calls = move |seconds, what: Option<&str>, signed: Option<&str>, facts| CardFacts {
        call: Some(CardCall {
            what: what.map(str::to_owned),
            signed: signed.map(str::to_owned),
            since: start + Duration::from_secs(seconds),
        }),
        ..facts
    };
    let lighthouse = || {
        worked_on(
            ARCHITECT_CHAT,
            card("Lighthouse", 3, "Build the lighthouse"),
        )
    };
    let lamp = || worked_on(DEV_LEAD_CHAT, card("Lighthouse", 7, "Make the lamp turn"));
    let lamp_calls = |seconds| {
        let what = "Choose the color of the lamp";
        calls(seconds, Some(what), Some(DEV_LEAD_CHAT), lamp())
    };
    let all = |cards| Step::Say(Report::Cards(cards));
    vec![
        (1000, all(vec![lighthouse(), lamp()])),
        (2000, all(vec![lighthouse(), lamp_calls(2)])),
        (
            4000,
            all(vec![
                calls(
                    4,
                    Some("Allow the new lens"),
                    Some(ARCHITECT_CHAT),
                    lighthouse(),
                ),
                lamp_calls(2),
            ]),
        ),
        (5000, all(vec![lighthouse(), lamp_calls(2)])),
        (
            6000,
            all(vec![
                lighthouse(),
                lamp_calls(2),
                calls(5, None, None, card("Harbor", 12, TITLE_WITH_HTML)),
                calls(
                    6,
                    Some("Say which rope is right"),
                    Some(STRANGER_CHAT),
                    card("Harbor", 1021, "Tie up the boats"),
                ),
            ]),
        ),
        (9000, all(vec![lighthouse(), lamp()])),
        (56_000, all(vec![lighthouse(), lamp_calls(56)])),
        (58_000, all(vec![lighthouse(), lamp()])),
        (60_000, Step::GoSilent),
        (109_000, all(vec![lighthouse(), lamp()])),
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
