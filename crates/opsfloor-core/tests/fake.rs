//! What the tests of other crates rely on: the fake source does what it is told, in the order that it is told.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::time::Duration;

use opsfloor_core::{
    agent::Status,
    event::Event,
    fake::{FakeSource, Recorded, Step, TITLE_WITH_HTML, laptop, record, story},
    source::{HEARTBEAT_EVERY, Report, Reporter, Source, SourceInfo, SourceReport, reports},
};
use tokio::{sync::mpsc, time::Instant};

fn info() -> SourceInfo {
    SourceInfo::new("fake", laptop())
}

async fn play_story() -> Vec<Recorded> {
    let sources = story()
        .into_iter()
        .map(|source| -> Box<dyn Source> { Box::new(source) })
        .collect();
    record(
        sources,
        "2026-01-01T12:00:00Z".parse().unwrap(),
        Duration::from_mins(1),
    )
    .await
}

/// The next report, and how many seconds after the start it came.
async fn next(incoming: &mut mpsc::Receiver<SourceReport>, began: Instant) -> (u64, Report) {
    let report = incoming.recv().await.unwrap().report;
    (began.elapsed().as_secs(), report)
}

#[tokio::test(start_paused = true)]
async fn the_story_is_the_same_each_time() {
    let first = play_story().await;
    assert_eq!(first, play_story().await);
}

#[tokio::test(start_paused = true)]
async fn an_agent_starts_changes_ends_and_turns_unknown() {
    let seen: Vec<(u64, String)> = play_story()
        .await
        .into_iter()
        .filter_map(|recorded| match recorded.event {
            Event::Agent { agent } => Some((
                recorded.after_ms,
                format!("{} {:?}", agent.lab_id, agent.status),
            )),
            Event::AgentLeft { .. } => Some((recorded.after_ms, "Left".to_owned())),
            _ => None,
        })
        .collect();
    for expected in [
        (0, "made-up-architect Working"),
        (500, "made-up-architect/helper Working"),
        (1000, "made-up-architect Waiting"),
        (2000, "made-up-architect Working"),
        (3000, "made-up-visitor Idle"),
        (4000, "Left"),
        (5000, "Left"),
        (50_000, "made-up-architect Unknown"),
        (50_000, "made-up-dev-lead Unknown"),
    ] {
        assert!(
            seen.contains(&(expected.0, expected.1.to_owned())),
            "{expected:?} is missing in {seen:#?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn the_story_has_a_title_with_html_and_two_labs() {
    let agents: Vec<_> = play_story()
        .await
        .into_iter()
        .filter_map(|recorded| match recorded.event {
            Event::Agent { agent } => Some(agent),
            _ => None,
        })
        .collect();
    assert!(
        agents
            .iter()
            .any(|agent| agent.title.as_deref() == Some(TITLE_WITH_HTML))
    );
    assert!(agents.iter().any(|agent| agent.lab.as_str() == "openai"));
    assert!(agents.iter().any(|agent| agent.status == Status::Waiting));
}

#[tokio::test(start_paused = true)]
async fn a_heartbeat_comes_when_there_is_nothing_else() {
    let (sender, mut incoming) = reports();
    let began = Instant::now();
    let source = FakeSource::scripted(
        info(),
        vec![
            Step::Say(Report::Snapshot(vec![])),
            Step::Wait(Duration::from_secs(20)),
            Step::Say(Report::Snapshot(vec![])),
        ],
    );
    let running = tokio::spawn(Box::new(source).run(Reporter::new(info().id, sender)));
    assert_eq!(
        next(&mut incoming, began).await,
        (0, Report::Snapshot(vec![]))
    );
    assert_eq!(next(&mut incoming, began).await, (15, Report::Heartbeat));
    assert_eq!(
        next(&mut incoming, began).await,
        (20, Report::Snapshot(vec![]))
    );
    assert_eq!(next(&mut incoming, began).await, (35, Report::Heartbeat));

    // It ends when nobody reads its reports anymore.
    drop(incoming);
    running.await.unwrap().unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_test_can_tell_it_what_to_do() {
    let (sender, mut incoming) = reports();
    let (source, director) = FakeSource::directed(info());
    tokio::spawn(Box::new(source).run(Reporter::new(info().id, sender)));
    director.tell(Step::Say(Report::Snapshot(vec![])));
    assert_eq!(
        incoming.recv().await.unwrap().report,
        Report::Snapshot(vec![])
    );

    director.tell(Step::GoSilent);
    let quiet = tokio::time::timeout(HEARTBEAT_EVERY * 10, incoming.recv()).await;
    assert!(quiet.is_err(), "It hangs, and sends no heartbeat");

    director.tell(Step::Say(Report::Heartbeat));
    assert_eq!(incoming.recv().await.unwrap().report, Report::Heartbeat);
    assert_eq!(incoming.recv().await.unwrap().report, Report::Heartbeat);
}
