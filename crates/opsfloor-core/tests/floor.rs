//! What the floor makes of what several sources say.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::time::Duration;

use jiff::Timestamp;
use opsfloor_core::{
    agent::{Agent, AgentId, AgentKey, ParentFrom, Status, WaitingFor},
    event::Event,
    fake::{key, laptop},
    floor::{Floor, Now, Refused},
    source::{
        AgentKind, Facts, Parent, Report, SILENT_AFTER, SourceId, SourceInfo, SourceReport, State,
    },
};
use tokio::time::Instant;

/// A floor with the two sources of one lab, and a clock that a test moves by hand.
struct Test {
    floor: Floor,
    began: Instant,
    now: Now,
    sessions: SourceId,
    details: SourceId,
}

impl Test {
    fn new() -> Self {
        let now = Now {
            wall: "2026-01-01T12:00:00Z".parse().unwrap(),
            instant: Instant::now(),
        };
        let sessions = SourceInfo::new("sessions", laptop());
        let details = SourceInfo::new("details", laptop());
        let mut floor = Floor::new();
        floor.add_source(sessions.clone(), now);
        floor.add_source(details.clone(), now);
        Self {
            floor,
            began: now.instant,
            now,
            sessions: sessions.id,
            details: details.id,
        }
    }

    fn at(&mut self, seconds: u64) -> &mut Self {
        let after = Duration::from_secs(seconds);
        self.now = Now {
            wall: start() + after,
            instant: self.began + after,
        };
        self
    }

    fn sessions_say(&mut self, report: Report) -> Vec<Event> {
        let source = self.sessions.clone();
        self.floor
            .take(SourceReport { source, report }, self.now)
            .unwrap()
    }

    fn details_say(&mut self, report: Report) -> Vec<Event> {
        let source = self.details.clone();
        self.floor
            .take(SourceReport { source, report }, self.now)
            .unwrap()
    }

    fn agent(&self, key: &AgentKey) -> Option<Agent> {
        let id = AgentId::of(key);
        self.floor.agents().into_iter().find(|agent| agent.id == id)
    }
}

fn start() -> Timestamp {
    "2026-01-01T12:00:00Z".parse().unwrap()
}

fn chat() -> AgentKey {
    key("anthropic", "chat")
}

fn helper() -> AgentKey {
    key("anthropic", "chat/helper")
}

fn does(state: State) -> Facts {
    Facts {
        state: Some(state),
        ..Facts::new(chat(), AgentKind::Session)
    }
}

fn titled(title: &str) -> Facts {
    Facts {
        title: Some(title.to_owned()),
        commands: Some(3),
        ..Facts::new(chat(), AgentKind::Session)
    }
}

fn helper_works() -> Facts {
    subagent(helper(), Some(chat()))
}

/// A subagent of the chat that works.
fn subagent(key: AgentKey, parent: Option<AgentKey>) -> Facts {
    Facts {
        state: Some(State::Working),
        parent: parent.map(|key| Parent {
            key,
            from: ParentFrom::Lab,
        }),
        ..Facts::new(key, AgentKind::Subagent { session: chat() })
    }
}

fn changed(facts: Facts) -> Report {
    Report::Changed(Box::new(facts))
}

#[test]
fn two_sources_meet_in_one_agent_in_either_order() {
    let mut one = Test::new();
    one.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    one.details_say(Report::Snapshot(vec![titled("Lamp"), helper_works()]));

    let mut other = Test::new();
    other.details_say(Report::Snapshot(vec![titled("Lamp"), helper_works()]));
    assert!(
        other.floor.agents().is_empty(),
        "Nobody said yet that the chat runs"
    );
    other.sessions_say(Report::Snapshot(vec![does(State::Working)]));

    assert_eq!(one.floor.agents(), other.floor.agents());
    let chat = one.agent(&chat()).unwrap();
    assert_eq!(chat.status, Status::Working);
    assert_eq!(chat.title.as_deref(), Some("Lamp"));
    assert_eq!(chat.commands, Some(3));
    assert_eq!(one.agent(&helper()).unwrap().parent, Some(chat.id));
}

