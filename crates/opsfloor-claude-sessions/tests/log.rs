//! What the log says when running sessions may be missing. It is in a program of its own, since a log is one for all tests of a
//! program. A test here MAY have one for its own thread, on which the source then runs too.

use std::{fs, process, time::Duration};

use opsfloor_claude_sessions::{ClaudeSessions, SETTLES_WITHIN};
use opsfloor_core::{
    fake::laptop,
    source::{Report, Reporter, Source as _, reports},
};
use tokio::time::{sleep, timeout};

#[tokio::test]
async fn a_start_that_does_not_fit_is_said_once_and_without_private_text() {
    let home = tempfile::tempdir().unwrap();
    // Not in the folder that is watched, where each line of the log would be news.
    let elsewhere = tempfile::tempdir().unwrap();
    let log = elsewhere.path().join("log");
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(fs::File::create(&log).unwrap())
        .init();
    let sessions = home.path().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let file = sessions.join(format!("{}.json", process::id()));
    // This very test runs, and it did not start then.
    let status = r#"{"sessionId": "secret-id", "procStart": "1", "status": "busy", "cwd": "/secret-folder", "name": "Secret"}"#;
    fs::write(&file, status).unwrap();

    let source = ClaudeSessions::new(laptop(), home.path())
        .with_list("opsfloor-no-such-command", Vec::new());
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    let first = timeout(Duration::from_secs(8), incoming.recv()).await;
    assert_eq!(first.unwrap().unwrap().report, Report::Snapshot(Vec::new()));
    for _ in 0..3 {
        sleep(SETTLES_WITHIN).await;
        fs::write(&file, status).unwrap();
    }
    sleep(SETTLES_WITHIN * 3).await;
    running.abort();

    let said = fs::read_to_string(&log).unwrap();
    assert_eq!(
        said.matches("started at another moment").count(),
        1,
        "{said}"
    );
    let folder = home.path().to_str().unwrap();
    for private in ["ecret", folder] {
        assert!(!said.contains(private), "{said}");
    }
}

#[tokio::test]
async fn the_file_that_nobody_can_name_is_said_once_so_that_somebody_can_find_it() {
    let home = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let log = elsewhere.path().join("log");
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(fs::File::create(&log).unwrap())
        .finish();
    let _logs = tracing::subscriber::set_default(subscriber);
    let sessions = home.path().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let name = format!("{}.json", process::id());
    let half = r#"{"sessionId": "secret-id", "cwd": "/secret-fol"#;
    fs::write(sessions.join(&name), half).unwrap();

    let source = ClaudeSessions::new(laptop(), home.path())
        .with_list("opsfloor-no-such-command", Vec::new());
    let (sender, incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    let said = || fs::read_to_string(&log).unwrap();
    timeout(Duration::from_secs(30), async {
        while !said().contains("cannot be read") {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    // It is written anew, and nobody can read it then either.
    fs::write(sessions.join(&name), half).unwrap();
    sleep(SETTLES_WITHIN * 3).await;
    assert!(incoming.is_empty());
    running.abort();

    let said = said();
    assert_eq!(said.matches(&name).count(), 1, "{said}");
    let folder = home.path().to_str().unwrap();
    for private in ["ecret", folder] {
        assert!(!said.contains(private), "{said}");
    }
}
