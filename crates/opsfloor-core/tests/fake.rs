//! What the tests of other crates rely on: the fake source does what it is told, in the order that it is told.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{collections::BTreeSet, time::Duration};

use jiff::Timestamp;
use opsfloor_core::{
    agent::{AgentId, Speed, Status},
    event::Event,
    fake::{FakeSource, Recorded, STORY_LASTS, Step, TITLE_WITH_HTML, key, laptop, record, story},
    light::{Call, Light, LightState, Watched},
    source::{HEARTBEAT_EVERY, Report, Reporter, Source, SourceInfo, SourceReport, reports},
};
use tokio::{sync::mpsc, time::Instant};

fn info() -> SourceInfo {
    SourceInfo::new("fake", laptop())
}

fn start() -> Timestamp {
    "2026-01-01T12:00:00Z".parse().unwrap()
}

async fn play_story() -> Vec<Recorded> {
    let sources = story(start())
        .into_iter()
        .map(|source| -> Box<dyn Source> { Box::new(source) })
        .collect();
    record(sources, start(), STORY_LASTS).await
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
        (500, "made-up-dev-lead/reader Working"),
        (2000, "made-up-dev-lead Idle"),
        (3000, "made-up-architect Waiting"),
        (5000, "made-up-architect Working"),
        (7000, "made-up-visitor Idle"),
        (8000, "Left"),
        (9000, "Left"),
        (54_000, "made-up-architect Unknown"),
        (54_000, "made-up-dev-lead Unknown"),
        (60_000, "made-up-architect Working"),
    ] {
        assert!(
            seen.contains(&(expected.0, expected.1.to_owned())),
            "{expected:?} is missing in {seen:#?}"
        );
    }
}

/// The light as a page has it after everything that came up to this moment.
fn light_at(story: &[Recorded], moment: u64) -> Light {
    story
        .iter()
        .take_while(|recorded| recorded.after_ms <= moment)
        .filter_map(|recorded| match &recorded.event {
            Event::Snapshot { light, .. } | Event::Light { light } => Some(light.clone()),
            _ => None,
        })
        .last()
        .unwrap()
}

/// A call in short: who, on which card, for what, and since how many seconds after the start.
fn in_short(call: &Call) -> String {
    let who = ["architect", "dev-lead"].into_iter().find(|name| {
        let labs = ["anthropic", "openai"].map(|lab| key(lab, &format!("made-up-{name}")));
        labs.iter().any(|key| Some(AgentId::of(key)) == call.agent)
    });
    let since = call.began_at.duration_since(start()).as_secs();
    let card = call.card.as_ref().map(|card| card.number.as_str());
    let what = call.waiting_for.map(|what| format!("{what:?}"));
    format!(
        "{} {} {} {since}",
        who.unwrap_or("nobody"),
        card.unwrap_or("-"),
        what.as_deref().unwrap_or("-"),
    )
}