#[test]
fn neither_source_overwrites_what_the_other_knows() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    test.details_say(Report::Snapshot(vec![titled("Lamp")]));
    test.sessions_say(changed(does(State::Waiting(Some(WaitingFor::Answer)))));
    test.details_say(changed(titled("Lighthouse")));

    let chat = test.agent(&chat()).unwrap();
    assert_eq!(chat.title.as_deref(), Some("Lighthouse"));
    assert_eq!(chat.status, Status::Waiting);
    assert_eq!(chat.waiting_for, Some(WaitingFor::Answer));
}

#[test]
fn a_source_can_take_back_what_it_said() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    test.details_say(Report::Snapshot(vec![titled("Lamp")]));
    assert_eq!(test.agent(&chat()).unwrap().title.as_deref(), Some("Lamp"));
    test.details_say(changed(Facts::new(chat(), AgentKind::Session)));
    assert_eq!(test.agent(&chat()).unwrap().title, None);
}

#[test]
fn what_nobody_says_is_empty() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Unknown)]));
    let chat = test.agent(&chat()).unwrap();
    assert_eq!(chat.status, Status::Unknown);
    assert_eq!(chat.model, None);
    assert_eq!(chat.commands, None);
    assert_eq!(chat.owner, None);
}

#[test]
fn a_chat_that_ends_leaves_with_its_subagents() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    test.details_say(Report::Snapshot(vec![titled("Lamp"), helper_works()]));

    // Its program was killed, and only one of the sources saw it.
    let left = test.sessions_say(Report::Gone(chat()));
    let expected = [helper(), chat()].map(|key| Event::AgentLeft {
        id: AgentId::of(&key),
    });
    assert_eq!(left, expected);
    assert!(test.floor.agents().is_empty());
}

/// The chat runs, and so do these subagents. The source of the subagents says nothing about the chat itself.
fn with_subagents(subagents: Vec<Facts>) -> Test {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    let count = subagents.len();
    test.details_say(Report::Snapshot(subagents));
    assert_eq!(
        test.floor.agents().len(),
        count + 1,
        "All of them are shown while the chat runs"
    );
    test
}

/// The chat is killed, and comes back with its ID. Nobody is there without it, and nobody comes back with it.
fn all_leave_with_the_chat(mut test: Test) {
    test.sessions_say(Report::Gone(chat()));
    assert_eq!(test.floor.agents(), [], "The chat was killed");
    test.sessions_say(changed(does(State::Working)));
    let back: Vec<AgentId> = test.floor.agents().iter().map(|agent| agent.id).collect();
    assert_eq!(back, [AgentId::of(&chat())]);
}

#[test]
fn a_subagent_leaves_with_its_session_when_its_parent_ended_before() {
    let below = key("anthropic", "chat/below");
    let mut test = with_subagents(vec![
        helper_works(),
        subagent(below.clone(), Some(helper())),
    ]);
    test.details_say(Report::Gone(helper()));
    let shown = test.agent(&below).unwrap();
    assert_eq!(shown.parent, Some(AgentId::of(&helper())));
    assert_eq!(shown.session, Some(AgentId::of(&chat())));
    all_leave_with_the_chat(test);
}

#[test]
fn a_subagent_without_a_parent_leaves_with_its_session() {
    all_leave_with_the_chat(with_subagents(vec![subagent(helper(), None)]));
}

#[test]
fn subagents_that_name_each_other_as_parents_leave_with_their_session() {
    let other = key("anthropic", "chat/other");
    all_leave_with_the_chat(with_subagents(vec![
        subagent(helper(), Some(other.clone())),
        subagent(other, Some(helper())),
    ]));
}

#[test]
fn a_subagent_waits_for_its_session() {
    let mut test = Test::new();
    test.details_say(Report::Snapshot(vec![helper_works()]));
    assert_eq!(test.floor.agents(), [], "Nobody said that its chat runs");
    let came: Vec<AgentKey> = test
        .sessions_say(Report::Snapshot(vec![does(State::Working)]))
        .into_iter()
        .filter_map(|event| match event {
            Event::Agent { agent } => Some(key(agent.lab.as_str(), &agent.lab_id)),
            _ => None,
        })
        .collect();
    assert_eq!(came, [chat(), helper()], "Its session comes first");
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Working);
    assert_eq!(test.agent(&chat()).unwrap().session, None);
}

