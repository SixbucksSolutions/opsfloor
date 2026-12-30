//! What happens to a session that starts while the system lets the source open no more files, and its watch lives on. It is in a
//! program of its own, since it takes every file that the program may open.
#![cfg(target_os = "linux")]

use std::{
    fs::{self, File},
    iter,
    process::{Child, Command},
    time::Duration,
};

use opsfloor_claude_sessions::ClaudeSessions;
use opsfloor_core::{
    fake::laptop,
    source::{HEARTBEAT_EVERY, Report, Reporter, Source as _, State, reports},
};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use tokio::time::timeout;

/// A process that is killed when the test is done with it, also when it fails.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

#[tokio::test(start_paused = true)]
async fn a_session_that_starts_when_no_file_can_be_opened_does_not_look_calm() {
    let limit = Rlimit {
        current: Some(64),
        maximum: getrlimit(Resource::Nofile).maximum,
    };
    setrlimit(Resource::Nofile, limit).unwrap();
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let program = Program(Command::new("sleep").arg("600").spawn().unwrap());
    let pid = program.0.id();
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let (_, fields) = stat.rsplit_once(')').unwrap();
    let started = fields.split_whitespace().nth(19).unwrap();
    let status =
        format!(r#"{{"sessionId": "one", "procStart": "{started}", "status": "waiting"}}"#);
    let beside = home.path().join("beside");
    fs::write(&beside, status).unwrap();

    let source = ClaudeSessions::new(laptop(), home.path()).without_list();
    let (sender, mut incoming) = reports();
    let reporter = Reporter::new(source.info().id, sender);
    let running = tokio::spawn(Box::new(source).run(reporter));
    let first = incoming.recv().await.unwrap().report;
    assert_eq!(first, Report::Snapshot(Vec::new()));

    let taken: Vec<File> = iter::from_fn(|| File::open("/dev/null").ok()).collect();
    fs::rename(beside, sessions.join(format!("{pid}.json"))).unwrap();
    // The news of the file takes real time, and the clock does not wait for it. So a few heartbeats can come before it.
    let began = std::time::Instant::now();
    while let Ok(report) = timeout(HEARTBEAT_EVERY * 4, incoming.recv()).await {
        assert_eq!(report.unwrap().report, Report::Heartbeat);
        assert!(
            began.elapsed() < Duration::from_secs(8),
            "It still says that it sees everything"
        );
    }

    drop(taken);
    let next = timeout(HEARTBEAT_EVERY, incoming.recv()).await;
    let Report::Snapshot(all) = next.unwrap().unwrap().report else {
        panic!("After a silence comes a snapshot");
    };
    assert!(matches!(
        all.as_slice(),
        [facts] if facts.state == Some(State::Waiting(None))
    ));
    running.abort();
}
