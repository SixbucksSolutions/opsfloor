//! The one loop that watches, reports and sends the heartbeat. So when it hangs, it falls silent.

use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    path::Path,
    time::Duration,
};

use opsfloor_core::source::{Facts, FloorClosed, HEARTBEAT_EVERY, Report, Reporter};
use tokio::{
    task::JoinSet,
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until, timeout},
};
use tracing::{info, warn};

use crate::{
    CLOSES_WITHIN,
    error::CannotWatch,
    folder::{Notice, Watch, file_name},
    list::{ListCommand, Listed},
    sessions::Sessions,
};

/// How long the first pause is when the folder cannot be watched. Each next one is twice as long.
const FIRST_PAUSE: Duration = Duration::from_millis(100);

/// The longest pause.
const LONGEST_PAUSE: Duration = Duration::from_millis(12_800);

/// How far apart two new watches are at least, so that one that breaks again and again does not take a whole core.
const BETWEEN_WATCHES: Duration = Duration::from_millis(250);

/// Begins to watch a folder. A test has its own, which can fail as a system does.
type Begin = fn(&Path) -> Result<Watch, CannotWatch>;

/// Watches the status files until nobody reads the reports.
pub(crate) async fn watch(sessions: Sessions, list: Option<ListCommand>, reporter: &Reporter) {
    let Err(FloorClosed) = go(sessions, list, reporter, Watch::start).await;
}

async fn go(
    mut sessions: Sessions,
    list: Option<ListCommand>,
    reporter: &Reporter,
    begin: Begin,
) -> Result<Infallible, FloorClosed> {
    let mut heartbeat = interval(HEARTBEAT_EVERY);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);

    // It has a clock of its own, since every report puts the heartbeat off.
    let mut looks = interval(HEARTBEAT_EVERY);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut watch = start(&mut sessions, begin, Instant::now()).await;
    let mut watched_since = Instant::now();
    let mut seen = watched_since;
    let mut told = BTreeMap::new();
    // Until its first report, and after it could not see. What it says next is everything.
    let mut is_silent = true;
    // The files that the log has named already.
    let mut warned = BTreeSet::new();
    let mut is_time = false;

    let mut answers = JoinSet::new();
    ask(&mut sessions, list.as_ref(), &mut answers);
    loop {
        // A list that lacks a session would look calm. So then nothing is said, and no heartbeat sent.
        let unnamed = sessions.unnamed();
        if !unnamed.is_empty() {
            is_silent = true;
            for &pid in unnamed.difference(&warned) {
                warn!(
                    file = file_name(pid),
                    "The status file of a running process cannot be read, and nobody can name its session. So nothing is reported \
                     until it can"
                );
            }
            warned.extend(unnamed);
        }
        if !is_silent || !sessions.may_have_unnamed() {
            if !warned.is_empty() {
                warned.clear();
                info!("Every session of a running process can be named again");
            }
            let facts = sessions.facts();
            let reports = if is_silent {
                vec![Report::Snapshot(facts.values().cloned().collect())]
            } else {
                changes(&told, &facts)
            };
            told = facts;
            is_silent = false;
            if !reports.is_empty() {
                heartbeat.reset();
            } else if is_time {
                reporter.send(Report::Heartbeat).await?;
            }
            for report in reports {
                reporter.send(report).await?;
            }
        }

        is_time = false;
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
                seen = Instant::now();
                if !is_new {
                    sessions.take_ends();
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
            _ = looks.tick() => {
                is_new = !watch.is_right();
                if !is_new {
                    seen = Instant::now();
                    sessions.look_at_unwaited();
                    is_new = !sessions.can_see();
                }
            }
            _ = heartbeat.tick() => is_time = true,
        }
        if is_new {
            if watched_since.elapsed() < BETWEEN_WATCHES {
                sleep(BETWEEN_WATCHES).await;
            }
            // The old one goes first. It may hold the last thing of its kind that the system has.
            watch.stop().await;
            watch = start(&mut sessions, begin, seen).await;
            watched_since = Instant::now();
            seen = watched_since;
            is_silent = true;
        }
        sessions.take_ends();
        sessions.settle_doubts(Instant::now());
        // One question at a time. What comes up meanwhile is asked after it.
        if sessions.has_questions() && answers.is_empty() {
            ask(&mut sessions, list.as_ref(), &mut answers);
        }
    }
}

