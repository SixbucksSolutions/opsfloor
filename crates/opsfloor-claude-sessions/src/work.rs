//! The one loop that watches, reports and sends the heartbeat. So when it hangs, it falls silent.

use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    time::Duration,
};

use opsfloor_core::source::{Facts, FloorClosed, HEARTBEAT_EVERY, Report, Reporter};
use tokio::{
    task::JoinSet,
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until},
};
use tracing::{info, warn};

use crate::{
    CannotWatch,
    folder::{Notice, Watch},
    list::{ListCommand, Listed},
    sessions::Sessions,
};

/// How long the first pause is when the folder cannot be watched. Each next one is twice as long.
const FIRST_PAUSE: Duration = Duration::from_millis(100);

/// The longest pause.
const LONGEST_PAUSE: Duration = Duration::from_millis(12_800);

/// How often in a row it tries, unless the system has only run out of something. That takes 25.5 s, and the floor waits for 45 s.
const TRIES: u32 = 9;

/// How far apart two new watches are at least, so that one that breaks again and again does not take a whole core.
const BETWEEN_WATCHES: Duration = Duration::from_millis(250);

/// Why the loop ended.
pub(crate) enum End {
    FloorClosed,
    CannotWatch(CannotWatch),
}

impl From<FloorClosed> for End {
    fn from(FloorClosed: FloorClosed) -> Self {
        Self::FloorClosed
    }
}

impl From<CannotWatch> for End {
    fn from(why: CannotWatch) -> Self {
        Self::CannotWatch(why)
    }
}

/// Watches the status files until that cannot go on, or nobody reads the reports.
pub(crate) async fn watch(
    sessions: Sessions,
    list: Option<ListCommand>,
    reporter: &Reporter,
) -> End {
    match go(sessions, list, reporter).await {
        Err(end) => end,
    }
}

async fn go(
    mut sessions: Sessions,
    list: Option<ListCommand>,
    reporter: &Reporter,
) -> Result<Infallible, End> {
    let mut heartbeat = interval(HEARTBEAT_EVERY);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);

    // It has a clock of its own, since every report puts the heartbeat off.
    let mut looks = interval(HEARTBEAT_EVERY);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut watch = start(&mut sessions).await?;
    let mut watched_since = Instant::now();
    let mut told = sessions.facts();
    reporter
        .send(Report::Snapshot(told.values().cloned().collect()))
        .await?;
    heartbeat.reset();

    let mut answers = JoinSet::new();
    ask(&mut sessions, list.as_ref(), &mut answers);
    loop {
        let mut is_time = false;
        let mut is_new = false;
        let next_doubt = sessions.next_doubt();
        tokio::select! {
            notice = watch.next() => {
                // Several writes in a row are one look.
                let mut files = BTreeSet::new();
                let mut next = Some(notice);
                while let Some(notice) = next {
                    match notice {
                        Notice::File(pid) => {
                            files.insert(pid);
                        }
                        Notice::Everything => is_new = true,
                    }
                    next = watch.next_now();
                }
                if is_new {
                    if watched_since.elapsed() < BETWEEN_WATCHES {
                        sleep(BETWEEN_WATCHES).await;
                    }
                    // The old one goes first. It may hold the last thing of its kind that the system has.
                    watch.stop().await;
                    watch = start(&mut sessions).await?;
                    watched_since = Instant::now();
                } else {
                    for pid in files {
                        sessions.look_at(pid);
                    }
                }
            }
            end = sessions.next_end() => sessions.end(end),
            Some(answer) = answers.join_next(), if !answers.is_empty() => {
                match answer {
                    Ok(Some(listed)) => sessions.hear(listed),
                    Ok(None) | Err(_) => sessions.hear_nothing(),
                }
            }
            () = sleep_until(next_doubt.unwrap_or_else(Instant::now)), if next_doubt.is_some() => {}
            _ = looks.tick(), if sessions.has_unwaited() => sessions.look_at_unwaited(),
            _ = heartbeat.tick() => is_time = true,
        }
        sessions.settle_doubts(Instant::now());
        // One question at a time. What comes up meanwhile is asked after it.
        if sessions.has_questions() && answers.is_empty() {
            ask(&mut sessions, list.as_ref(), &mut answers);
        }

        let facts = sessions.facts();
        let reports = if is_new {
            vec![Report::Snapshot(facts.values().cloned().collect())]
        } else {
            changes(&told, &facts)
        };
        told = facts;
        if !reports.is_empty() {
            heartbeat.reset();
        } else if is_time {
            reporter.send(Report::Heartbeat).await?;
        }
        for report in reports {
            reporter.send(report).await?;
        }
    }
}

