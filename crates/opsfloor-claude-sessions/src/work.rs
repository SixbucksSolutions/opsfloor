//! The one loop that watches, reports and sends the heartbeat. So when it hangs, it falls silent.

use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    path::{Path, PathBuf},
    time::Duration,
};

use opsfloor_core::source::{Facts, FloorClosed, HEARTBEAT_EVERY, Report, Reporter};
use tokio::{
    task::JoinSet,
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until},
};
use tracing::warn;

use crate::{
    CannotWatch,
    folder::{Notice, Watch},
    list::{ListCommand, Listed},
    sessions::Sessions,
};

/// How long the first pause is when the folder cannot be watched. Each next one is twice as long.
const FIRST_PAUSE: Duration = Duration::from_millis(100);

/// The longest pause. After it there is one more try. All of them take 25.5 s, and the floor waits for 45 s.
const LAST_PAUSE: Duration = Duration::from_millis(12_800);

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

/// Watches the status files in `folder` until that cannot go on, or nobody reads the reports.
pub(crate) async fn watch(folder: PathBuf, list: Option<ListCommand>, reporter: &Reporter) -> End {
    match go(folder, list, reporter).await {
        Err(end) => end,
    }
}

async fn go(
    folder: PathBuf,
    list: Option<ListCommand>,
    reporter: &Reporter,
) -> Result<Infallible, End> {
    let mut sessions = Sessions::new(folder.clone());
    let mut heartbeat = interval(HEARTBEAT_EVERY);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut watch = start(&folder, &mut sessions).await?;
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
                    watch = start(&folder, &mut sessions).await?;
                    watched_since = Instant::now();
                } else {
                    for pid in files {
                        sessions.look_at(pid);
                    }
                }
            }
            end = sessions.next_end() => sessions.end(end),
            Some(answer) = answers.join_next(), if !answers.is_empty() => {
                if let Ok(Some(listed)) = answer {
                    sessions.hear(listed);
                }
            }
            () = sleep_until(next_doubt.unwrap_or_else(Instant::now)), if next_doubt.is_some() => {}
            _ = heartbeat.tick() => {
                is_time = true;
                sessions.look_at_unwaited();
            }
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

/// Starts a watch, and then reads everything, so that nothing falls between the two. It tries again for a while, since nobody
/// starts this source a second time. It is silent meanwhile, and that is right: it does not see anything.
async fn start(folder: &Path, sessions: &mut Sessions) -> Result<Watch, CannotWatch> {
    let mut pause = FIRST_PAUSE;
    loop {
        let started = Watch::start(folder)
            .map_err(CannotWatch::from)
            .and_then(|watch| {
                sessions.look_at_all()?;
                Ok(watch)
            });
        match started {
            Err(why) if pause <= LAST_PAUSE => {
                warn!(%why, "Trying again to watch Claude's sessions");
                sleep(pause).await;
                pause *= 2;
            }
            ended => return ended,
        }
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