/// Starts a watch, and then reads everything, so that nothing falls between the two. Until it can, the source does not see anything,
/// so it sends nothing: whoever is silent does not look calm. It tries for as long as that takes, whatever the reason is, since
/// nobody starts this source a second time. `seen` is when it last saw the folder.
async fn start(sessions: &mut Sessions, begin: Begin, seen: Instant) -> Watch {
    let mut pause = FIRST_PAUSE;
    let mut told = None;
    loop {
        let mut waits_for_folder = None;
        let why = match begin(sessions.folder()) {
            Ok(watch) if watch.sees_the_folder() => {
                if seen.elapsed() > CLOSES_WITHIN {
                    sessions.lose_sight();
                }
                match sessions.look_at_all() {
                    Ok(true) => {
                        if told.is_some() {
                            info!("Claude's sessions are watched again");
                        }
                        return watch;
                    }
                    Ok(false) => CannotWatch::no_folder(),
                    Err(why) => why.into(),
                }
            }
            Ok(watch) => {
                waits_for_folder = Some(watch);
                CannotWatch::no_folder()
            }
            Err(why) => why,
        };
        if told.as_ref() != Some(&why) {
            warn!(%why, "Claude's sessions cannot be watched, and this is tried again");
            told = Some(why);
        }
        if let Some(mut watch) = waits_for_folder {
            // The system says when the folder comes. That this watch still works is looked at now and then.
            while timeout(LONGEST_PAUSE, watch.next()).await.is_err() && watch.is_right() {}
            watch.stop().await;
            pause = FIRST_PAUSE;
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
        fs, io,
        sync::{
            atomic::{AtomicBool, AtomicUsize, Ordering},
            mpsc,
        },
    };

    use opsfloor_core::{
        fake::laptop,
        source::{SourceInfo, SourceReport, State, reports},
    };
    use tokio::{task::spawn_blocking, time::advance};

    use super::*;
    use crate::process::Found;

    const RUNS: Found = Found::Runs {
        handle: None,
        began: None,
    };

    /// The system tells nothing about process 1, and it ends. Process 2 goes on, and something changes there every 5 seconds.
    #[tokio::test(start_paused = true)]
    async fn an_unseen_end_is_found_while_others_keep_reporting() {
        static HAS_ENDED: AtomicBool = AtomicBool::new(false);
        fn find(pid: u32, _started: Option<u64>) -> Found {
            if pid == 1 && HAS_ENDED.load(Ordering::Relaxed) {
                Found::Ended
            } else {
                RUNS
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

    /// A source whose folder and watch a test can take away.
    struct Test {
        folder: tempfile::TempDir,
        incoming: tokio::sync::mpsc::Receiver<SourceReport>,
        running: tokio::task::JoinHandle<Result<Infallible, FloorClosed>>,
    }

    impl Test {
        fn new(find: fn(u32, Option<u64>) -> Found, begin: Begin) -> Self {
            let folder = tempfile::tempdir().unwrap();
            fs::create_dir_all(folder.path().join("sessions")).unwrap();
            let sessions = Sessions::with_find(folder.path().join("sessions"), find);
            let (sender, incoming) = reports();
            let reporter = Reporter::new(SourceInfo::new("made-up", laptop()).id, sender);
            write(&folder, "waiting");
            let running = tokio::spawn(async move { go(sessions, None, &reporter, begin).await });
            Self {
                folder,
                incoming,
                running,
            }
        }

        async fn next(&mut self) -> Report {
            let news = timeout(Duration::from_secs(20), self.incoming.recv()).await;
            news.unwrap().unwrap().report
        }

        /// Puts another folder in the place of the one that is watched. So the source needs a new watch.
        fn replace_the_folder(&self) {
            let folder = self.folder.path();
            fs::rename(folder.join("sessions"), folder.join("old")).unwrap();
            fs::create_dir_all(folder.join("sessions")).unwrap();
            write(&self.folder, "waiting");
        }
    }

    fn write(folder: &tempfile::TempDir, status: &str) {
        let text = format!(r#"{{"sessionId": "one", "procStart": "7", "status": "{status}"}}"#);
        fs::write(folder.path().join("sessions").join("1.json"), text).unwrap();
    }

    fn states(all: &[Facts]) -> Vec<Option<State>> {
        all.iter().map(|facts| facts.state).collect()
    }

    /// No watch is left while the process of a session that waits ends, and nobody but `find` could tell. When there is a watch
    /// again, its file still says that it waits.
    #[tokio::test]
    async fn a_session_that_died_without_a_watch_never_shows_as_waiting() {
        static HAS_ENDED: AtomicBool = AtomicBool::new(false);
        static HAS_WATCHES: AtomicBool = AtomicBool::new(true);
        static FAILED: AtomicUsize = AtomicUsize::new(0);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            if HAS_ENDED.load(Ordering::Relaxed) {
                Found::Ended
            } else {
                RUNS
            }
        }
        fn begin(folder: &Path) -> Result<Watch, CannotWatch> {
            if HAS_WATCHES.load(Ordering::Relaxed) {
                Watch::start(folder)
            } else {
                FAILED.fetch_add(1, Ordering::Relaxed);
                Err(notify::Error::new(notify::ErrorKind::MaxFilesWatch).into())
            }
        }

        let mut test = Test::new(find, begin);
        let Report::Snapshot(all) = test.next().await else {
            panic!("The first report is a snapshot");
        };
        assert_eq!(states(&all), [Some(State::Waiting(None))]);

        HAS_WATCHES.store(false, Ordering::Relaxed);
        test.replace_the_folder();
        while FAILED.load(Ordering::Relaxed) == 0 {
            sleep(Duration::from_millis(10)).await;
        }
        HAS_ENDED.store(true, Ordering::Relaxed);
        HAS_WATCHES.store(true, Ordering::Relaxed);
        assert_eq!(test.next().await, Report::Snapshot(Vec::new()));
        test.running.abort();
    }

    /// The folder goes, and the watch does not say so, as with a drive that is taken away. The next look finds it.
    #[tokio::test(start_paused = true)]
    async fn a_watch_that_died_without_a_word_does_not_keep_it_reporting() {
        static IS_DEAF: AtomicBool = AtomicBool::new(true);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            RUNS
        }
        fn begin(folder: &Path) -> Result<Watch, CannotWatch> {
            if IS_DEAF.swap(false, Ordering::Relaxed) {
                Watch::deaf(folder)
            } else {
                Watch::start(folder)
            }
        }

        let mut test = Test::new(find, begin);
        assert!(matches!(test.next().await, Report::Snapshot(_)));
        fs::remove_dir_all(test.folder.path().join("sessions")).unwrap();
        let mut heartbeats = 0;
        while let Ok(report) = timeout(Duration::from_hours(1), test.incoming.recv()).await {
            assert_eq!(report.unwrap().report, Report::Heartbeat);
            heartbeats += 1;
            assert!(heartbeats <= 1, "It sees nothing, so it is silent");
        }
        assert!(!test.running.is_finished());
        test.running.abort();
    }

    /// While nobody watched for longer than a moment, a session that waited can have gone on. Its file is half written when the watch is
    /// back. So the first report does not say that it waits.
    #[tokio::test(start_paused = true)]
    async fn after_a_gap_a_file_that_says_nothing_yet_is_unknown() {
        static HAS_WATCHES: AtomicBool = AtomicBool::new(true);
        static FAILED: AtomicUsize = AtomicUsize::new(0);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            RUNS
        }
        fn begin(folder: &Path) -> Result<Watch, CannotWatch> {
            if HAS_WATCHES.load(Ordering::Relaxed) {
                Watch::start(folder)
            } else {
                FAILED.fetch_add(1, Ordering::Relaxed);
                Err(notify::Error::new(notify::ErrorKind::MaxFilesWatch).into())
            }
        }

        let mut test = Test::new(find, begin);
        let Report::Snapshot(all) = test.next().await else {
            panic!("The first report is a snapshot");
        };
        assert_eq!(states(&all), [Some(State::Waiting(None))]);
        HAS_WATCHES.store(false, Ordering::Relaxed);
        test.replace_the_folder();
        fs::write(test.folder.path().join("sessions").join("1.json"), "{").unwrap();
        // The pauses between so many tries are longer than the moment.
        while FAILED.load(Ordering::Relaxed) < 6 {
            sleep(Duration::from_millis(10)).await;
        }
        HAS_WATCHES.store(true, Ordering::Relaxed);
        let all = loop {
            match test.next().await {
                Report::Heartbeat => {}
                Report::Snapshot(all) => break all,
                other => panic!("Not {other:?}"),
            }
        };
        assert_eq!(states(&all), [Some(State::Unknown)]);
        test.running.abort();
    }

    /// The clock stands still but for what a test adds, while the news of the system takes real time.
    struct HeldClock(mpsc::Sender<()>);

    impl HeldClock {
        fn new() -> Self {
            let (let_go, held) = mpsc::channel::<()>();
            drop(spawn_blocking(move || held.recv().is_err()));
            Self(let_go)
        }

        /// Waits in real time until `is_so`. The clock does not move.
        async fn until(&self, mut is_so: impl FnMut() -> bool) {
            let began = std::time::Instant::now();
            while !is_so() {
                assert!(
                    began.elapsed() < Duration::from_secs(20),
                    "It takes too long"
                );
                tokio::task::yield_now().await;
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Whether the loss is short or takes ten minutes, nothing is sent, and then everything at once. So a short one never makes the
    /// light flicker, and after a long one nothing is left out.
    #[tokio::test(start_paused = true)]
    async fn while_it_cannot_see_it_sends_nothing_and_then_everything() {
        static HAS_WATCHES: AtomicBool = AtomicBool::new(true);
        static FAILED: AtomicUsize = AtomicUsize::new(0);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            RUNS
        }
        fn begin(folder: &Path) -> Result<Watch, CannotWatch> {
            if HAS_WATCHES.load(Ordering::Relaxed) {
                Watch::start(folder)
            } else {
                FAILED.fetch_add(1, Ordering::Relaxed);
                Err(notify::Error::new(notify::ErrorKind::MaxFilesWatch).into())
            }
        }
        /// Every session, by its ID.
        fn all(report: Report) -> Vec<(String, State)> {
            let Report::Snapshot(all) = report else {
                panic!("Not {report:?}");
            };
            all.into_iter()
                .map(|facts| (facts.key.lab_id, facts.state.unwrap()))
                .collect()
        }

        let clock = HeldClock::new();
        let folder = tempfile::tempdir().unwrap();
        let sessions = folder.path().join("sessions");
        let does = [
            ("1", "waiting", State::Waiting(None)),
            ("2", "busy", State::Working),
            ("3", "idle", State::Idle),
            ("4", "dreaming", State::Unknown),
        ];
        let write = || {
            fs::create_dir_all(&sessions).unwrap();
            for (pid, status, _) in does {
                let text = format!(r#"{{"sessionId": "{pid}", "status": "{status}"}}"#);
                fs::write(sessions.join(format!("{pid}.json")), text).unwrap();
            }
        };
        write();
        let seen = does.map(|(pid, _, state)| (pid.to_owned(), state));
        let (sender, mut incoming) = reports();
        let reporter = Reporter::new(SourceInfo::new("made-up", laptop()).id, sender);
        let known = Sessions::with_find(sessions.clone(), find);
        let running = tokio::spawn(async move { go(known, None, &reporter, begin).await });
        assert_eq!(all(incoming.recv().await.unwrap().report), seen);
        // Its first question and the first beats of its clocks are behind it, and so is the pause between two watches.
        advance(Duration::from_millis(300)).await;

        for is_long in [false, true] {
            FAILED.store(0, Ordering::Relaxed);
            HAS_WATCHES.store(false, Ordering::Relaxed);
            fs::rename(&sessions, folder.path().join(format!("old-{is_long}"))).unwrap();
            write();
            clock.until(|| FAILED.load(Ordering::Relaxed) == 1).await;
            if is_long {
                for _ in 0..40 {
                    advance(HEARTBEAT_EVERY).await;
                    tokio::task::yield_now().await;
                }
            }
            assert!(incoming.is_empty(), "It is silent");
            HAS_WATCHES.store(true, Ordering::Relaxed);
            advance(LONGEST_PAUSE).await;
            clock.until(|| !incoming.is_empty()).await;
            assert_eq!(all(incoming.recv().await.unwrap().report), seen);
            advance(Duration::from_millis(300)).await;
        }
        running.abort();
        drop(clock.0);
    }

    /// Whatever the system says, and for however long: the source is silent, and then goes on.
    #[tokio::test(start_paused = true)]
    async fn no_reason_of_the_system_ends_it() {
        static FAILED: AtomicUsize = AtomicUsize::new(0);
        /// For each reason, about an hour.
        const TIMES: usize = 300;
        // On Windows: the path is not there, it is refused, the drive is not ready, and three times too little memory. 13 is a refusal
        // on Linux. Each code means something else on the other system, and is no reason to end there either.
        const CODES: [i32; 7] = [3, 5, 13, 21, 1450, 1455, 1816];
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            RUNS
        }
        fn begin(folder: &Path) -> Result<Watch, CannotWatch> {
            let failed = FAILED.fetch_add(1, Ordering::Relaxed);
            Err(match failed / TIMES {
                0 => notify::Error::path_not_found(),
                1 => notify::Error::generic("Made up"),
                reason => match CODES.get(reason - 2) {
                    Some(code) => notify::Error::io(io::Error::from_raw_os_error(*code)),
                    None => return Watch::start(folder),
                },
            }
            .into())
        }

        let mut test = Test::new(find, begin);
        let first = test.incoming.recv().await;
        let first = first.expect("The source goes on").report;
        assert!(matches!(first, Report::Snapshot(all) if all.len() == 1));
        assert_eq!(
            FAILED.load(Ordering::Relaxed),
            (CODES.len() + 2) * TIMES + 1
        );
        test.running.abort();
    }
}
