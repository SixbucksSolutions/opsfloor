//! On the paused clock: silence, heartbeats, sources that end, and what the log says.

use std::{
    error::Error,
    io::{self, Write},
    pin::pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{Router, http::Method};
use jiff::Timestamp;
use opsfloor_core::{
    agent::{AgentKey, Status},
    description::{AGENTS, CALLS, EVENTS, LIGHT, PROJECTS, SITES},
    event::Event,
    fake::{Step, key, laptop, story},
    floor::Floor,
    light::LightState,
    source::{AgentKind, Facts, Report, Reporter, Running, Source, SourceInfo, State},
};
use tokio::{
    runtime::{Handle, Runtime},
    select,
    sync::oneshot,
    time::{Instant, sleep, timeout},
};
use tracing::subscriber::DefaultGuard;

use super::{
    calls, cards, changed, chat, directed, directed_cards, number,
    page::{Page, ask},
    snapshot, titled,
};
use crate::{
    driver::{BACKLOG, Driver},
    routes::router,
};

/// Starts the API as [`crate::start`] does, with its loop on the test's own clock.
pub(super) fn start(sources: Vec<Box<dyn Source>>) -> Router {
    start_with(Floor::new(), sources)
}

fn start_with(floor: Floor, sources: Vec<Box<dyn Source>>) -> Router {
    let (asker, driver) = Driver::new(floor, sources, |_| Ok(Handle::current()));
    tokio::spawn(driver.run());
    router(asker)
}

/// Keeps what is logged while its guard lives.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    fn keep() -> (Self, DefaultGuard) {
        let log = Self::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        (log, tracing::subscriber::set_default(subscriber))
    }

    fn lines(&self) -> Vec<String> {
        let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        text.lines().map(str::to_owned).collect()
    }
}

