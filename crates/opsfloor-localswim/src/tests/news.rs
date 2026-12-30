//! What it asks for after a change, and that no change is lost.

use std::sync::Arc;

use axum::http::StatusCode;

use super::{
    log,
    made_up::{AGENT, World},
    watched::{A, B, Watched, two_boards, words},
};

#[tokio::test]
async fn one_change_leads_to_few_requests() {
    let mut world = two_boards();
    for _ in 0..20 {
        world.add_card("One", "Another", "doing");
        world.add_card("Two", "Another", "doing");
    }
    let mut watched = Watched::start(world).await;
    watched.until(&["One #0001, work of a-1"]).await;
    // Until everything from the start is over.
    watched.asks("boards?", 3).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.asked();
    localswim.change(|world| world.move_card("Two", 7, "any-name"));
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0007, nobody calls: its title",
        ])
        .await;
    let asked = localswim.asked();
    let others: Vec<_> = asked
        .iter()
        .filter(|address| !address.starts_with("boards?"))
        .map(|address| address.split('&').next().unwrap())
        .collect();
    assert_eq!(
        others,
        [
            // What was written on that board, that one card, and its history
            "activities?board_id=id-of-Two",
            "cards/card-7-of-Two",
            "activities?board_id=id-of-Two",
        ]
    );
}

#[tokio::test]
async fn many_changes_at_once_are_all_seen() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.asked();
    for number in 0..100 {
        localswim.change(|world| {
            world.move_card("Two", 1, if number % 2 == 0 { "any-name" } else { "doing" });
            world.comment("One", 2, AGENT, &format!("Signed: {A}{number}"));
        });
    }
    watched
        .until(&["One #0001, work of a-1", "One #0002, work of a-199"])
        .await;
    let looks = localswim
        .asked()
        .iter()
        .filter(|address| address.starts_with("boards?"))
        .count();
    assert!(looks < 50, "{looks}");
}

#[tokio::test]
async fn a_change_during_a_look_is_seen() {
    for at in [
        "boards?",
        "view=monitor",
        "cards/",
        "comments?",
        "view=full",
    ] {
        let mut watched = Watched::start_without_heartbeats(two_boards()).await;
        watched.until(&["One #0001, work of a-1"]).await;
        let localswim = Arc::clone(&watched.localswim);
        localswim.change(|world| {
            world.comment(
                "One",
                1,
                AGENT,
                &format!("Needs Terry: Pick a name.\nSigned: {A}"),
            );
            world.move_card("One", 1, "any-name");
            // Terry answers, and another agent calls, before the look is done.
            let write = |world: &mut World| {
                world.move_card("One", 1, "doing");
                world.comment("One", 1, AGENT, &format!("Needs Terry: Come.\nSigned: {B}"));
                world.move_card("One", 1, "any-name");
            };
            world.in_between = Some((at, Box::new(write)));
        });
        watched
            .until(&["One #0001, work of a-1, b-2 calls: Come."])
            .await;
    }
}

/// localswim refuses the cursor of a list that has changed since its first page.
#[tokio::test]
async fn a_list_that_changes_between_its_pages_is_read_again() {
    for at in ["comments?", "view=full", "view=monitor"] {
        let mut world = two_boards();
        for _ in 0..10 {
            world.comment("One", 1, AGENT, "Free text");
        }
        let mut watched = Watched::start(world).await;
        watched.until(&["One #0001, work of a-1"]).await;
        let localswim = Arc::clone(&watched.localswim);
        localswim.change(|world| {
            for _ in 0..10 {
                world.comment("One", 1, AGENT, "Free text");
            }
            world.comment("One", 1, AGENT, &format!("Signed: {B}"));
            let write = |world: &mut World| {
                world.move_card("One", 1, "any-name");
            };
            world.in_between = Some((at, Box::new(write)));
        });
        watched
            .until(&["One #0001, work of b-2, nobody calls: its title"])
            .await;
        // That is no outage.
        assert!(!log::said().contains("cannot be seen"), "{at}");
    }
}

#[tokio::test]
async fn a_card_that_moves_while_it_is_read_is_never_told_wrong() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| {
        world.move_card("One", 1, "any-name");
        let leaves = |world: &mut World| world.move_card("One", 1, "doing");
        world.in_between = Some(("cards/", Box::new(leaves)));
    });
    // The first of these can have begun before the change, and the last one is over then.
    watched.asks("boards?", 4).await;
    assert!(localswim.world().in_between.is_none());
    assert_eq!(watched.unread(), Vec::<Vec<String>>::new());
}

/// Here the activity says nothing of the other board's first card. So the look has to notice that something is missing.
#[tokio::test]
async fn a_gap_in_the_activity_leads_to_the_whole_board() {
    let mut world = two_boards();
    world.add_card("Two", "Another", "backlog");
    let mut watched = Watched::start(world).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| {
        world.without_entry.push("card-1-of-Two".to_owned());
        world.move_card("Two", 1, "any-name");
        world.move_card("Two", 2, "any-name");
    });
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
            "Two #0002, nobody calls: its title",
        ])
        .await;
}

#[tokio::test]
async fn what_changed_while_the_events_were_cut_is_seen() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.stop();
    // Nobody is told of these.
    localswim.world().move_card("One", 1, "done");
    localswim.world().move_card("Two", 1, "any-name");
    localswim.start_again("Made-up_token_2").await;
    watched.until(&["Two #0001, nobody calls: its title"]).await;
}

/// Nothing follows the entry that is missing, so only the list of boards tells that there is one. Without heartbeats, no later look
/// would put it right.
#[tokio::test]
async fn a_missing_last_entry_leads_to_the_whole_board() {
    let mut world = two_boards();
    world.add_card("Two", "Another", "backlog");
    let mut watched = Watched::start_without_heartbeats(world).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| {
        world.without_entry.push("card-2-of-Two".to_owned());
        world.move_card("Two", 1, "any-name");
        world.move_card("Two", 2, "any-name");
    });
    // Its first word after the change has both.
    assert_eq!(
        words(&watched.cards().await),
        [
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
            "Two #0002, nobody calls: its title",
        ]
    );
}

#[tokio::test]
async fn many_cards_at_once_are_read_with_their_board() {
    for (number, is_whole) in [(32, false), (33, true)] {
        let mut world = two_boards();
        for _ in 0..number {
            world.add_card("Two", "Another", "backlog");
        }
        let mut watched = Watched::start(world).await;
        watched.until(&["One #0001, work of a-1"]).await;
        let localswim = Arc::clone(&watched.localswim);
        localswim.asked();
        localswim.change(|world| {
            for card in 2..=number {
                world.rename_card("Two", card, "Renamed");
            }
            world.move_card("Two", number + 1, "any-name");
        });
        watched.cards().await;
        let asked = localswim.asked();
        let has = |start: &str| asked.iter().any(|address| address.starts_with(start));
        assert_eq!(has("boards/id-of-Two"), is_whole, "{number}");
        assert_eq!(has("cards/"), !is_whole, "{number}");
    }
}

/// The activity still names it, and localswim answers 404 for it.
#[tokio::test]
async fn a_card_that_is_not_there_anymore_is_over() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    watched.localswim.change(|world| {
        world.move_card("One", 1, "any-name");
        world.broken = Some(("cards/", StatusCode::NOT_FOUND, ""));
    });
    watched.until(&[]).await;
}
