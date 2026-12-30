//! The source's own loop, with shorter waits.

use std::{
    fs, io,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use opsfloor_core::{
    fake::laptop,
    source::{SourceReport, reports},
};
use serde_json::json;
use tokio::{
    sync::mpsc::{Receiver, error::TryRecvError},
    time::timeout,
};

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);

fn status(root: &Path, title: &str) {
    let folder = root.join("sessions");
    fs::create_dir_all(&folder).unwrap();
    let text =
        json!({"pid": 7, "sessionId": "chat", "name": title, "status": "busy", "startedAt": 1});
    fs::write(folder.join("7.json"), text.to_string()).unwrap();
}

async fn next(incoming: &mut Receiver<SourceReport>) -> Report {
    let report = timeout(PATIENCE, incoming.recv()).await.unwrap();
    report.unwrap().report
}

#[tokio::test]
async fn a_killed_session_is_found_while_there_is_other_news_all_the_time() {
    let root = tempfile::tempdir().unwrap();
    status(root.path(), "0");
    let runs = Arc::new(AtomicBool::new(true));
    let still = Arc::clone(&runs);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let mut source = ClaudeDetails::new(root.path().to_owned(), laptop()).with_running(Arc::new(
        move |_programs| {
            count.fetch_add(1, Ordering::Relaxed);
            Some(BTreeSet::from_iter(
                still.load(Ordering::Relaxed).then_some(7),
            ))
        },
    ));
    source.tick = Duration::from_millis(500);
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    tokio::spawn(Box::new(source).run(reporter));
    assert!(matches!(next(&mut incoming).await, Report::Snapshot(all) if all.len() == 1));

    // News of a subagent's file comes far more often than the clock, and asks for no look at the programs
    let folder = root.path().join("projects/-work/chat/subagents");
    fs::create_dir_all(&folder).unwrap();
    fs::write(root.path().join("projects/-work/chat.jsonl"), "").unwrap();
    fs::write(folder.join("agent-a1.meta.json"), "{}").unwrap();
    while !matches!(next(&mut incoming).await, Report::Changed(facts) if facts.kind.session().is_some())
    {
    }
    let news = tokio::spawn(async move {
        loop {
            fs::write(folder.join("agent-a1.jsonl"), "{}\n").unwrap();
            sleep(Duration::from_millis(20)).await;
        }
    });
    sleep(Duration::from_millis(200)).await;
    runs.store(false, Ordering::Relaxed);
    let session = opsfloor_claude::session("chat");
    while next(&mut incoming).await != Report::Gone(session.clone()) {}
    news.abort();
    assert!(asked.load(Ordering::Relaxed) > 1);
}

#[tokio::test]
async fn while_the_system_refuses_to_watch_it_says_nothing_and_asks_again() {
    let root = tempfile::tempdir().unwrap();
    status(root.path(), "Lamp");
    let mut source = ClaudeDetails::new(root.path().to_owned(), laptop())
        .with_running(Arc::new(|_programs| Some(BTreeSet::from([7]))));
    source.tick = Duration::from_millis(10);
    source.ask_again = Duration::from_millis(50);
    let refuses = Arc::new(AtomicBool::new(true));
    let refused = Arc::clone(&refuses);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let watches = Watches::by(Box::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
        if refused.load(Ordering::Relaxed) {
            // What Linux says when all instances are taken
            return Err(notify::Error::io(io::Error::from_raw_os_error(24)));
        }
        Ok(Box::new(notify::NullWatcher))
    }));
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(source.watch(reporter, Arc::default(), watches));
    timeout(PATIENCE, async {
        while asked.load(Ordering::Relaxed) < 4 {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(incoming.try_recv().unwrap_err(), TryRecvError::Empty);
    assert!(!running.is_finished());

    refuses.store(false, Ordering::Relaxed);
    assert!(matches!(next(&mut incoming).await, Report::Snapshot(all) if all.len() == 1));
    assert_eq!(next(&mut incoming).await, Report::Heartbeat);
}

#[tokio::test]
async fn it_ends_when_nobody_listens_while_the_system_refuses() {
    let root = tempfile::tempdir().unwrap();
    let source = ClaudeDetails::new(root.path().to_owned(), laptop());
    let watches = Watches::by(Box::new(|| {
        Err(notify::Error::io(io::Error::from_raw_os_error(24)))
    }));
    let (sender, incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(source.watch(reporter, Arc::default(), watches));
    drop(incoming);
    timeout(PATIENCE, running).await.unwrap().unwrap().unwrap();
}