impl Write for Log {
    fn write(&mut self, some: &[u8]) -> io::Result<usize> {
        let mut log = self
            .0
            .lock()
            .map_err(|_poisoned| io::Error::other("A test failed while it wrote"))?;
        log.write(some)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test(start_paused = true)]
async fn agents_are_unknown_45_seconds_after_their_source_fell_silent() {
    let sources = story(Timestamp::now())
        .into_iter()
        .map(|source| -> Box<dyn Source> { Box::new(source) })
        .collect();
    let began = Instant::now();
    let router = start(sources);
    let mut page = Page::open(&router).await;
    page.until(|page| page.status("made-up-architect") == Some(Status::Working))
        .await;
    page.until(|page| page.status("made-up-architect") == Some(Status::Unknown))
        .await;
    // It spoke last at 9 s.
    assert_eq!(began.elapsed().as_secs(), 54);
    page.until(|page| page.light.state == LightState::Unknown)
        .await;
    assert_eq!(began.elapsed().as_secs(), 54);
    // The other source of agents still reports, and states what the subagent does.
    let count = |status| {
        let agents = page.agents.values();
        agents.filter(|agent| agent.status == status).count()
    };
    assert_eq!((count(Status::Unknown), count(Status::Working)), (3, 1));
    assert!(page.sites.values().all(|site| !site.reporting));
}

/// Both kinds of call reach a page that is open, and so does their end.
#[tokio::test(start_paused = true)]
async fn each_change_of_the_calls_is_pushed() {
    let (sessions, director) = directed("sessions");
    let (boards, on_boards) = directed_cards();
    let router = start(vec![sessions, boards]);
    let mut page = Page::open(&router).await;
    assert!(matches!(page.next().await, Some(Event::Snapshot { .. })));
    assert_eq!(page.light.state, LightState::Unknown);
    director.tell(snapshot(vec![titled("0")]));
    on_boards.tell(cards(Vec::new()));
    page.until(|page| page.light.state == LightState::Calm)
        .await;

    on_boards.tell(cards(vec![calls(7, None)]));
    page.until(|page| page.light.calls.len() == 1).await;
    assert_eq!(page.light.state, LightState::On);
    director.tell(changed(Facts {
        state: Some(State::Waiting(None)),
        ..titled("0")
    }));
    page.until(|page| page.light.calls.len() == 2).await;
    // Who comes later, and who asks, get the same.
    let mut late = Page::open(&router).await;
    late.next().await.unwrap();
    assert_eq!(late.light, page.light);

    on_boards.tell(cards(Vec::new()));
    director.tell(changed(titled("0")));
    page.until(|page| page.light.state == LightState::Calm)
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_page_knows_from_the_start_whether_this_is_a_drill() {
    for (floor, is_drill) in [(Floor::new(), false), (Floor::for_a_drill(), true)] {
        let router = start_with(floor, Vec::new());
        let mut page = Page::open(&router).await;
        page.next().await.unwrap();
        assert_eq!(page.is_drill, is_drill);
    }
}

#[tokio::test(start_paused = true)]
async fn a_source_that_only_sends_heartbeats_is_not_silent() {
    let (source, director) = directed("sessions");
    let router = start(vec![source]);
    director.tell(snapshot(vec![titled("0")]));
    let mut page = Page::open(&router).await;
    page.until(Page::has_the_chat).await;
    let more = timeout(Duration::from_mins(10), page.next_change()).await;
    assert!(more.is_err(), "Nothing changed, and yet it sent {more:?}");
}

#[tokio::test(start_paused = true)]
async fn a_heartbeat_comes_at_least_every_15_seconds() {
    let router = start(Vec::new());
    // A client that comes in between two of them waits no longer either.
    sleep(Duration::from_secs(3)).await;
    let mut page = Page::open(&router).await;
    assert!(matches!(page.next().await, Some(Event::Snapshot { .. })));
    for _ in 0..20 {
        let next = timeout(Duration::from_secs(15), page.next()).await.unwrap();
        assert!(matches!(next, Some(Event::Heartbeat { .. })));
    }
}

#[tokio::test(start_paused = true)]
async fn when_the_loop_is_over_nothing_looks_alive() {
    let (asker, driver) = Driver::new(Floor::new(), Vec::new(), |_| Ok(Handle::current()));
    let running = tokio::spawn(driver.run());
    let router = router(asker);
    let mut page = Page::open(&router).await;
    assert!(matches!(page.next().await, Some(Event::Snapshot { .. })));

    running.abort();

    // One heartbeat may be on its way already.
    let rest = async { while page.next().await.is_some() {} };
    timeout(Duration::from_mins(1), rest).await.unwrap();
    for path in [AGENTS, PROJECTS, SITES, CALLS, LIGHT, EVENTS] {
        assert_eq!(ask(&router, Method::GET, path).await.status(), 503);
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_that_fell_behind_gets_everything_anew() {
    let (source, director) = directed("sessions");
    let router = start(vec![source]);
    director.tell(snapshot(vec![titled("0")]));
    let mut quick = Page::open(&router).await;
    quick.until(Page::has_the_chat).await;
    let mut slow = Page::open(&router).await;

    let last = 3 * BACKLOG;
    for change in 1..=last {
        director.tell(changed(titled(&change.to_string())));
        assert_eq!(number(&quick.next_change().await), change);
    }

    let first = slow.next().await.unwrap();
    assert!(matches!(first, Event::Snapshot { .. }));
    assert_eq!(number(&first), 0);
    let second = slow.next().await.unwrap();
    assert!(matches!(second, Event::Snapshot { .. }));
    assert_eq!(number(&second), last);
    director.tell(changed(titled("9999")));
    let third = slow.next_change().await;
    assert!(matches!(third, Event::Agent { .. }));
    assert_eq!(number(&third), 9999);
}

#[tokio::test(start_paused = true)]
async fn a_loop_that_hangs_is_said_to_be_lost_after_a_few_seconds() {
    // Nobody runs it, and to those who ask that is the same.
    let (asker, _hangs) = Driver::new(Floor::new(), Vec::new(), |_| Ok(Handle::current()));
    let router = router(asker);
    for path in [AGENTS, PROJECTS, SITES, CALLS, LIGHT, EVENTS] {
        let asked = Instant::now();
        assert_eq!(ask(&router, Method::GET, path).await.status(), 503);
        assert_eq!(asked.elapsed().as_secs(), 3);
    }
}

#[test]
fn a_loop_that_panics_is_in_the_log() {
    let (log, _guard) = Log::keep();
    let runtime = Runtime::new().unwrap();
    let (asker, driver) = Driver::new(Floor::new(), Vec::new(), |_| Ok(runtime.handle().clone()));
    let router = router(asker.clone());
    let asked = runtime.spawn(async move {
        let nothing = asker.read(|_| panic!("Read: Secret title")).await;
        nothing.is_err()
    });

    crate::run(driver);

    assert!(runtime.block_on(asked).unwrap());
    let answer = runtime.block_on(ask(&router, Method::GET, AGENTS));
    assert_eq!(answer.status(), 503);
    let lines = log.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("ERROR"));
    assert!(lines[0].contains("The floor's loop panicked"));
    assert!(!lines[0].contains("Secret title"));
}

/// Lets the test itself report, at the very moment that it wants.
struct Lends(oneshot::Sender<Reporter>);

impl Source for Lends {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("lends", laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        drop(self.0.send(reporter.clone()));
        Box::pin(async move {
            reporter.closed().await;
            Ok(())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn a_report_that_waited_while_the_loop_was_held_up_is_no_silence() {
    let (lend, lent) = oneshot::channel();
    let sources: Vec<Box<dyn Source>> = vec![Box::new(Lends(lend))];
    let (asker, driver) = Driver::new(Floor::new(), sources, |_| Ok(Handle::current()));
    let router = router(asker);
    let reporter = lent.await.unwrap();
    // The loop runs only while the test lets it.
    let mut running = pin!(driver.run());
    let mut page = select! {
        () = &mut running => panic!("The loop ended"),
        page = async {
            let first = Report::Snapshot(vec![titled("0")]);
            reporter.send(first).await.unwrap();
            let mut page = Page::open(&router).await;
            page.until(Page::has_the_chat).await;
            page
        } => page,
    };

    // It is held up. When it goes on, the report lies there, and the source's time is over.
    reporter.send(Report::Heartbeat).await.unwrap();
    sleep(Duration::from_mins(1)).await;

    let next = select! {
        () = &mut running => panic!("The loop ended"),
        next = async {
            sleep(Duration::from_secs(1)).await;
            reporter.send(Report::Gone(chat())).await.unwrap();
            page.next_change().await
        } => next,
    };
    assert!(matches!(next, Event::AgentLeft { .. }), "{next:?}");
}

/// How a source can end before its time.
#[derive(Clone, Copy)]
enum End {
    Error,
    Panic,
    PanicAtOnce,
    WithoutReason,
}

/// Reports one chat, and ends.
struct Ends(End);

#[derive(Debug, thiserror::Error)]
#[error("The records cannot be read")]
struct Unreadable(#[source] io::Error);

impl Source for Ends {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("ends", laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        assert!(!matches!(self.0, End::PanicAtOnce), "Read: Secret title");
        Box::pin(async move {
            reporter
                .send(Report::Snapshot(vec![titled("Secret title")]))
                .await?;
            match self.0 {
                End::Error => {
                    let why: Box<dyn Error + Send + Sync> =
                        Box::new(Unreadable(io::Error::other("The disk is gone")));
                    Err(why)
                }
                End::Panic | End::PanicAtOnce => panic!("Read: Secret title"),
                End::WithoutReason => Ok(()),
            }
        })
    }
}

/// Runs a source that ends beside one that goes on, and gives what the log says.
async fn log_of_an_end(end: End) -> String {
    let (log, _guard) = Log::keep();
    let (other, director) = directed("goes-on");
    let mut visitor = titled("Visitor");
    visitor.key = key("anthropic", "visitor");
    director.tell(snapshot(vec![visitor]));
    let began = Instant::now();
    let router = start(vec![Box::new(Ends(end)), other]);
    let mut page = Page::open(&router).await;
    page.until(|page| page.status("visitor").is_some()).await;

    if matches!(end, End::PanicAtOnce) {
        sleep(Duration::from_mins(1)).await;
        assert_eq!(page.status("chat"), None);
    } else {
        page.until(|page| page.status("chat") == Some(Status::Working))
            .await;
        page.until(|page| page.status("chat") == Some(Status::Unknown))
            .await;
        assert_eq!(began.elapsed().as_secs(), 45);
    }
    assert!(page.sites.values().all(|site| !site.reporting));

    // The rest goes on.
    let mut visitor = titled("Still here");
    visitor.key = key("anthropic", "visitor");
    director.tell(changed(visitor));
    page.until(|page| {
        page.agents
            .values()
            .any(|agent| agent.title.as_deref() == Some("Still here"))
    })
    .await;
    assert_eq!(page.status("visitor"), Some(Status::Working));
    assert_eq!(ask(&router, Method::GET, AGENTS).await.status(), 200);

    let lines = log.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("ERROR"));
    assert!(lines[0].contains("source=ends@laptop"));
    assert!(!lines[0].contains("Secret title"));
    lines[0].clone()
}

#[tokio::test(start_paused = true)]
async fn a_source_that_ends_with_an_error_is_named_with_the_reason() {
    let line = log_of_an_end(End::Error).await;
    assert!(line.contains("The records cannot be read: The disk is gone"));
}

#[tokio::test(start_paused = true)]
async fn a_source_that_panics_ends_alone() {
    assert!(log_of_an_end(End::Panic).await.contains("It panicked"));
}

#[tokio::test(start_paused = true)]
async fn a_source_that_panics_before_its_first_report_ends_alone() {
    let line = log_of_an_end(End::PanicAtOnce).await;
    assert!(line.contains("It panicked"));
}

#[tokio::test(start_paused = true)]
async fn a_source_that_just_ends_is_named_too() {
    let line = log_of_an_end(End::WithoutReason).await;
    assert!(line.contains("It ended by itself"));
}

/// A subagent of the session `session`, with a title and a folder that no log may have.
fn helper(session: AgentKey, state: State) -> Facts {
    Facts {
        state: Some(state),
        title: Some("Secret title".to_owned()),
        folder: Some("/secret/folder".to_owned()),
        ..Facts::new(
            key("anthropic", &format!("{}/helper", session.lab_id)),
            AgentKind::Subagent { session },
        )
    }
}

#[tokio::test(start_paused = true)]
async fn a_subagent_whose_session_never_comes_is_named_once_in_the_log() {
    let (log, _guard) = Log::keep();
    let (sessions, does) = directed("sessions");
    let (details, knows) = directed("details");
    let router = start(vec![sessions, details]);
    does.tell(snapshot(vec![titled("0")]));
    let nowhere = || helper(key("anthropic", "nowhere"), State::Working);
    knows.tell(snapshot(vec![helper(chat(), State::Working), nowhere()]));
    let mut page = Page::open(&router).await;
    page.until(|page| page.status("chat/helper").is_some())
        .await;

    // News of it does not start the time over.
    sleep(Duration::from_secs(30)).await;
    knows.tell(changed(nowhere()));
    sleep(Duration::from_secs(14)).await;
    assert_eq!(log.lines(), Vec::<String>::new());

    sleep(Duration::from_secs(2)).await;
    let lines = log.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("WARN"));
    assert!(lines[0].contains(r#"subagent="nowhere/helper" session="nowhere""#));
    assert!(!lines[0].to_lowercase().contains("secret"));

    knows.tell(changed(nowhere()));
    knows.tell(snapshot(vec![helper(chat(), State::Working), nowhere()]));
    sleep(Duration::from_mins(5)).await;
    assert_eq!(log.lines().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_subagent_that_nobody_misses_is_not_in_the_log() {
    let (log, _guard) = Log::keep();
    let (sessions, does) = directed("sessions");
    let (details, knows) = directed("details");
    let router = start(vec![sessions, details]);
    does.tell(snapshot(Vec::new()));
    let over = helper(key("anthropic", "over"), State::Ended);
    let gone = helper(key("anthropic", "gone"), State::Working);
    let gone_key = gone.key.clone();
    knows.tell(snapshot(vec![helper(chat(), State::Working), over, gone]));
    let page = Page::open(&router).await;
    // It waits for its session, and not for ever.
    sleep(Duration::from_secs(40)).await;
    does.tell(changed(titled("0")));
    knows.tell(Step::Say(Report::Gone(gone_key)));
    sleep(Duration::from_mins(1)).await;
    // The session leaves, and the floor forgets its subagent.
    does.tell(Step::Say(Report::Gone(chat())));
    sleep(Duration::from_mins(5)).await;
    assert_eq!(log.lines(), Vec::<String>::new());
    drop(page);
}

#[tokio::test(start_paused = true)]
async fn the_sources_end_when_nobody_can_ask_anymore() {
    let (source, director) = directed("sessions");
    let router = start(vec![source]);
    let page = Page::open(&router).await;
    drop(router);
    director.tell(snapshot(vec![titled("0")]));
    sleep(Duration::from_secs(1)).await;
    let runtime = Handle::current();
    assert_eq!(runtime.metrics().num_alive_tasks(), 2, "A page still reads");
    drop(page);
    sleep(Duration::from_secs(1)).await;
    assert_eq!(runtime.metrics().num_alive_tasks(), 0);
}
