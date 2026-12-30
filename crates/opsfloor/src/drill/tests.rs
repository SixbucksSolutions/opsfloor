//! Whole sources in a drill, and the floor that hears them. The clock is paused, so the 45 seconds are the real ones and take no time.

use std::{error::Error, io, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::CONTENT_TYPE},
};
use jiff::Timestamp;
use opsfloor_core::{
    agent::{AgentId, Status, WaitingFor},
    card::{Board, Card, CardCall, CardFacts, CardNumber},
    fake::{Director, FakeSource, Step, key, laptop},
    floor::{Floor, Now},
    light::LightState,
    source::{
        AgentKind, Facts, Report, Reporter, Running, Source, SourceInfo, SourceReport, State,
        reports,
    },
};
use tokio::{
    sync::{mpsc::Receiver, oneshot},
    task::JoinSet,
    time::{Instant, sleep_until, timeout},
};
use tower::ServiceExt as _;

use super::{Drill, PATH, of, order::Order};

const AGENTS: &str = "agents@laptop";
const CARDS: &str = "cards";

/// Longer than any source takes to say something, and much shorter than a heartbeat.
const MOMENT: Duration = Duration::from_millis(1);

type Ended = Result<(), Box<dyn Error + Send + Sync>>;

/// A drill at work, and the floor that hears it.
struct Rig {
    floor: Floor,
    incoming: Receiver<SourceReport>,
    orders: Router,
    running: JoinSet<Ended>,
    /// Every report that came through, and from whom.
    heard: Vec<SourceReport>,
}

impl Rig {
    fn new(sources: Vec<Box<dyn Source>>) -> Self {
        let Drill {
            sources,
            orders,
            names,
        } = of(sources);
        let mut floor = Floor::for_a_drill();
        let (sender, incoming) = reports();
        let mut running = JoinSet::new();
        for (source, name) in sources.into_iter().zip(names) {
            let info = source.info();
            assert_eq!(info.id.as_str(), name);
            floor.add_source(info.clone(), Now::read());
            running.spawn(source.run(Reporter::new(info.id, sender.clone())));
        }
        Self {
            floor,
            incoming,
            orders,
            running,
            heard: Vec::new(),
        }
    }

    /// Two sources of both kinds that say what a test tells them.
    fn of_two() -> (Self, Director, Director) {
        let (agents, tell_agents) = FakeSource::directed(SourceInfo::new("agents", laptop()));
        let (cards, tell_cards) = FakeSource::directed(SourceInfo::of_cards(CARDS, "Cards"));
        let rig = Self::new(vec![Box::new(agents), Box::new(cards)]);
        (rig, tell_agents, tell_cards)
    }

    /// Lets this much time go by, and does what the API does meanwhile.
    async fn pass(&mut self, time: Duration) {
        let end = Instant::now() + time;
        loop {
            let silence = self.floor.next_silence().unwrap_or(end);
            tokio::select! {
                biased;
                Some(report) = self.incoming.recv() => {
                    self.heard.push(report.clone());
                    self.floor.take(report, Now::read()).unwrap();
                }
                () = sleep_until(silence), if silence < end => {
                    self.floor.notice_silence(Now::read());
                }
                () = sleep_until(end) => break,
            }
        }
    }

