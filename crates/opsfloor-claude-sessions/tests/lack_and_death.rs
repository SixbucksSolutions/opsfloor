//! What happens to a session that dies while the system has nothing left to watch with. It is in a program of its own, since it
//! takes every file that the program may open.
#![cfg(target_os = "linux")]

use std::{
    fs::{self, File},
    iter,
    process::Command,
    time::Duration,
};

use opsfloor_claude_sessions::ClaudeSessions;
use opsfloor_core::{
    fake::laptop,
    source::{Report, Reporter, Source as _, State, reports},
};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use tokio::time::{sleep, timeout};

/// Takes every file that this program may still open.
fn all_files() -> Vec<File> {
    iter::from_fn(|| File::open("/dev/null").ok()).collect()
}

#[tokio::test]
async fn a_session_that_died_without_a_watch_never_shows_as_waiting() {
    let limit = Rlimit {
        current: Some(64),
        maximum: getrlimit(Resource::Nofile).maximum,
    };
    setrlimit(Resource::Nofile, limit).unwrap();
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let mut program = Command::new("sleep").arg("600").spawn().unwrap();
    let pid = program.id();
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let (_, fields) = stat.rsplit_once(')').unwrap();
    let started = fields.split_whitespace().nth(19).unwrap();
    let status =
        format!(r#"{{"sessionId": "one", "procStart": "{started}", "status": "waiting"}}"#);
    let file = sessions.join(format!("{pid}.json"));
    fs::write(&file, &status).unwrap();

    let source = ClaudeSessions::new(laptop(), home.path()).without_list();
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    let Report::Snapshot(first) = incoming.recv().await.unwrap().report else {
        panic!("The first report is a snapshot");
    };
    assert!(matches!(
        first.as_slice(),
        [facts] if facts.state == Some(State::Waiting(None))
    ));

    // The old watch gives back three files. So they are taken as soon as they come.
    let mut taken = all_files();
    fs::rename(&sessions, home.path().join("old")).unwrap();
    fs::create_dir_all(&sessions).unwrap();
    drop(taken.pop());
    fs::write(&file, &status).unwrap();
    for _ in 0..200 {
        taken.extend(all_files());
        sleep(Duration::from_millis(5)).await;
    }
    while incoming.try_recv().is_ok() {}
    program.kill().unwrap();
    program.wait().unwrap();
    drop(taken);

    let mut news = Vec::new();
    while !matches!(news.last(), Some(Report::Snapshot(_))) {
        let report = timeout(Duration::from_secs(20), incoming.recv()).await;
        news.push(report.unwrap().unwrap().report);
    }
    assert_eq!(news, [Report::Snapshot(Vec::new())]);
    running.abort();
}