/// The table at `story`, with a look before and after each of its moments.
#[tokio::test(start_paused = true)]
async fn the_story_has_the_right_calls_at_every_moment() {
    use LightState::{Calm, On, Unknown};
    use Watched::{Agents, Cards};

    let lamp = "dev-lead #0007 - 2";
    let unsigned = "nobody #0012 - 5";
    let stranger = "nobody #1021 - 6";
    let moments: [(u64, LightState, &[&str], &[Watched]); 16] = [
        (0, Unknown, &[], &[Agents, Cards]),
        (500, Unknown, &[], &[Cards]),
        (1000, Calm, &[], &[]),
        (2000, On, &[lamp], &[]),
        (3000, On, &[lamp, "architect - Permission 3"], &[]),
        (4000, On, &[lamp, "architect #0003 Permission 3"], &[]),
        (5000, On, &[lamp], &[]),
        (6000, On, &[lamp, unsigned, stranger], &[]),
        (9000, Calm, &[], &[]),
        (54_000, Unknown, &[], &[Agents]),
        (56_000, On, &["dev-lead #0007 - 56"], &[Agents]),
        (58_000, Unknown, &[], &[Agents]),
        (60_000, Calm, &[], &[]),
        (103_000, Unknown, &[], &[Cards]),
        (105_000, On, &["architect - Answer 105"], &[Cards]),
        (107_000, Unknown, &[], &[Cards]),
    ];
    let story = play_story().await;
    let mut ends = moments.iter().skip(1).map(|(moment, ..)| *moment);
    for (moment, state, calls, gaps) in &moments {
        let end = ends.next().unwrap_or(109_000);
        for look in [*moment, end - 1] {
            let light = light_at(&story, look);
            let said: Vec<String> = light.calls.iter().map(in_short).collect();
            let missing: Vec<Watched> = light.gaps.iter().map(|gap| gap.watched).collect();
            assert_eq!(
                (light.state, said, missing),
                (
                    *state,
                    calls.iter().map(|call| (*call).to_owned()).collect(),
                    gaps.to_vec()
                ),
                "At {look} ms"
            );
        }
    }
    assert_eq!(light_at(&story, 109_000).state, Calm);
    let keeper = AgentId::of(&key("anthropic", "made-up-keeper"));
    for look in [111_000, 112_999] {
        let light = light_at(&story, look);
        assert_eq!((light.state, light.unclear), (Unknown, vec![keeper]));
    }
    assert_eq!(light_at(&story, 113_000).state, Calm);

    // The architect's prompt and its card are one call, which stays the same one.
    let ids = |moment| {
        light_at(&story, moment)
            .calls
            .into_iter()
            .map(|call| call.id)
    };
    assert!(ids(3000).eq(ids(4000)));
}

/// Whoever works on the light or on the marks of the speeds needs nothing but the story.
#[tokio::test(start_paused = true)]
async fn the_story_has_every_speed_and_every_light_with_and_without_unseen_prompts() {
    let story = play_story().await;
    let reader = AgentId::of(&key("openai", "made-up-dev-lead/reader"));
    for (moment, state, unseen) in [
        (1000, LightState::Calm, true),
        (2000, LightState::On, true),
        (5000, LightState::On, false),
        (9000, LightState::Calm, false),
        (54_000, LightState::Unknown, true),
        (56_000, LightState::On, true),
        (60_000, LightState::Calm, false),
        (103_000, LightState::Unknown, false),
    ] {
        let light = light_at(&story, moment);
        let expected = if unseen { vec![reader] } else { Vec::new() };
        assert_eq!(
            (light.state, light.prompts_unseen),
            (state, expected),
            "At {moment} ms"
        );
    }

    let speed_of = |name: &str| {
        story
            .iter()
            .rev()
            .find_map(|recorded| match &recorded.event {
                Event::Agent { agent } if agent.lab_id == name => Some(agent.speed),
                _ => None,
            })
    };
    for (name, speed) in [
        ("made-up-keeper", Some(Speed::Standard)),
        ("made-up-architect", Some(Speed::Fast)),
        ("made-up-dev-lead", Some(Speed::Ultrafast)),
        ("made-up-visitor", None),
    ] {
        assert_eq!(speed_of(name), Some(speed), "{name}");
    }
}

/// The page can say nothing of a version that is not there, so each name is as its lab writes it.
#[tokio::test(start_paused = true)]
async fn every_model_of_the_story_has_a_version() {
    let models: BTreeSet<_> = play_story()
        .await
        .into_iter()
        .filter_map(|recorded| match recorded.event {
            Event::Agent { agent } => agent.model,
            _ => None,
        })
        .collect();
    let expected = [
        "claude-haiku-5-5",
        "claude-opus-5-6",
        "claude-sonnet-5-6",
        "gpt-6.1-sol",
        "gpt-6.3-astra",
    ];
    assert!(models.iter().eq(expected.iter()), "{models:?}");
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