    /// Gives these orders in one request, as the program in the other window does.
    async fn order(&self, orders: &[(&str, bool)]) -> (StatusCode, String) {
        let orders: Vec<_> = orders
            .iter()
            .map(|(source, silent)| Order {
                source: (*source).to_owned(),
                silent: *silent,
            })
            .collect();
        let request = Request::post(PATH)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&orders).unwrap()))
            .unwrap();
        let answer = self.orders.clone().oneshot(request).await.unwrap();
        let status = answer.status();
        let body = to_bytes(answer.into_body(), 10_000).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn set(&self, source: &str, silent: bool) {
        let (status, body) = self.order(&[(source, silent)]).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    }

    /// How many reports of this source came through.
    fn count(&self, source: &str) -> usize {
        self.from(source).count()
    }

    fn from<'rig>(&'rig self, source: &'rig str) -> impl DoubleEndedIterator<Item = &'rig Report> {
        self.heard
            .iter()
            .filter(move |one| one.source.as_str() == source)
            .map(|one| &one.report)
    }

    /// Which places nobody can see now, by the names that people know them by.
    fn gaps(&self) -> Vec<String> {
        let gaps = self.floor.light().gaps;
        gaps.into_iter().filter_map(|gap| gap.name).collect()
    }

    fn status(&self, name: &str) -> Option<(Status, Option<WaitingFor>)> {
        let id = AgentId::of(&key("lab", name));
        let agents = self.floor.agents();
        let agent = agents.iter().find(|agent| agent.id == id)?;
        Some((agent.status, agent.waiting_for))
    }
}

fn agent(name: &str, state: State) -> Facts {
    Facts {
        state: Some(state),
        ..Facts::new(key("lab", name), AgentKind::Session)
    }
}

fn changed(name: &str, state: State) -> Step {
    Step::Say(Report::Changed(Box::new(agent(name, state))))
}

/// All cards, each of which calls.
fn cards(titles: &[&str]) -> Step {
    let facts = titles.iter().zip(1..).map(|(title, number)| CardFacts {
        call: Some(CardCall {
            what: None,
            signed: None,
            since: Timestamp::UNIX_EPOCH,
        }),
        ..CardFacts::new(Card {
            board: Board {
                id: "board".to_owned(),
                name: "Board".to_owned(),
            },
            number: CardNumber::new(number),
            title: (*title).to_owned(),
            url: "http://127.0.0.1/".to_owned(),
        })
    });
    Step::Say(Report::Cards(facts.collect()))
}

/// Both kinds of source: the reports and the heartbeat stop, and the floor notices it as it notices every silence.
#[tokio::test(start_paused = true)]
async fn a_silenced_source_says_nothing_and_counts_as_silent_after_45_seconds() {
    for (silenced, place, other) in [(AGENTS, "Laptop", CARDS), (CARDS, "Cards", AGENTS)] {
        let (mut rig, tell_agents, tell_cards) = Rig::of_two();
        tell_agents.tell(Step::Say(Report::Snapshot(vec![agent("a", State::Idle)])));
        tell_cards.tell(cards(&[]));
        rig.pass(MOMENT).await;
        assert_eq!(rig.floor.light().state, LightState::Calm);

        rig.set(silenced, true).await;
        let before = (rig.count(silenced), rig.count(other));
        rig.pass(Duration::from_millis(44_998)).await;
        assert_eq!(rig.gaps(), [""; 0], "It is too early");
        tell_agents.tell(changed("a", State::Working));
        tell_cards.tell(cards(&["Late"]));
        rig.pass(2 * MOMENT).await;
        assert_eq!(rig.gaps(), [place]);

        rig.pass(Duration::from_secs(600)).await;
        assert_eq!(rig.count(silenced), before.0, "It said something");
        assert!(rig.count(other) > before.1 + 30, "The other one goes on");
        assert_eq!(rig.gaps(), [place]);
    }
}

