//! Over a real connection, on the real clock, started as the program starts it.

use std::{
    collections::BTreeSet,
    iter::repeat_with,
    net::Ipv4Addr,
    thread,
    time::{Duration, Instant},
};

use futures::future::join_all;
use opsfloor_core::{
    agent::{AgentId, Status},
    event::Event,
    fake::{Step, laptop},
    source::{Report, Reporter, Running, Source, SourceInfo},
};
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};

use super::{changed, chat, directed, number, page::Page, snapshot, titled};
use crate::{driver::BACKLOG, start};

/// Starts the API on a free port, and gives its address.
async fn serve(sources: Vec<Box<dyn Source>>) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, start(sources)).await });
    format!("http://{address}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_reaches_every_client_within_a_second() {
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![titled("0")]));
    let mut pages = join_all(repeat_with(|| Page::connect(&address)).take(10)).await;
    for page in &mut pages {
        page.until(|page| page.status("chat").is_some()).await;
    }

    let told = Instant::now();
    director.tell(changed(titled("1")));
    let heard = join_all(pages.iter_mut().map(Page::next_change)).await;

    let took = told.elapsed();
    assert!(took < Duration::from_secs(1), "It took {took:?}");
    assert!(heard.iter().all(|event| number(event) == 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_comes_back_is_right_again() {
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![titled("0")]));
    let mut page = Page::connect(&address).await;
    page.until(|page| page.status("chat").is_some()).await;
    let mut witness = Page::connect(&address).await;

    drop(page);
    let mut visitor = titled("7");
    visitor.key.lab_id = "visitor".to_owned();
    director.tell(changed(visitor));
    director.tell(Step::Say(Report::Gone(chat())));
    witness
        .until(|page| page.status("visitor").is_some() && page.status("chat").is_none())
        .await;

    let mut page = Page::connect(&address).await;
    let first = page.next().await.unwrap();
    assert!(matches!(first, Event::Snapshot { .. }));
    assert_eq!(number(&first), 7);
    // No event tells of a new `seen_at` alone, so the witness may have an older one.
    for agent in page.agents.values_mut() {
        agent.seen_at = witness.agents[&agent.id].seen_at;
    }
    assert_eq!(page.agents, witness.agents);
    assert_eq!(page.sites.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_connects_among_changes_misses_none_and_gets_none_twice() {
    // Fewer than the queue holds, so that nobody can lose its place, and a gap would be a gap.
    const CHANGES: usize = 1000;
    const { assert!(CHANGES < BACKLOG) };
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![titled("0")]));
    let mut first = Page::connect(&address).await;
    first.until(|page| page.status("chat").is_some()).await;

    for change in 1..=CHANGES {
        director.tell(changed(titled(&change.to_string())));
        if change % 10 == 0 {
            director.tell(Step::Wait(Duration::from_millis(3)));
        }
    }
    let clients = join_all((0..100).map(|client| {
        let address = &address;
        async move {
            sleep(Duration::from_millis(3 * client)).await;
            let mut page = Page::connect(address).await;
            let everything = page.next().await.unwrap();
            assert!(matches!(everything, Event::Snapshot { .. }));
            let begin = number(&everything);
            for expected in begin + 1..=CHANGES {
                let event = page.next_change().await;
                assert!(matches!(event, Event::Agent { .. }));
                assert_eq!(number(&event), expected);
            }
            begin
        }
    }));
    // A change that is lost at the end never comes.
    let begins = timeout(Duration::from_secs(30), clients).await.unwrap();

    // Else the clients came before or after the changes, and this test showed nothing.
    let among: BTreeSet<usize> = begins
        .into_iter()
        .filter(|begin| (1..CHANGES).contains(begin))
        .collect();
    assert!(among.len() > 20, "Only {} came among them", among.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_does_not_read_holds_up_nobody() {
    // 80 MB in all, far more than a connection takes in by itself.
    const ROUNDS: usize = 40;
    const IN_A_ROUND: usize = 500;
    let long = |number: usize| titled(&format!("{number:<4096}"));
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![long(0)]));
    let mut quick = Page::connect(&address).await;
    quick.until(|page| page.status("chat").is_some()).await;
    let mut slow = Page::connect(&address).await;

    for round in 0..ROUNDS {
        for change in 1..=IN_A_ROUND {
            director.tell(changed(long(round * IN_A_ROUND + change)));
        }
        for change in 1..=IN_A_ROUND {
            let event = timeout(Duration::from_secs(10), quick.next_change()).await;
            assert_eq!(number(&event.unwrap()), round * IN_A_ROUND + change);
        }
    }

    let mut got = 0;
    let mut last = 0;
    while last < ROUNDS * IN_A_ROUND {
        let event = slow.next_change().await;
        let next = number(&event);
        assert!(got == 0 || next > last, "It went back");
        last = next;
        got += 1;
    }
    assert!(got < ROUNDS * IN_A_ROUND / 2, "It got {got} events");
}

/// Reports one chat when all is quiet, and then holds on to its thread for a while, as a source does that reads a slow disk.
///
/// All has to be quiet, since Tokio can lose only a loop that sleeps: the report wakes it on the thread that the source then keeps.
struct Hangs {
    how_long: Duration,
}

const QUIET: Duration = Duration::from_millis(500);

impl Source for Hangs {
    fn info(&self) -> SourceInfo {
        SourceInfo::new("hangs", laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            sleep(QUIET).await;
            reporter
                .send(Report::Snapshot(vec![titled("0")]))
                .await
                .unwrap();
            thread::sleep(self.how_long);
            reporter.closed().await;
            Ok(())
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_source_that_hangs_does_not_hold_up_the_loop() {
    let hangs = Hangs {
        how_long: Duration::from_secs(4),
    };
    let began = Instant::now();
    let address = serve(vec![Box::new(hangs)]).await;
    let mut page = Page::connect(&address).await;
    page.until(|page| page.status("chat") == Some(Status::Working))
        .await;
    let took = began.elapsed();
    assert!(took < QUIET + Duration::from_secs(1), "It took {took:?}");
    assert!(page.agents.contains_key(&AgentId::of(&chat())));
}
