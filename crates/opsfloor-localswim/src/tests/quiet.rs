//! When it cannot know, it says nothing. When it can again, it says everything.

use std::sync::Arc;

use axum::http::StatusCode;

use super::watched::{Watched, two_boards};

/// Breaks the answer for this address, and shows that it falls silent, and what it says when it is right again.
async fn is_silent_while(address: &'static str, status: StatusCode, body: &'static str) {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| {
        world.broken = Some((address, status, body));
        world.move_card("One", 1, "any-name");
        world.move_card("Two", 1, "any-name");
    });
    if address == "events" {
        // The connection that is there goes on, so it takes a new one.
        localswim.start_again("Made-up_token_2").await;
    }
    // With a token that is refused, it asks for another one.
    let retried = if status == StatusCode::UNAUTHORIZED {
        "credential"
    } else {
        address
    };
    watched.is_silent(retried).await;
    localswim.world().broken = None;
    watched
        .until(&[
            "One #0001, work of a-1, nobody calls: its title",
            "Two #0001, nobody calls: its title",
        ])
        .await;
}

#[tokio::test]
async fn the_token_is_refused() {
    is_silent_while("events", StatusCode::UNAUTHORIZED, "").await;
    is_silent_while("boards?", StatusCode::UNAUTHORIZED, "").await;
}

#[tokio::test]
async fn the_list_of_boards_cannot_be_read() {
    is_silent_while("boards?", StatusCode::INTERNAL_SERVER_ERROR, "").await;
    is_silent_while("boards?", StatusCode::NOT_FOUND, "").await;
}

/// The other board, whose card was moved too, is not told of either.
#[tokio::test]
async fn one_of_two_boards_cannot_be_read() {
    is_silent_while(
        "activities?board_id=id-of-One",
        StatusCode::SERVICE_UNAVAILABLE,
        "",
    )
    .await;
}

#[tokio::test]
async fn an_answer_has_a_form_that_it_does_not_know() {
    for body in [
        "",
        "[]",
        "<html>",
        r#"{"boards": [{"id": "id-of-One", "name": "One", "availability": "open"}], "next_cursor": null}"#,
        r#"{"boards": [], "next_cursor": "always the same"}"#,
        r#"{"cards": []}"#,
    ] {
        is_silent_while("boards?", StatusCode::OK, body).await;
    }
    is_silent_while("cards/", StatusCode::OK, "{}").await;
}

#[tokio::test]
async fn localswim_cannot_open_a_board() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    localswim.change(|world| world.board("Two").availability = "unavailable");
    watched.is_silent("boards?").await;
    localswim.change(|world| {
        world.board("Two").availability = "open";
        world.move_card("Two", 1, "any-name");
    });
    watched
        .until(&[
            "One #0001, work of a-1",
            "Two #0001, nobody calls: its title",
        ])
        .await;
}

/// A new connection sees all boards once, and MUST NOT look like a sign of life when the events stay dead.
#[tokio::test]
async fn the_events_have_no_heartbeat() {
    let mut world = two_boards();
    world.is_mute = true;
    let mut watched = Watched::start(world).await;
    watched.is_silent("events").await;
    watched.localswim.world().is_mute = false;
    watched.until(&["One #0001, work of a-1"]).await;
}

#[tokio::test]
async fn the_events_end_again_and_again() {
    let mut world = two_boards();
    world.ends_early = true;
    let mut watched = Watched::start(world).await;
    watched.is_silent("events").await;
    watched.localswim.world().ends_early = false;
    watched.until(&["One #0001, work of a-1"]).await;
}

#[tokio::test]
async fn the_events_are_something_else() {
    is_silent_while("events", StatusCode::OK, "<html>").await;
}
