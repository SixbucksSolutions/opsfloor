//! Who needs a person, and what the light says when somebody is silent.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::time::Duration;

use jiff::Timestamp;
use opsfloor_core::{
    agent::{Agent, AgentId, AgentKey, WaitingFor},
    card::{Board, Card, CardCall, CardFacts, CardNumber, Signature},
    event::Event,
    fake::{key, laptop},
    floor::{Floor, Now, Refused},
    light::{Call, Light, LightState, Watched},
    place::SiteId,
    source::{
        AgentKind, Facts, Report, SILENT_AFTER, SourceId, SourceInfo, SourceReport, SourceSite,
        State,
    },
};
use tokio::time::Instant;

const LINK: &str = "claude://claude.ai/epitaxy/chat";

fn start() -> Timestamp {
    "2026-01-01T12:00:00Z".parse().unwrap()
}

fn after(seconds: u64) -> Timestamp {
    start() + Duration::from_secs(seconds)
}

/// A floor with one source of agents and one of cards, and a clock that a test moves by hand.
struct Test {
    floor: Floor,
    began: Instant,
    now: Now,
    agents: SourceId,
    cards: SourceId,
}

impl Test {
    /// Both sources are there, and neither has spoken.
    fn new() -> Self {
        let now = Now {
            wall: start(),
            instant: Instant::now(),
        };
        let agents = SourceInfo::new("agents", laptop());
        let cards = SourceInfo::of_cards("cards", "Boards");
        let mut floor = Floor::new();
        floor.add_source(agents.clone(), now);
        floor.add_source(cards.clone(), now);
        Self {
            floor,
            began: now.instant,
            now,
            agents: agents.id,
            cards: cards.id,
        }
    }

    /// Both sources have spoken, and this is all there is.
    fn with(agents: Vec<Facts>, cards: Vec<CardFacts>) -> Self {
        let mut test = Self::new();
        test.say_agents(Report::Snapshot(agents));
        test.say_cards(Report::Cards(cards));
        test
    }

    fn at(&mut self, seconds: u64) -> &mut Self {
        self.now = Now {
            wall: after(seconds),
            instant: self.began + Duration::from_secs(seconds),
        };
        self
    }

    fn say(&mut self, source: SourceId, report: Report) -> Vec<Event> {
        self.floor
            .take(SourceReport { source, report }, self.now)
            .unwrap()
    }

    fn say_agents(&mut self, report: Report) -> Vec<Event> {
        self.say(self.agents.clone(), report)
    }

    fn say_cards(&mut self, report: Report) -> Vec<Event> {
        self.say(self.cards.clone(), report)
    }

    fn state(&self) -> LightState {
        self.floor.light().state
    }

    fn only_call(&self) -> Call {
        let mut calls = self.floor.calls();
        assert_eq!(calls.len(), 1, "{calls:#?}");
        calls.pop().unwrap()
    }

    fn agent(&self, key: &AgentKey) -> Agent {
        let id = AgentId::of(key);
        let agents = self.floor.agents();
        agents.into_iter().find(|agent| agent.id == id).unwrap()
    }
}

fn chat() -> AgentKey {
    key("anthropic", "chat")
}

fn other_chat() -> AgentKey {
    key("openai", "other")
}

fn session(key: AgentKey, link: &str, state: State) -> Facts {
    Facts {
        state: Some(state),
        open_url: Some(link.to_owned()),
        ..Facts::new(key, AgentKind::Session)
    }
}

fn does(state: State) -> Facts {
    session(chat(), LINK, state)
}

const ASKS: State = State::Waiting(Some(WaitingFor::Permission));

fn changed(facts: Facts) -> Report {
    Report::Changed(Box::new(facts))
}

fn card(number: u32) -> CardFacts {
    CardFacts::new(Card {
        board: Board {
            id: "lighthouse".to_owned(),
            name: "Lighthouse".to_owned(),
        },
        number: CardNumber::new(number),
        title: format!("Card {number}"),
        url: "http://127.0.0.1:8811/board/lighthouse".to_owned(),
    })
}