#[tokio::test(start_paused = true)]
async fn what_happened_in_the_silence_arrives_and_nothing_that_is_over_comes_back() {
    // As long as in the demo, and shorter than the floor needs to notice it. No heartbeat comes at the same moment as its end.
    for silence in [Duration::from_secs(95), Duration::from_secs(20)] {
        let (mut rig, tell_agents, tell_cards) = Rig::of_two();
        let all = ["ended", "asks", "stays"].map(|name| agent(name, State::Working));
        tell_agents.tell(Step::Say(Report::Snapshot(all.to_vec())));
        tell_cards.tell(cards(&["Done", "Old"]));
        rig.pass(MOMENT).await;
        // It ended before the silence, and the source has not said everything anew since.
        tell_agents.tell(changed("early", State::Working));
        tell_agents.tell(Step::Say(Report::Gone(key("lab", "early"))));
        rig.pass(MOMENT).await;

        let (status, _) = rig.order(&[(AGENTS, true), (CARDS, true)]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let before = (rig.count(AGENTS), rig.count(CARDS));
        tell_agents.tell(Step::Say(Report::Gone(key("lab", "ended"))));
        tell_agents.tell(changed(
            "asks",
            State::Waiting(Some(WaitingFor::Permission)),
        ));
        tell_agents.tell(changed("new", State::Idle));
        tell_agents.tell(changed("brief", State::Working));
        tell_agents.tell(Step::Say(Report::Gone(key("lab", "brief"))));
        tell_cards.tell(cards(&["New"]));
        rig.pass(silence).await;
        assert_eq!((rig.count(AGENTS), rig.count(CARDS)), before);

        rig.set(AGENTS, false).await;
        rig.set(CARDS, false).await;
        rig.pass(MOMENT).await;
        assert_eq!(
            (rig.count(AGENTS), rig.count(CARDS)),
            (before.0 + 1, before.1 + 1)
        );
        assert!(matches!(
            rig.from(AGENTS).next_back(),
            Some(Report::Snapshot(_))
        ));
        assert_eq!(rig.gaps(), [""; 0]);
        assert_eq!(rig.floor.agents().len(), 3, "{:?}", rig.floor.agents());
        let waits = (Status::Waiting, Some(WaitingFor::Permission));
        assert_eq!(rig.status("asks"), Some(waits));
        assert_eq!(rig.status("stays"), Some((Status::Working, None)));
        assert_eq!(rig.status("new"), Some((Status::Idle, None)));
        let titles: Vec<_> = rig
            .floor
            .calls()
            .into_iter()
            .filter_map(|call| Some(call.card?.title))
            .collect();
        assert_eq!(titles, ["New"]);

        // From here on it is as if nothing had been.
        tell_agents.tell(changed("stays", State::Idle));
        rig.pass(MOMENT).await;
        assert_eq!(rig.status("stays"), Some((Status::Idle, None)));
        assert!(matches!(
            rig.from(AGENTS).next_back(),
            Some(Report::Changed(_))
        ));
        rig.pass(Duration::from_secs(600)).await;
        assert_eq!(rig.gaps(), [""; 0]);
    }
}

/// A source that lets the test speak in its place, so that its word lies there unread when an order comes.
struct Lent(oneshot::Sender<Reporter>);

impl Source for Lent {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("agents", laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            self.0.send(reporter.clone()).unwrap();
            reporter.closed().await;
            Ok(())
        })
    }
}

/// Otherwise the page would show a call that is over for a moment more. It is so too for a source that was late to speak.
#[tokio::test(start_paused = true)]
async fn what_is_over_does_not_come_back_for_a_moment_when_its_end_is_still_unread() {
    for is_late in [false, true] {
        let (lend, lent) = oneshot::channel();
        let mut rig = Rig::new(vec![Box::new(Lent(lend))]);
        let source = lent.await.unwrap();
        let waits = agent("asked", State::Waiting(None));
        source.send(Report::Snapshot(vec![waits])).await.unwrap();
        rig.pass(MOMENT).await;
        rig.set(AGENTS, true).await;
        rig.pass(Duration::from_secs(60)).await;
        if is_late {
            rig.set(AGENTS, false).await;
            rig.pass(MOMENT).await;
            assert_eq!(rig.count(AGENTS), 1);
        } else {
            source.send(Report::Heartbeat).await.unwrap();
            rig.pass(MOMENT).await;
        }

        // Nothing here lets the drill run in between.
        let new = Report::Changed(Box::new(agent("new", State::Idle)));
        source.send(new).await.unwrap();
        source
            .send(Report::Gone(key("lab", "asked")))
            .await
            .unwrap();
        if !is_late {
            rig.set(AGENTS, false).await;
        }
        rig.pass(MOMENT).await;
        let after: Vec<_> = rig.from(AGENTS).skip(1).collect();
        let all = Report::Snapshot(vec![agent("new", State::Idle)]);
        assert_eq!(after, [&all], "Late: {is_late}");
    }
}

