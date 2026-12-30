//! What it says of the cards.

use std::sync::Arc;

use opsfloor_core::card::{Board, Card, CardCall, CardFacts, CardNumber, Signature};

use super::{
    log,
    made_up::{AGENT, PERSON, World, at},
    watched::{A, B, Watched, two_boards},
};

fn call(link: &str) -> String {
    format!("Needs Terry: Pick a name.\nSigned: {link}")
}

#[tokio::test]
async fn a_card_that_calls_is_told_whole() {
    let mut world = World::default();
    world.add_board("One"); // Second 1
    world.add_card("One", "<b>First</b>", "doing");
    world.comment("One", 1, AGENT, &format!("Signed: {A}")); // Second 3
    world.comment("One", 1, AGENT, &call(B));
    world.move_card("One", 1, "any-name"); // Second 5
    let mut watched = Watched::start(world).await;
    let base = watched.localswim.credential().base().to_owned();
    let expected = CardFacts {
        card: Card {
            board: Board {
                id: "id-of-One".to_owned(),
                name: "One".to_owned(),
            },
            number: CardNumber::new(1),
            title: "<b>First</b>".to_owned(),
            url: format!("{base}/board/id-of-One"),
        },
        worked_on: vec![Signature {
            link: A.to_owned(),
            at: at(3),
        }],
        call: Some(CardCall {
            what: Some("Pick a name.".to_owned()),
            signed: Some(B.to_owned()),
            since: at(5),
        }),
    };
    assert_eq!(watched.cards().await, [expected]);
}

#[tokio::test]
async fn a_card_that_comes_and_goes_is_told_each_time() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| world.move_card("Two", 1, "any-name"));
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
        ])
        .await;
    localswim.change(|world| world.comment("Two", 1, AGENT, &call(B)));
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, b-2 calls: Pick a name.",
        ])
        .await;
    localswim.change(|world| world.move_card("Two", 1, "doing"));
    watched.until(&["One #0001, work of a-1"]).await;
    // The old call is answered, and does not come back with the card.
    localswim.change(|world| world.move_card("Two", 1, "any-name"));
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
        ])
        .await;
}

#[tokio::test]
async fn an_archived_card_and_a_completed_one_are_over() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| world.move_card("One", 1, "review"));
    localswim.change(|world| world.move_card("Two", 1, "any-name"));
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
        ])
        .await;
    localswim.change(|world| world.archive("Two", 1));
    watched.until(&["One #0001, work of a-1"]).await;
    localswim.change(|world| world.move_card("One", 1, "done"));
    watched.until(&[]).await;
}

#[tokio::test]
async fn what_a_person_writes_neither_signs_nor_calls() {
    let mut world = two_boards();
    world.comment("One", 1, PERSON, &call(B));
    world.comment("One", 1, PERSON, &format!("Signed: {B}"));
    world.move_card("One", 1, "any-name");
    let mut watched = Watched::start(world).await;
    watched
        .until(&["One #0001, work of a-1, nobody calls: its title"])
        .await;
}

#[tokio::test]
async fn a_board_that_is_closed_calls_nobody_and_is_no_trouble() {
    let mut world = two_boards();
    world.move_card("Two", 1, "any-name");
    let mut watched = Watched::start(world).await;
    let both = [
        "One #0001, work of a-1",
        "Two #0001, nobody calls: its title",
    ];
    watched.until(&both).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| world.board("Two").availability = "closed");
    watched.until(&["One #0001, work of a-1"]).await;
    localswim.change(|world| world.board("Two").availability = "open");
    watched.until(&both).await;
}

#[tokio::test]
async fn a_new_board_and_a_new_lane_are_seen() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| {
        world.add_board("Three");
        world.add_card("Three", "New", "any-name");
        world.add_lane("One", "another", "needs_input");
        world.move_card("One", 1, "another");
    });
    watched
        .until(&[
            "One #0001, work of a-1, nobody calls: its title",
            "Three #0001, nobody calls: its title",
        ])
        .await;
}

/// Such a change touches no card.
#[tokio::test]
async fn a_new_name_of_a_board_is_told() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    watched
        .localswim
        .change(|world| world.rename_board("One", "Uno"));
    watched.until(&["Uno #0001, work of a-1"]).await;
}

#[tokio::test]
async fn a_new_title_is_told() {
    let mut watched = Watched::start(two_boards()).await;
    assert_eq!(watched.cards().await[0].card.title, "First");
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| world.rename_card("One", 1, "Renamed"));
    assert_eq!(watched.cards().await[0].card.title, "Renamed");
}

#[tokio::test]
async fn a_comment_without_an_entry_names_nobody() {
    let mut world = two_boards();
    let missing = world.comment("One", 1, AGENT, &call(B));
    world.move_card("One", 1, "any-name");
    world.move_card("Two", 1, "any-name");
    world.without_entry.push(missing);
    let mut watched = Watched::start(world).await;
    watched
        .until(&[
            "One #0001, nobody calls: its title",
            "Two #0001, nobody calls: its title",
        ])
        .await;
}

#[tokio::test]
async fn the_revision_says_the_order_and_not_the_place_in_the_answer() {
    let mut world = two_boards();
    world.is_history_backwards = true;
    world.comment("One", 1, AGENT, &call(B));
    world.move_card("One", 1, "any-name");
    world.move_card("One", 1, "doing");
    world.move_card("One", 1, "any-name");
    let mut watched = Watched::start(world).await;
    watched
        .until(&["One #0001, work of a-1, nobody calls: its title"])
        .await;
}

#[tokio::test]
async fn a_closed_board_with_an_error_gets_one_line_in_the_log() {
    let mut world = two_boards();
    world.board("Two").availability = "closed";
    world.board("Two").error_code = Some("made_up");
    let mut watched = Watched::start(world).await;
    watched.until(&["One #0001, work of a-1"]).await;
    watched.asks("boards?", 3).await;
    let line = "names an error for a board that is closed";
    assert_eq!(log::said().matches(line).count(), 1);
}
