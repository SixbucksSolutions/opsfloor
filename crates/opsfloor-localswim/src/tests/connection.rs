//! localswim goes and comes back, and what nobody may see.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::StatusCode;
use opsfloor_core::{
    floor::{Floor, Now},
    light::LightState,
    source::{Report, Reporter, SILENT_AFTER, Source as _, SourceReport, reports},
};
use tokio::time::timeout;

use super::{
    log,
    made_up::MadeUp,
    watched::{Watched, shown, two_boards},
};
use crate::{Localswim, NoCredential};

#[tokio::test]
async fn a_cold_start_with_another_port_and_token_is_followed() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    let before = localswim.credential();
    localswim.start_again("Made-up_token_2").await;
    let after = localswim.credential();
    assert_ne!(before.base(), after.base());
    assert_ne!(before.token(), after.token());
    // It says everything again, though nothing changed: the link of each board is another one now.
    let cards = watched.cards().await;
    assert!(cards[0].card.url.starts_with(after.base()));
}

#[tokio::test]
async fn a_localswim_that_is_gone_makes_the_light_stale() {
    let info = Localswim::new().info();
    let mut floor = Floor::new();
    floor.add_source(info.clone(), Now::read());
    let mut world = two_boards();
    world.move_card("Two", 1, "any-name");
    let mut watched = Watched::start(world).await;
    let hear = async |watched: &mut Watched, floor: &mut Floor| {
        let report = SourceReport {
            source: info.id.clone(),
            report: Report::Cards(watched.cards().await),
        };
        floor.take(report, Now::read()).unwrap();
        floor.light()
    };
    let before = hear(&mut watched, &mut floor).await;
    assert_eq!((before.state, before.calls.len()), (LightState::On, 1));

    let localswim = Arc::clone(&watched.localswim);
    localswim.stop();
    watched.is_silent("credential").await;
    let mut later = Now::read();
    later.instant += SILENT_AFTER;
    floor.notice_silence(later);
    let gone = floor.light();
    assert_eq!((gone.state, gone.calls.len()), (LightState::Unknown, 0));
    assert!(
        gone.gaps
            .iter()
            .any(|gap| gap.name.as_deref() == Some("localswim"))
    );

    localswim.start_again("Made-up_token_2").await;
    let after = hear(&mut watched, &mut floor).await;
    assert_eq!(after.state, LightState::On);
    assert_eq!(after.calls[0].began_at, before.calls[0].began_at);
}

#[tokio::test]
async fn it_sends_a_heartbeat_for_each_of_localswim() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    for _ in 0..3 {
        assert_eq!(watched.next().await, Report::Heartbeat);
    }
}

#[tokio::test]
async fn without_a_credential_it_waits() {
    let localswim = MadeUp::start(two_boards()).await;
    let asked = Arc::new(Mutex::new(0));
    let (counts, named) = (Arc::clone(&asked), Arc::clone(&localswim));
    let source = Localswim::with_credentials(move || {
        let mut asked = counts.lock().unwrap();
        *asked += 1;
        if *asked < 3 {
            Err(NoCredential::Address)
        } else {
            Ok(named.credential())
        }
    });
    let (sender, mut incoming) = reports();
    let running = Box::new(source).run(Reporter::new(Localswim::new().info().id, sender));
    let task = tokio::spawn(running);
    let first = timeout(Duration::from_secs(30), incoming.recv()).await;
    let Report::Cards(cards) = first.unwrap().unwrap().report else {
        panic!("It does not begin with the cards");
    };
    assert_eq!((cards.len(), *asked.lock().unwrap()), (1, 3));
    // Nobody reads anymore, so it ends.
    drop(incoming);
    let ended = timeout(Duration::from_secs(30), task).await;
    ended.unwrap().unwrap().unwrap();
}

#[tokio::test]
async fn the_log_says_why_once_and_when_it_is_over() {
    let mut watched = Watched::start(two_boards()).await;
    watched.until(&["One #0001, work of a-1"]).await;
    let localswim = Arc::clone(&watched.localswim);
    let quotes_a_card = r#"{"boards": "First"}"#;
    localswim.world().broken = Some(("boards?", StatusCode::OK, quotes_a_card));
    watched.is_silent("boards?").await;
    localswim.world().broken = None;
    watched.next().await;

    let said = log::said();
    let why =
        "localswim's answer for the list of boards has a form that this program does not know";
    assert_eq!(said.matches(why).count(), 1, "{said}");
    let over = "The cards of localswim can be seen again";
    assert_eq!(said.matches(over).count(), 1, "{said}");
    assert_eq!(shown(&said), None);
}

/// [`Watched`] looks at this after each test. So here it is shown that it finds something.
#[test]
fn a_token_and_a_card_in_the_log_are_found() {
    log::keep();
    assert_eq!(shown("Nothing"), None);
    for private in [
        "Made-up_token_7",
        "The title is First",
        "Signed: claude://x",
    ] {
        tracing::trace!(private);
        assert!(shown(&log::said()).is_some(), "{private}");
    }
}