#[test]
fn a_subagent_does_not_count_as_a_session_of_another() {
    let mut test = with_subagents(vec![helper_works()]);
    test.details_say(changed(Facts {
        state: Some(State::Working),
        ..Facts::new(
            key("anthropic", "chat/below"),
            AgentKind::Subagent { session: helper() },
        )
    }));
    assert_eq!(test.floor.agents().len(), 2);
}

#[test]
fn a_session_that_ended_and_is_shown_has_no_subagent_at_work() {
    let mut test = with_subagents(vec![helper_works()]);
    test.sessions_say(changed(does(State::Ended)));
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Ended);
    // Its source has not noticed yet.
    test.details_say(changed(helper_works()));
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Ended);
    // The chat goes on, and the subagent does not.
    test.sessions_say(changed(does(State::Working)));
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Ended);
}

#[test]
fn a_subagent_stays_when_the_source_of_its_session_falls_silent() {
    let mut test = with_subagents(vec![helper_works()]);
    test.at(30).details_say(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    assert_eq!(test.agent(&chat()).unwrap().status, Status::Unknown);
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Working);
}

#[test]
fn a_parent_can_be_of_another_lab_and_a_person_knows_best() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![]));
    test.details_say(Report::Snapshot(vec![]));
    let architect = key("openai", "architect");
    let with_parent = |key: AgentKey, from| Facts {
        parent: Some(Parent { key, from }),
        ..does(State::Idle)
    };
    test.details_say(changed(with_parent(helper(), ParentFrom::Lab)));
    test.sessions_say(changed(with_parent(architect.clone(), ParentFrom::Person)));
    let chat = test.agent(&chat()).unwrap();
    assert_eq!(chat.parent, Some(AgentId::of(&architect)));
    assert_eq!(chat.parent_from, Some(ParentFrom::Person));
}

#[test]
fn a_source_that_starts_again_forgets_who_ended_meanwhile() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    let events = test.sessions_say(Report::Snapshot(vec![]));
    assert_eq!(
        events,
        [Event::AgentLeft {
            id: AgentId::of(&chat())
        }]
    );
}

#[test]
fn a_report_that_changes_nothing_makes_no_event() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    test.details_say(Report::Snapshot(vec![]));
    test.at(10);
    assert!(test.sessions_say(Report::Heartbeat).is_empty());
    assert!(test.sessions_say(changed(does(State::Working))).is_empty());
    let seen_at = test.agent(&chat()).unwrap().seen_at;
    assert_eq!(
        seen_at,
        start() + Duration::from_secs(10),
        "Who asks still gets the last time"
    );
}

#[test]
fn a_silent_source_makes_only_its_own_agents_unknown() {
    let mut test = Test::new();
    test.sessions_say(Report::Snapshot(vec![does(State::Waiting(None))]));
    test.details_say(Report::Snapshot(vec![titled("Lamp"), helper_works()]));
    test.at(30).sessions_say(Report::Heartbeat);
    assert_eq!(test.floor.next_silence(), Some(test.began + SILENT_AFTER));

    test.at(44);
    assert!(test.floor.notice_silence(test.now).is_empty());
    test.at(45);
    test.floor.notice_silence(test.now);
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Unknown);
    let chat = test.agent(&chat()).unwrap();
    assert_eq!(chat.status, Status::Waiting);
    assert_eq!(
        chat.title.as_deref(),
        Some("Lamp"),
        "The last title is still the best one"
    );
    assert_eq!(
        chat.commands, None,
        "A count of what runs now would be a guess"
    );
    assert!(!test.floor.sites()[0].reporting);

    // It speaks again, and all is as before.
    test.at(50).details_say(Report::Heartbeat);
    assert_eq!(test.agent(&helper()).unwrap().status, Status::Working);
    assert!(test.floor.sites()[0].reporting);
}