/// A card that needs a person since the third second.
fn calls(number: u32, signed: Option<&str>) -> CardFacts {
    CardFacts {
        call: Some(CardCall {
            what: Some("Choose a color".to_owned()),
            signed: signed.map(str::to_owned),
            since: after(3),
        }),
        ..card(number)
    }
}

fn worked_on(number: u32, signatures: &[(&str, u64)]) -> CardFacts {
    CardFacts {
        worked_on: signatures
            .iter()
            .map(|(link, seconds)| Signature {
                link: (*link).to_owned(),
                at: after(*seconds),
            })
            .collect(),
        ..card(number)
    }
}

#[test]
fn it_is_calm_only_when_every_source_reports_and_nobody_calls() {
    let mut test = Test::new();
    assert_eq!(test.state(), LightState::Unknown, "Nobody has looked yet");
    test.say_agents(Report::Snapshot(Vec::new()));
    assert_eq!(test.state(), LightState::Unknown, "Nobody read the cards");
    // It is alive, and still nobody knows a card.
    test.say_cards(Report::Heartbeat);
    assert_eq!(test.state(), LightState::Unknown);
    test.say_cards(Report::Cards(Vec::new()));
    assert_eq!(
        test.floor.light(),
        Light {
            state: LightState::Calm,
            calls: Vec::new(),
            gaps: Vec::new(),
            unclear: Vec::new(),
            prompts_unseen: Vec::new(),
        }
    );

    let mut other = Test::new();
    other.say_cards(Report::Cards(Vec::new()));
    assert_eq!(other.state(), LightState::Unknown, "Nobody saw the agents");
}

#[test]
fn a_source_that_is_not_even_there_is_a_gap_too() {
    let now = Now {
        wall: start(),
        instant: Instant::now(),
    };
    let missing = |floor: &Floor| -> Vec<Watched> {
        let light = floor.light();
        assert_eq!(light.state, LightState::Unknown);
        let unnamed = light.gaps.into_iter().filter(|gap| gap.name.is_none());
        unnamed.map(|gap| gap.watched).collect()
    };
    let mut floor = Floor::new();
    assert_eq!(missing(&floor), [Watched::Agents, Watched::Cards]);
    let agents = SourceInfo::new("agents", laptop());
    floor.add_source(agents.clone(), now);
    assert_eq!(missing(&floor), [Watched::Cards]);
    let report = Report::Snapshot(Vec::new());
    let source = agents.id;
    drop(floor.take(SourceReport { source, report }, now).unwrap());
    assert_eq!(missing(&floor), [Watched::Cards]);
}

#[test]
fn a_silent_source_never_leaves_it_calm() {
    for silent in [Watched::Agents, Watched::Cards] {
        let mut test = Test::with(vec![does(State::Idle)], Vec::new());
        assert_eq!(test.state(), LightState::Calm);
        test.at(30);
        match silent {
            Watched::Agents => test.say_cards(Report::Heartbeat),
            Watched::Cards => test.say_agents(Report::Heartbeat),
        };
        assert_eq!(test.floor.next_silence(), Some(test.began + SILENT_AFTER));
        test.at(45);
        let events = test.floor.notice_silence(test.now);
        let light = test.floor.light();
        assert_eq!(light.state, LightState::Unknown);
        assert_eq!(light.gaps.len(), 1);
        assert_eq!(light.gaps[0].watched, silent);
        assert_eq!(light.gaps[0].seen_at, Some(start()));
        let name = match silent {
            Watched::Agents => "Laptop",
            Watched::Cards => "Boards",
        };
        assert_eq!(light.gaps[0].name.as_deref(), Some(name));
        assert!(events.contains(&Event::Light { light }));

        test.at(50);
        match silent {
            Watched::Agents => test.say_agents(Report::Heartbeat),
            Watched::Cards => test.say_cards(Report::Heartbeat),
        };
        assert_eq!(test.state(), LightState::Calm, "It is back");
    }
}