/// Starts a watch, and then reads everything, so that nothing falls between the two. It tries again, since nobody starts this source
/// a second time. It is silent meanwhile, and that is right: it does not see anything.
async fn start(sessions: &mut Sessions) -> Result<Watch, CannotWatch> {
    let mut pause = FIRST_PAUSE;
    let mut tries = 0;
    let mut told = None;
    loop {
        let started = Watch::start(sessions.folder()).and_then(|watch| {
            sessions.look_at_all()?;
            Ok(watch)
        });
        let why = match started {
            Ok(watch) => {
                if told.is_some() {
                    info!("Claude's sessions are watched again");
                }
                return Ok(watch);
            }
            Err(why) => why,
        };
        // What the system lacks comes back when another program ends, and that can take long.
        tries = if why.is_lack() { 0 } else { tries + 1 };
        if tries == TRIES {
            return Err(why);
        }
        if told.as_ref() != Some(&why) {
            warn!(%why, "Claude's sessions cannot be watched, and this is tried again");
            told = Some(why);
        }
        sleep(pause).await;
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

fn ask(
    sessions: &mut Sessions,
    list: Option<&ListCommand>,
    answers: &mut JoinSet<Option<Vec<Listed>>>,
) {
    sessions.ask();
    if let Some(list) = list {
        answers.spawn(list.clone().ask());
    } else {
        sessions.hear_nothing();
    }
}

/// What to say so that somebody who knows the old facts knows the new ones.
fn changes(old: &BTreeMap<String, Facts>, new: &BTreeMap<String, Facts>) -> Vec<Report> {
    let left = old
        .iter()
        .filter(|(session, _)| !new.contains_key(*session))
        .map(|(_, facts)| Report::Gone(facts.key.clone()));
    let changed = new
        .iter()
        .filter(|(session, facts)| old.get(*session) != Some(facts))
        .map(|(_, facts)| Report::Changed(Box::new(facts.clone())));
    left.chain(changed).collect()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
    };

    use opsfloor_core::{
        fake::laptop,
        source::{SourceInfo, reports},
    };
    use tokio::{task::spawn_blocking, time::advance};

    use super::*;
    use crate::process::Found;

    /// The system tells nothing about process 1, and it ends. Process 2 goes on, and something changes there every 5 seconds.
    #[tokio::test(start_paused = true)]
    async fn an_unseen_end_is_found_while_others_keep_reporting() {
        static HAS_ENDED: AtomicBool = AtomicBool::new(false);
        fn find(pid: u32, _started: Option<u64>) -> Found {
            if pid == 1 && HAS_ENDED.load(Ordering::Relaxed) {
                Found::Ended
            } else {
                Found::Runs(None)
            }
        }

        // While this runs, the clock stands still unless the test moves it. The files are real, and their news takes real time.
        let (let_go, held) = mpsc::channel::<()>();
        let holds_the_clock = spawn_blocking(move || held.recv().is_err());

        let folder = tempfile::tempdir().unwrap();
        let write = |pid: u32, status: &str| {
            let text = format!(r#"{{"sessionId": "{pid}", "status": "{status}"}}"#);
            fs::write(folder.path().join(format!("{pid}.json")), text).unwrap();
        };
        write(1, "waiting");
        write(2, "idle");
        let sessions = Sessions::with_find(folder.path().to_path_buf(), find);
        let (sender, mut incoming) = reports();
        let reporter = Reporter::new(SourceInfo::new("made-up", laptop()).id, sender);
        let source = tokio::spawn(async move { watch(sessions, None, &reporter).await });
        assert!(matches!(
            incoming.recv().await.unwrap().report,
            Report::Snapshot(all) if all.len() == 2
        ));

        HAS_ENDED.store(true, Ordering::Relaxed);
        let mut gone = Vec::new();
        for status in ["busy", "idle", "busy", "idle", "busy"] {
            write(2, status);
            loop {
                match incoming.recv().await.unwrap().report {
                    Report::Changed(facts) if facts.key.lab_id == "2" => break,
                    Report::Gone(key) => gone.push(key.lab_id),
                    other => panic!("Not {other:?}"),
                }
            }
            advance(Duration::from_secs(5)).await;
        }
        assert_eq!(gone, ["1"]);

        source.abort();
        drop(let_go);
        assert!(holds_the_clock.await.unwrap());
    }
}