/// The end of a silence is no sign of life. Otherwise a drill could make a source that hangs look alive for 45 seconds more.
#[tokio::test(start_paused = true)]
async fn a_source_that_hangs_does_not_speak_because_a_silence_ends() {
    let (mut rig, tell_agents, _cards) = Rig::of_two();
    tell_agents.tell(Step::Say(Report::Snapshot(vec![agent(
        "a",
        State::Working,
    )])));
    tell_agents.tell(Step::GoSilent);
    rig.set(AGENTS, true).await;
    rig.pass(Duration::from_secs(60)).await;
    rig.set(AGENTS, false).await;
    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.count(AGENTS), 0);

    // It has more to say than this, and the floor never heard it.
    tell_agents.tell(changed("b", State::Working));
    rig.pass(MOMENT).await;
    assert_eq!(rig.floor.agents().len(), 2);
    assert!(rig.floor.sites().iter().all(|site| site.reporting));
}

/// Before that, a source has seen only a part, and its word counts for nothing.
#[tokio::test(start_paused = true)]
async fn a_source_that_has_not_said_everything_yet_does_so_after_the_silence() {
    let (mut rig, tell_agents, _cards) = Rig::of_two();
    rig.set(AGENTS, true).await;
    rig.pass(Duration::from_secs(60)).await;
    rig.set(AGENTS, false).await;
    rig.pass(Duration::from_secs(60)).await;
    assert!(rig.floor.sites().iter().all(|site| !site.reporting));
    tell_agents.tell(Step::Say(Report::Snapshot(vec![agent(
        "a",
        State::Working,
    )])));
    rig.pass(MOMENT).await;
    assert_eq!(rig.status("a"), Some((Status::Working, None)));
}

#[tokio::test(start_paused = true)]
async fn an_order_that_makes_no_sense_changes_nothing() {
    let (mut rig, tell_agents, tell_cards) = Rig::of_two();
    tell_agents.tell(Step::Say(Report::Snapshot(Vec::new())));
    tell_cards.tell(cards(&[]));
    rig.pass(MOMENT).await;
    let (status, why) = rig.order(&[(AGENTS, true), ("agents", true)]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        why.contains("no source agents. It has agents@laptop, cards"),
        "{why}"
    );
    rig.pass(Duration::from_secs(60)).await;
    assert_eq!(rig.gaps(), [""; 0]);
}

/// A source that ends by itself, with its last words right before that.
struct Ends;

impl Source for Ends {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("agents", laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            reporter.send(Report::Snapshot(Vec::new())).await?;
            let last = Report::Changed(Box::new(agent("a", State::Working)));
            reporter.send(last).await?;
            Err(io::Error::other("The disk is gone").into())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn a_source_that_ends_says_why_and_takes_no_order_anymore() {
    let mut rig = Rig::new(vec![Box::new(Ends)]);
    rig.pass(MOMENT).await;
    assert_eq!(rig.status("a"), Some((Status::Working, None)));
    let ended = rig.running.join_next().await.unwrap().unwrap();
    assert_eq!(ended.unwrap_err().to_string(), "The disk is gone");
    let (status, why) = rig.order(&[(AGENTS, false)]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(why.contains("has ended by itself"), "{why}");
}

/// In a silence too, or the program would wait for them at its end.
#[tokio::test(start_paused = true)]
async fn the_sources_end_with_the_program() {
    let (mut rig, _agents, _cards) = Rig::of_two();
    rig.set(AGENTS, true).await;
    rig.pass(MOMENT).await;
    drop(rig.incoming);
    let all = async {
        while let Some(ended) = rig.running.join_next().await {
            ended.unwrap().unwrap();
        }
    };
    timeout(Duration::from_secs(1), all).await.unwrap();
}
