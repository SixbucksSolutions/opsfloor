//! Over a real connection, on the real clock, started as the program starts it.

use std::{
    collections::BTreeSet,
    io::{Read as _, Write as _},
    iter::repeat_with,
    net::{Ipv4Addr, TcpStream},
    thread,
    time::{Duration, Instant},
};

use futures::future::join_all;
use opsfloor_core::{
    agent::Status,
    description::AGENTS,
    event::Event,
    fake::{Step, laptop},
    source::{Report, Reporter, Running, Source, SourceInfo},
};
use tokio::{
    net::TcpListener,
    runtime::Builder,
    sync::oneshot,
    time::{sleep, timeout},
};

use super::{changed, chat, directed, number, page::Page, snapshot, titled};
use crate::{driver::BACKLOG, start};

/// Starts the API on a free port, and gives its address.
async fn serve(sources: Vec<Box<dyn Source>>) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, start(sources).0).await });
    format!("http://{address}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_reaches_every_client_within_a_second() {
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![titled("0")]));
    let mut pages = join_all(repeat_with(|| Page::connect(&address)).take(10)).await;
    for page in &mut pages {
        page.until(Page::has_the_chat).await;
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
    page.until(Page::has_the_chat).await;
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
    const IN_A_ROUND: usize = 40;
    const { assert!(CHANGES < BACKLOG) };
    let (source, director) = directed("sessions");
    let address = serve(vec![source]).await;
    director.tell(snapshot(vec![titled("0")]));
    let mut first = Page::connect(&address).await;
    first.until(Page::has_the_chat).await;

    // One client comes in each round of changes. So it does not matter how fast a computer is: no client finds that all of them have come already.
    let mut clients = Vec::new();
    for round in 0..CHANGES / IN_A_ROUND {
        let address = address.clone();
        let (tell_begin, has_begun) = oneshot::channel();
        clients.push(tokio::spawn(async move {
            let mut page = Page::connect(&address).await;
            let everything = page.next().await.unwrap();
            assert!(matches!(everything, Event::Snapshot { .. }));
            let begin = number(&everything);
            tell_begin.send(()).unwrap();
            for expected in begin + 1..=CHANGES {
                let event = page.next_change().await;
                assert!(matches!(event, Event::Agent { .. }));
                assert_eq!(number(&event), expected);
            }
            begin
        }));
        for change in 1..=IN_A_ROUND {
            let change = round * IN_A_ROUND + change;
            director.tell(changed(titled(&change.to_string())));
            if has_begun.is_empty() {
                sleep(Duration::from_millis(1)).await;
            }
        }
        has_begun.await.unwrap();
    }
    let begins = join_all(clients).await.into_iter().map(Result::unwrap);

    // Else the clients came between the rounds, and this test showed nothing.
    let among: BTreeSet<usize> = begins
        .filter(|begin| (1..CHANGES).contains(begin) && begin % IN_A_ROUND != 0)
        .collect();
    assert!(among.len() > 5, "Only {} came among them", among.len());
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
    quick.until(Page::has_the_chat).await;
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
/// All has to be quiet, since that is when it can do most harm. On a runtime that it shares, its thread is then the one that watches
/// the timers and the network for all, and the loop that its report wakes waits for that thread too.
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
async fn a_source_that_hangs_harms_only_itself() {
    let hangs = Hangs {
        how_long: Duration::from_secs(4),
    };
    let began = Instant::now();
    let (other, director) = directed("sessions");
    let address = serve(vec![Box::new(hangs), other]).await;
    let mut page = Page::connect(&address).await;
    page.until(|page| page.status("chat") == Some(Status::Working))
        .await;
    let took = began.elapsed();
    assert!(took < QUIET + Duration::from_secs(1), "It took {took:?}");

    // It still hangs, and the other source goes on.
    let mut visitor = titled("1");
    visitor.key.lab_id = "visitor".to_owned();
    director.tell(snapshot(Vec::new()));
    director.tell(Step::Wait(Duration::from_millis(100)));
    director.tell(changed(visitor));
    page.until(|page| page.status("visitor").is_some()).await;
    let took = began.elapsed();
    assert!(took < QUIET + Duration::from_secs(2), "It took {took:?}");
}

/// What a client gets that connects just now. It fails when no answer comes within 2 seconds.
fn answer_to_a_newcomer(address: &str) -> String {
    let mut client = TcpStream::connect(address.strip_prefix("http://").unwrap()).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let request = format!("GET {AGENTS} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n");
    client.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    answer
}

/// The whole program is quiet, and only the source wakes. The client is outside of the runtime, since that is what could be stuck.
#[test]
fn a_source_that_hangs_at_night_does_not_lock_out_who_comes_later() {
    for threads in [1, 2, 8] {
        let program = Builder::new_multi_thread()
            .worker_threads(threads)
            .enable_all()
            .build()
            .unwrap();
        let hangs = Hangs {
            how_long: Duration::from_secs(20),
        };
        let address = program.block_on(program.spawn(serve(vec![Box::new(hangs)])));
        let address = address.unwrap();
        thread::sleep(2 * QUIET);

        // Each answer has to come, also when a slow computer has not woken the source yet.
        let began = Instant::now();
        while !answer_to_a_newcomer(&address).contains(r#""lab_id":"chat""#) {
            let took = began.elapsed();
            assert!(took < Duration::from_secs(10), "No agent after {took:?}");
            thread::sleep(Duration::from_millis(100));
        }
        program.shutdown_background();
    }
}