#[test]
fn a_machine_is_not_calm_before_all_of_its_sources_spoke() {
    let mut test = Test::new();
    assert!(!test.floor.sites()[0].reporting);
    test.sessions_say(Report::Snapshot(vec![]));
    assert!(!test.floor.sites()[0].reporting);
    assert_eq!(test.floor.sites()[0].seen_at, None);
    test.details_say(Report::Snapshot(vec![]));
    assert!(test.floor.sites()[0].reporting);
}

#[test]
fn a_source_reports_from_its_first_snapshot_on() {
    let mut test = Test::new();
    test.details_say(Report::Snapshot(vec![]));
    for early in [
        Report::Heartbeat,
        changed(does(State::Working)),
        Report::Gone(chat()),
    ] {
        assert_eq!(test.sessions_say(early), []);
        assert!(!test.floor.sites()[0].reporting, "It has not looked yet");
        assert_eq!(test.floor.sites()[0].seen_at, None);
        assert_eq!(test.floor.agents(), []);
    }
    test.sessions_say(Report::Snapshot(vec![]));
    assert!(test.floor.sites()[0].reporting);
}

#[test]
fn an_agent_says_since_when_it_waits() {
    let mut test = Test::new();
    let waits = does(State::Waiting(Some(WaitingFor::Answer)));
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    assert_eq!(test.agent(&chat()).unwrap().waiting_since, None);
    let events = test.at(5).sessions_say(changed(waits.clone()));
    let first = Some(start() + Duration::from_secs(5));
    assert!(
        matches!(&*events, [Event::Agent { agent }, Event::Light { .. }] if agent.waiting_since == first),
        "{events:?}"
    );

    // Its source hangs, and nobody can tell. Then it starts over, and the agent waits still.
    test.at(50);
    test.floor.notice_silence(test.now);
    assert_eq!(test.agent(&chat()).unwrap().waiting_since, None);
    assert_eq!(test.floor.calls(), []);
    test.at(60)
        .sessions_say(Report::Snapshot(vec![waits.clone()]));
    assert_eq!(test.agent(&chat()).unwrap().waiting_since, first);
    assert_eq!(Some(test.floor.calls()[0].began_at), first);

    // It worked in between, so this is another wait.
    test.at(70).sessions_say(changed(does(State::Working)));
    test.at(80).sessions_say(changed(waits));
    assert_eq!(
        test.agent(&chat()).unwrap().waiting_since,
        Some(start() + Duration::from_secs(80))
    );
}

#[test]
fn a_call_lasts_as_long_as_the_agent_waits() {
    let mut test = Test::new();
    let waits = does(State::Waiting(Some(WaitingFor::Permission)));
    test.sessions_say(Report::Snapshot(vec![does(State::Working)]));
    test.at(5).sessions_say(changed(waits.clone()));
    test.at(20).sessions_say(changed(waits));
    let calls = test.floor.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].began_at, start() + Duration::from_secs(5));
    assert_eq!(calls[0].waiting_for, Some(WaitingFor::Permission));
    test.sessions_say(changed(does(State::Working)));
    assert!(test.floor.calls().is_empty());
}

#[test]
fn projects_are_counted() {
    let mut test = Test::new();
    let on = |lab_id: &str, project: &str| Facts {
        project: Some(project.to_owned()),
        state: Some(State::Idle),
        ..Facts::new(key("anthropic", lab_id), AgentKind::Session)
    };
    test.sessions_say(Report::Snapshot(vec![
        on("a", "Lighthouse"),
        on("b", "Harbor"),
        on("c", "Lighthouse"),
        does(State::Idle),
    ]));
    let projects: Vec<(String, u32)> = test
        .floor
        .projects()
        .into_iter()
        .map(|project| (project.name, project.agents))
        .collect();
    assert_eq!(
        projects,
        [("Harbor".to_owned(), 1), ("Lighthouse".to_owned(), 2)]
    );
}

#[test]
fn a_source_that_nobody_added_is_refused() {
    let mut test = Test::new();
    let stranger = SourceInfo::new("stranger", laptop()).id;
    let answer = test.floor.take(
        SourceReport {
            source: stranger.clone(),
            report: Report::Heartbeat,
        },
        test.now,
    );
    assert_eq!(answer, Err(Refused::Unknown(stranger)));
}