#[test]
fn a_known_call_wins_over_a_silent_source_and_the_gap_is_named() {
    let mut test = Test::with(vec![does(ASKS)], vec![calls(7, None)]);
    assert_eq!(test.floor.calls().len(), 2);
    // The source of the cards falls silent. Its own call is not known anymore, and that of the agent is.
    test.at(30).say_agents(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    let light = test.floor.light();
    assert_eq!(light.state, LightState::On);
    assert_eq!(light.gaps[0].watched, Watched::Cards);
    assert_eq!(test.only_call().agent, Some(AgentId::of(&chat())));

    // Then the other one falls silent too, and no call is known.
    test.at(75);
    test.floor.notice_silence(test.now);
    let light = test.floor.light();
    assert_eq!((light.state, light.gaps.len()), (LightState::Unknown, 2));

    // Both come back with nothing new to say, and both calls are as old as they were.
    test.at(80).say_agents(Report::Heartbeat);
    test.say_cards(Report::Heartbeat);
    let since: Vec<Timestamp> = test
        .floor
        .calls()
        .iter()
        .map(|call| call.began_at)
        .collect();
    assert_eq!(since, [start(), after(3)]);
}

#[test]
fn an_agent_that_nobody_can_tell_about_never_leaves_it_calm() {
    let mut test = Test::with(vec![does(State::Idle)], Vec::new());
    assert_eq!(test.state(), LightState::Calm);
    let id = AgentId::of(&chat());

    // Its source reports, and says that it cannot tell.
    let events = test.say_agents(changed(does(State::Unknown)));
    let light = test.floor.light();
    assert!(test.floor.sites()[0].reporting);
    assert_eq!((light.state, light.gaps.len()), (LightState::Unknown, 0));
    assert_eq!(light.unclear, [id]);
    assert!(events.contains(&Event::Light { light }));

    // A known call wins over it, and it is still named.
    test.say_cards(Report::Cards(vec![calls(7, None)]));
    let light = test.floor.light();
    assert_eq!((light.state, light.unclear), (LightState::On, vec![id]));
    test.say_cards(Report::Cards(Vec::new()));

    // Then its source falls silent, which is the whole reason from there on.
    test.at(30).say_cards(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    let light = test.floor.light();
    assert_eq!((light.state, light.gaps.len()), (LightState::Unknown, 1));
    assert_eq!(light.unclear, []);

    test.say_agents(changed(does(State::Idle)));
    assert_eq!(test.state(), LightState::Calm);
}

#[test]
fn an_agent_whose_prompts_nobody_would_see_is_named_and_the_light_keeps_its_state() {
    let unseen = |state| Facts {
        prompts_unseen: true,
        ..does(state)
    };
    let id = AgentId::of(&chat());
    let mut test = Test::with(vec![does(State::Working)], Vec::new());
    assert_eq!(test.floor.light().prompts_unseen, []);

    let events = test.say_agents(changed(unseen(State::Working)));
    let light = test.floor.light();
    assert_eq!(
        (light.state, &*light.prompts_unseen, light.unclear.len()),
        (LightState::Calm, &[id][..], 0)
    );
    assert_eq!(events, [Event::Light { light }], "And nothing else changed");

    // Another call does not take it out, and neither does one of its own, such as for a question.
    test.say_cards(Report::Cards(vec![calls(7, None)]));
    let light = test.floor.light();
    assert_eq!(
        (light.state, light.prompts_unseen),
        (LightState::On, vec![id])
    );
    test.say_cards(Report::Cards(Vec::new()));
    test.say_agents(changed(unseen(ASKS)));
    let light = test.floor.light();
    assert_eq!(
        (light.state, light.prompts_unseen),
        (LightState::On, vec![id])
    );

    // Nobody can tell what this one does at all, which says more. It is named once.
    test.say_agents(changed(unseen(State::Unknown)));
    let light = test.floor.light();
    assert_eq!((light.unclear, light.prompts_unseen), (vec![id], vec![]));

    test.say_agents(changed(unseen(State::Ended)));
    assert_eq!(test.floor.light().prompts_unseen, []);

    // A silent source is a gap, which stands for its agents.
    test.say_agents(changed(unseen(State::Working)));
    test.at(30).say_cards(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    let light = test.floor.light();
    assert_eq!((light.gaps.len(), light.prompts_unseen), (1, vec![]));
}

#[test]
fn a_silent_source_of_agents_does_not_take_the_agent_from_a_card() {
    let mut test = Test::with(vec![does(State::Idle)], vec![calls(7, Some(LINK))]);
    test.at(30).say_cards(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    assert_eq!(test.state(), LightState::On);
    assert_eq!(test.only_call().agent, Some(AgentId::of(&chat())));
}

#[test]
fn a_silent_source_of_cards_is_no_silent_machine() {
    let mut test = Test::new();
    test.say_agents(Report::Snapshot(Vec::new()));
    assert_eq!(test.floor.sites().len(), 1);
    assert!(test.floor.sites()[0].reporting);
}

#[test]
fn two_machines_and_two_sources_on_one_are_each_named_once() {
    let mut test = Test::new();
    test.say_agents(Report::Snapshot(Vec::new()));
    test.say_cards(Report::Cards(Vec::new()));
    let away = SourceSite {
        id: SiteId::new("away"),
        ..laptop()
    };
    for (what, site) in [("a", laptop()), ("b", laptop()), ("a", away)] {
        test.floor.add_source(SourceInfo::new(what, site), test.now);
    }
    let names: Vec<Option<String>> = test
        .floor
        .light()
        .gaps
        .into_iter()
        .map(|gap| gap.name)
        .collect();
    assert_eq!(
        names,
        [Some("Laptop".to_owned()), Some("Laptop".to_owned())]
    );
}

#[test]
fn a_card_that_calls_has_all_that_a_person_needs() {
    let test = Test::with(vec![does(State::Idle)], vec![calls(7, Some(LINK)), card(8)]);
    let call = test.only_call();
    assert_eq!(call.agent, Some(AgentId::of(&chat())));
    assert_eq!(call.card, Some(calls(7, None).card));
    assert_eq!(call.what.as_deref(), Some("Choose a color"));
    assert_eq!(call.waiting_for, None);
    assert_eq!(call.answer_url.as_deref(), Some(LINK));
    assert_eq!(call.began_at, after(3));
}

#[test]
fn the_link_is_compared_letter_by_letter_and_never_guessed() {
    for signed in [
        "claude://claude.ai/epitaxy/Chat",
        "claude://claude.ai/epitaxy/chat/",
        "claude://claude.ai/epitaxy/chat ",
        "claude://claude.ai/epitaxy/cha",
        "chat",
        "",
    ] {
        let test = Test::with(
            vec![does(State::Idle)],
            vec![CardFacts {
                worked_on: worked_on(7, &[(signed, 1)]).worked_on,
                ..calls(7, Some(signed))
            }],
        );
        let call = test.only_call();
        assert_eq!(call.agent, None, "{signed:?}");
        assert_eq!(call.answer_url.as_deref(), Some(signed));
        assert_eq!(test.agent(&chat()).ticket, None, "{signed:?}");
        assert_eq!(test.state(), LightState::On);
    }
}

#[test]
fn a_card_without_a_signature_calls_without_an_agent() {
    // The only agent there is would be an easy guess.
    let test = Test::with(vec![does(State::Working)], vec![calls(7, None)]);
    let call = test.only_call();
    assert_eq!((call.agent, call.answer_url), (None, None));
}

#[test]
fn a_link_that_two_agents_have_names_neither() {
    let agents = vec![
        does(State::Idle),
        session(other_chat(), LINK, State::Working),
    ];
    let cards = vec![calls(7, Some(LINK)), worked_on(8, &[(LINK, 1)])];
    let mut test = Test::with(agents, cards);
    let call = test.only_call();
    assert_eq!(call.agent, None);
    assert_eq!(
        call.answer_url.as_deref(),
        Some(LINK),
        "It opens all the same"
    );
    assert_eq!(test.agent(&chat()).ticket, None);
    // One of them leaves, and nobody has to say anything about the cards again.
    test.say_agents(Report::Gone(other_chat()));
    assert_eq!(test.only_call().agent, Some(AgentId::of(&chat())));
    assert_eq!(test.agent(&chat()).ticket, Some(card(8).card));
}

#[test]
fn the_agent_of_a_call_is_always_in_the_list() {
    let mut test = Test::with(vec![does(State::Idle)], vec![calls(7, Some(LINK))]);
    let events = test.say_agents(Report::Gone(chat()));
    let [Event::Light { light }, Event::AgentLeft { .. }] = &*events else {
        panic!("The call has to lose its agent before the agent leaves: {events:#?}");
    };
    assert_eq!(light.calls[0].agent, None);
    assert_eq!(light.calls[0].answer_url.as_deref(), Some(LINK));

    let events = test.say_agents(changed(does(State::Idle)));
    let [Event::Agent { .. }, Event::Light { light }] = &*events else {
        panic!("The agent has to come before the call that names it: {events:#?}");
    };
    assert_eq!(light.calls[0].agent, Some(AgentId::of(&chat())));
}

#[test]
fn an_agent_that_waits_and_has_a_card_is_one_call_that_stays_the_same() {
    let mut test = Test::with(vec![does(State::Working)], Vec::new());
    test.at(1).say_agents(changed(does(ASKS)));
    let first = test.only_call();
    assert_eq!((first.card, first.began_at), (None, after(1)));

    test.at(4)
        .say_cards(Report::Cards(vec![calls(7, Some(LINK))]));
    let both = test.only_call();
    assert_eq!(both.id, first.id);
    assert_eq!(both.waiting_for, Some(WaitingFor::Permission));
    assert!(both.card.is_some());
    assert_eq!(both.began_at, after(1), "The first of the two moments");

    // The prompt is over before the card.
    test.at(5).say_agents(changed(does(State::Working)));
    let card_alone = test.only_call();
    assert_eq!((card_alone.id, card_alone.began_at), (first.id, after(3)));

    // It asks again, and now the card is over first.
    test.at(6).say_agents(changed(does(ASKS)));
    test.at(7).say_cards(Report::Cards(Vec::new()));
    let prompt_alone = test.only_call();
    assert_eq!((prompt_alone.id, prompt_alone.card), (first.id, None));
    assert_eq!(prompt_alone.began_at, after(6));
}

#[test]
fn no_two_calls_ever_have_the_same_id() {
    // The card calls first, its agent waits too, and the card is over. So the agent goes on with the ID of the card's call.
    let mut test = Test::with(vec![does(ASKS)], vec![calls(7, Some(LINK))]);
    test.say_cards(Report::Cards(Vec::new()));
    let prompt = test.only_call();
    // Then somebody else calls with that card.
    test.say_cards(Report::Cards(vec![calls(7, None)]));
    let ids: Vec<_> = test.floor.calls().iter().map(|call| call.id).collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert!(ids.contains(&prompt.id));
}

#[test]
fn an_agent_with_two_cards_that_call_is_two_calls_and_its_prompt_is_none_of_its_own() {
    let cards = vec![calls(7, Some(LINK)), calls(8, Some(LINK))];
    let test = Test::with(vec![does(ASKS)], cards);
    let calls = test.floor.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.card.is_some()));
    assert!(calls.iter().all(|call| call.waiting_for.is_some()));
}

#[test]
fn a_subagent_that_waits_is_answered_in_its_session() {
    let helper = Facts {
        state: Some(ASKS),
        ..Facts::new(
            key("anthropic", "chat/helper"),
            AgentKind::Subagent { session: chat() },
        )
    };
    let test = Test::with(vec![does(State::Working), helper], Vec::new());
    let call = test.only_call();
    assert_eq!(
        call.agent,
        Some(AgentId::of(&key("anthropic", "chat/helper")))
    );
    assert_eq!(call.answer_url.as_deref(), Some(LINK));
}

#[test]
fn a_link_that_a_subagent_shares_with_its_session_is_that_of_the_session() {
    let helper = Facts {
        state: Some(State::Working),
        open_url: Some(LINK.to_owned()),
        ..Facts::new(
            key("openai", "helper"),
            AgentKind::Subagent { session: chat() },
        )
    };
    let agents = vec![does(State::Working), helper];
    let cards = vec![worked_on(8, &[(LINK, 1)]), calls(7, Some(LINK))];
    let test = Test::with(agents, cards);
    assert_eq!(test.only_call().agent, Some(AgentId::of(&chat())));
    assert!(test.agent(&chat()).ticket.is_some());
    assert_eq!(test.agent(&key("openai", "helper")).ticket, None);
}

#[test]
fn the_ticket_is_the_card_that_the_agent_signed_last() {
    let cards = vec![
        worked_on(7, &[(LINK, 5), ("claude://another", 9)]),
        worked_on(8, &[(LINK, 6)]),
        // Who calls does not work on it by that alone.
        calls(9, Some(LINK)),
    ];
    let mut test = Test::with(vec![does(State::Working)], cards);
    let ticket = test.agent(&chat()).ticket.unwrap();
    assert_eq!(ticket.number.as_str(), "#0008");

    // The work on it is over, and the news is one about the agent.
    let events = test.say_cards(Report::Cards(vec![worked_on(7, &[(LINK, 5)])]));
    let ticket = |event: &Event| match event {
        Event::Agent { agent } => agent.ticket.clone(),
        _ => None,
    };
    assert_eq!(events.iter().find_map(ticket), Some(card(7).card));

    // It is the last one that anybody knew, as a title is.
    test.at(30).say_agents(Report::Heartbeat);
    test.at(45);
    test.floor.notice_silence(test.now);
    assert_eq!(test.agent(&chat()).ticket, Some(card(7).card));
}

#[test]
fn a_report_that_changes_nothing_sends_no_light() {
    let mut test = Test::with(vec![does(ASKS)], vec![calls(7, Some(LINK))]);
    test.at(10);
    assert_eq!(test.say_cards(Report::Heartbeat), []);
    assert_eq!(
        test.say_cards(Report::Cards(vec![calls(7, Some(LINK))])),
        []
    );
    assert_eq!(test.say_agents(changed(does(ASKS))), []);
}

#[test]
fn a_source_that_reports_what_it_does_not_watch_is_no_sign_of_life() {
    let mut test = Test::new();
    test.say_agents(Report::Snapshot(Vec::new()));
    let source = test.cards.clone();
    let report = Report::Snapshot(Vec::new());
    let answer = test.floor.take(SourceReport { source, report }, test.now);
    assert_eq!(answer, Err(Refused::Misplaced(test.cards.clone())));
    assert_eq!(test.state(), LightState::Unknown);

    let mut other = Test::new();
    other.say_cards(Report::Cards(Vec::new()));
    let source = other.agents.clone();
    let report = Report::Cards(Vec::new());
    let answer = other.floor.take(SourceReport { source, report }, other.now);
    assert_eq!(answer, Err(Refused::Misplaced(other.agents.clone())));
    assert_eq!(other.state(), LightState::Unknown);
}

#[test]
fn only_a_floor_for_a_drill_says_that_it_is_one() {
    let is_drill = |floor: &Floor| matches!(floor.snapshot(), Event::Snapshot { drill: true, .. });
    assert!(!is_drill(&Floor::new()));
    assert!(is_drill(&Floor::for_a_drill()));
}

#[test]
fn a_card_number_has_a_hash_and_at_least_four_digits() {
    let written = [7, 159, 12_345].map(|number| CardNumber::new(number).as_str().to_owned());
    assert_eq!(written, ["#0007", "#0159", "#12345"]);
}
