//! What happens when the system has nothing left to watch with. It is in a program of its own, since it takes every file that the
//! program may open.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{
    fs::{self, File},
    iter, process,
    time::Duration,
};

use opsfloor_claude_sessions::ClaudeSessions;
use opsfloor_core::{
    fake::laptop,
    source::{Report, Reporter, Source as _, SourceReport, State, reports},
};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use tokio::{
    sync::mpsc::Receiver,
    time::{pause, sleep, timeout},
};

/// Takes every file that this program may still open.
fn all_files() -> Vec<File> {
    iter::from_fn(|| File::open("/dev/null").ok()).collect()
}

/// Waits until this test's own process is reported to work.
async fn until_it_works(incoming: &mut Receiver<SourceReport>) {
    let works = async {
        loop {
            let all = match incoming.recv().await.unwrap().report {
                Report::Snapshot(all) => all,
                Report::Changed(facts) => vec![*facts],
                Report::Cards(_) | Report::Heartbeat => Vec::new(),
                Report::Gone(key) => panic!("{key:?} runs"),
            };
            if all.iter().any(|facts| facts.state == Some(State::Working)) {
                return;
            }
        }
    };
    timeout(Duration::from_secs(20), works).await.unwrap();
}

#[tokio::test]
async fn it_goes_on_without_a_spare_watch_and_waits_for_one_when_there_is_none() {
    let limit = Rlimit {
        current: Some(64),
        maximum: getrlimit(Resource::Nofile).maximum,
    };
    setrlimit(Resource::Nofile, limit).unwrap();
    let home = tempfile::tempdir().unwrap();
    // Not in the folder that is watched, where each line of the log would be news.
    let elsewhere = tempfile::tempdir().unwrap();
    let log = elsewhere.path().join("log");
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(File::create(&log).unwrap())
        .init();
    let sessions = home.path().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let write = |status: &str| {
        let text = format!(r#"{{"sessionId": "one", "status": "{status}"}}"#);
        fs::write(sessions.join(format!("{}.json", process::id())), text).unwrap();
    };
    let start = || {
        let source = ClaudeSessions::new(laptop(), home.path()).without_list();
        let (sender, incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        (tokio::spawn(Box::new(source).run(reporter)), incoming)
    };

    // A new watch takes three files. Two are left, for reading. So the old watch has to go first.
    write("idle");
    let (running, mut incoming) = start();
    let first = incoming.recv().await.unwrap().report;
    assert!(matches!(first, Report::Snapshot(all) if all.len() == 1));
    let mut taken = all_files();
    taken.truncate(taken.len() - 2);
    fs::rename(&sessions, home.path().join("old")).unwrap();
    fs::create_dir_all(&sessions).unwrap();
    write("busy");
    until_it_works(&mut incoming).await;
    running.abort();
    drop(incoming);
    drop(taken);
    sleep(Duration::from_millis(500)).await;
    assert_eq!(fs::read_to_string(&log).unwrap(), "");

    // Nothing at all is left, for an hour.
    let taken = all_files();
    let (running, mut incoming) = start();
    pause();
    sleep(Duration::from_hours(1)).await;
    assert!(!running.is_finished());
    assert!(incoming.is_empty(), "It sees nothing, so it is silent");
    drop(taken);
    until_it_works(&mut incoming).await;
    running.abort();
    let said = fs::read_to_string(&log).unwrap();
    assert_eq!(said.matches("cannot be watched").count(), 1, "{said}");
    assert_eq!(said.matches("(os error 24)").count(), 1, "{said}");
    assert_eq!(said.matches("watched again").count(), 1, "{said}");
    assert!(!said.contains(home.path().to_str().unwrap()), "{said}");
}
