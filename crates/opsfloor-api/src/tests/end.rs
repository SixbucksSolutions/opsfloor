//! How it ends, on the real clock and started as the program starts it.

use std::{
    net::Ipv4Addr,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use opsfloor_core::{
    fake::laptop,
    source::{Report, Reporter, Running, Source, SourceInfo},
};
use tokio::{
    net::TcpListener,
    runtime::{Builder, Runtime},
};

use super::page::Page;
use crate::{Ending, StillRuns, start};

/// Longer than any test here waits.
const FOR_EVER: Duration = Duration::from_mins(5);

/// Says when it was told that nobody reads its reports. Then it ends, or hangs.
struct Told {
    what: &'static str,
    hangs: bool,
    told: mpsc::Sender<&'static str>,
}

impl Source for Told {
    fn info(&self) -> SourceInfo {
        SourceInfo::new(self.what, laptop())
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            reporter.send(Report::Snapshot(Vec::new())).await?;
            reporter.closed().await;
            self.told.send(self.what)?;
            if self.hangs {
                thread::sleep(FOR_EVER);
            }
            Ok(())
        })
    }
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

/// Starts the API with these sources, and gives a page that stays open.
fn with_an_open_page(program: &Runtime, sources: Vec<Box<dyn Source>>) -> (Page, Ending) {
    program.block_on(async {
        let (router, ending) = start(sources);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        let mut page = Page::connect(&address).await;
        // From then on, each source waits to be told that it is over.
        page.until(|page| page.sites.values().any(|site| site.reporting))
            .await;
        (page, ending)
    })
}

#[test]
fn a_source_that_hangs_does_not_hold_up_the_end() {
    let (told, heard) = mpsc::channel();
    let source = |what, hangs| -> Box<dyn Source> {
        Box::new(Told {
            what,
            hangs,
            told: told.clone(),
        })
    };
    let sources = vec![source("hangs", true), source("ends", false)];
    // The sources alone have it now, so the test does not wait for one that is gone.
    drop(told);
    let program = runtime();
    let (_page, ending) = with_an_open_page(&program, sources);

    let began = Instant::now();
    program.shutdown_background();
    ending.wait(FOR_EVER).unwrap();

    let took = began.elapsed();
    assert!(took < Duration::from_secs(3), "It took {took:?}");
    let mut both = [heard.recv().unwrap(), heard.recv().unwrap()];
    both.sort_unstable();
    assert_eq!(both, ["ends", "hangs"]);
}

#[test]
fn sources_that_end_are_not_waited_for_any_longer() {
    let (told, _heard) = mpsc::channel();
    let source = Told {
        what: "ends",
        hangs: false,
        told,
    };
    let program = runtime();
    let (_page, ending) = with_an_open_page(&program, vec![Box::new(source)]);
    let began = Instant::now();
    program.shutdown_background();
    ending.wait(FOR_EVER).unwrap();
    let took = began.elapsed();
    assert!(took < Duration::from_millis(900), "It took {took:?}");
}

#[test]
fn whoever_waits_too_early_is_told_so() {
    let (router, ending) = start(Vec::new());
    assert_eq!(ending.wait(Duration::from_millis(100)), Err(StillRuns));
    drop(router);
}
