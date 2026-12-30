//! What is known of each process that runs a session, and what that says about the sessions.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::Duration,
};

use opsfloor_core::source::{AgentKind, Facts, HEARTBEAT_EVERY, State};
use tokio::{task::JoinSet, time::Instant};
use tracing::warn;

use crate::{
    CLOSES_WITHIN, SETTLES_WITHIN,
    folder::{file_name, process_of},
    list::Listed,
    process::{Found, Handle, Waited, ended, find},
    record::{Reading, Record, read},
};

/// A process that runs a session.
#[derive(Debug)]
struct Program {
    /// Tells it from an earlier one with the same number.
    token: u64,
    /// When it started, as its file says.
    started: Option<u64>,
    /// The same as the system says. After a time in which nobody told us of an end, another process with its number has another.
    began: Option<u64>,
    session: String,
    folder: Option<String>,
    open_url: Option<String>,
    state: State,
    /// The start in its file is not that of the process, and the list says that it runs all the same. Then only `began` tells it from
    /// another.
    is_vouched_for: bool,
    life: Life,
    /// Whether the log says already that it does not.
    is_warned_of: bool,
}

/// What the system says about a process that runs a session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Life {
    /// It runs, and the system tells us when it ends.
    Told,
    /// It runs, and has to be looked at now and then.
    Untold,
    /// The system does not say whether it still runs. So its session is `unknown`, and it is looked at again.
    Unsure,
}

/// Why the file of a process says nothing right now, and is looked at again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Doubt {
    /// It is not there. It gets some time before that counts.
    Missing,
    /// It is there, and holds no status that can be read. It gets some time as well.
    Unclear,
    /// Its time is up, and it still could not be read. The system does not say when it can be, so it is read again after this long.
    Unreadable(Duration),
}

impl Doubt {
    const fn passes_within(self) -> Duration {
        match self {
            Self::Missing => CLOSES_WITHIN,
            Self::Unclear => SETTLES_WITHIN,
            Self::Unreadable(pause) => pause,
        }
    }
}

/// Whether a process runs the session that its file names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fit {
    Runs,
    Ended,
    /// The process with this number started at another moment than the file says.
    Another,
}

/// How the wait for the end of a process went, and which one it was.
type EndOf = (u32, u64, Waited);

/// All processes that run a session on this machine.
#[derive(Debug)]
pub(crate) struct Sessions {
    /// Where the status files are.
    folder: PathBuf,
    programs: BTreeMap<u32, Program>,
    /// The files that name no start, and whose process was gone when we looked, while another one had its number. They count again
    /// once they change, or when the list says so.
    left_behind: BTreeSet<u32>,
    /// The files that say nothing, and when they are looked at again.
    doubts: BTreeMap<u32, (Doubt, Instant)>,
    /// Those whose time is up, or whose status we do not know. The list has to be asked about them.
    unsure: BTreeSet<u32>,
    /// Those that the list was asked about.
    asked: BTreeSet<u32>,
    /// What each process did when the list was asked.
    states_when_asked: BTreeMap<u32, State>,
    ends: JoinSet<EndOf>,
    next_token: u64,
    /// Whether the log says already that a start does not fit and nobody can say why.
    is_warned_of_start: bool,
    /// Looks for a process. A test has its own.
    find: fn(u32, Option<u64>) -> Found,
}

impl Sessions {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            programs: BTreeMap::new(),
            left_behind: BTreeSet::new(),
            doubts: BTreeMap::new(),
            unsure: BTreeSet::new(),
            asked: BTreeSet::new(),
            states_when_asked: BTreeMap::new(),
            ends: JoinSet::new(),
            next_token: 0,
            is_warned_of_start: false,
            find,
        }
    }

    /// The folder with the status files.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Reads every file, and then asks the system about every process, since any of them can have ended while nobody watched. A
    /// process whose file is not there stays, and its file counts as missing. Says whether the folder is there.
    pub(crate) fn look_at_all(&mut self) -> io::Result<bool> {
        let files = match fs::read_dir(&self.folder) {
            Ok(files) => files,
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(false),
            Err(why) => return Err(why),
        };
        let mut all = BTreeSet::new();
        for file in files {
            all.extend(process_of(&file?.path()));
        }
        // These are known by their number alone. So before a new process with that number gets their file, they have to be gone.
        self.look_at_programs(|program| program.started.is_none());
        all.extend(self.programs.keys());
        for pid in all {
            self.look_again_at(pid);
        }
        self.look_at_programs(|_| true);
        Ok(true)
    }

    /// Nobody watched for a while. So what each session did before that says nothing about now, until its file is read again.
    pub(crate) fn lose_sight(&mut self) {
        for program in self.programs.values_mut() {
            program.state = State::Unknown;
        }
    }

    /// Reads the file of a process after it changed.
    pub(crate) fn look_at(&mut self, pid: u32) {
        self.left_behind.remove(&pid);
        self.look_again_at(pid);
    }

    /// Reads the file of a process, which may be the same as before.
    fn look_again_at(&mut self, pid: u32) {
        self.unsure.remove(&pid);
        self.asked.remove(&pid);
        match self.read(pid) {
            Reading::Missing if self.programs.contains_key(&pid) => {
                self.doubt(pid, Doubt::Missing);
            }
            Reading::Missing => {
                self.doubts.remove(&pid);
            }
            Reading::Clear(record) if !record.is_here => {
                self.doubts.remove(&pid);
            }
            Reading::Clear(Record { state: None, .. }) | Reading::Unclear => {
                self.doubt(pid, Doubt::Unclear);
            }
            Reading::Clear(record) => self.believe(pid, record),
        }
    }

    /// When a file has to be looked at again. `None` when none has to.
    pub(crate) fn next_doubt(&self) -> Option<Instant> {
        self.doubts.values().map(|(_, until)| *until).min()
    }

    /// Looks once more at each file whose time is up. One that still says nothing leaves its session `unknown`.
    pub(crate) fn settle_doubts(&mut self, now: Instant) {
        let due: Vec<(u32, Doubt)> = self
            .doubts
            .iter()
            .filter(|(_, (_, until))| *until <= now)
            .map(|(pid, (doubt, _))| (*pid, *doubt))
            .collect();
        for (pid, doubt) in due {
            self.doubts.remove(&pid);
            match (self.read(pid), doubt) {
                (Reading::Clear(record), _) if !record.is_here => {}
                (Reading::Clear(record), _) => self.believe(pid, record),
                // It was there until now, so its time begins.
                (Reading::Missing, Doubt::Unreadable(_)) if self.programs.contains_key(&pid) => {
                    self.doubt(pid, Doubt::Missing);
                }
                (Reading::Missing, _) => self.lose_sight_of(pid),
                (Reading::Unclear, Doubt::Unreadable(pause)) => {
                    // One that names no session has no program here, and then its process may be long gone.
                    if self.programs.contains_key(&pid)
                        || !matches!((self.find)(pid, None), Found::Ended)
                    {
                        let pause = (pause * 2).min(HEARTBEAT_EVERY);
                        self.doubt(pid, Doubt::Unreadable(pause));
                    }
                }
                (Reading::Unclear, _) => {
                    self.lose_sight_of(pid);
                    self.unsure.insert(pid);
                    self.doubt(pid, Doubt::Unreadable(SETTLES_WITHIN));
                }
            }
        }
    }

    fn lose_sight_of(&mut self, pid: u32) {
        if let Some(program) = self.programs.get_mut(&pid) {
            program.state = State::Unknown;
        }
    }

    /// Whether there is something that only the list can tell.
    pub(crate) fn has_questions(&self) -> bool {
        !self.unsure.is_empty()
    }

    /// The list is asked now.
    pub(crate) fn ask(&mut self) {
        self.asked = std::mem::take(&mut self.unsure);
        self.states_when_asked = self
            .programs
            .iter()
            .map(|(pid, program)| (*pid, program.state))
            .collect();
    }

    /// Takes in what the list says. A file that changed since it was asked is newer, and wins.
    pub(crate) fn hear(&mut self, listed: Vec<Listed>) {
        let asked = std::mem::take(&mut self.asked);
        for entry in listed {
            let pid = entry.pid;
            if asked.contains(&pid) {
                self.hear_of_unsure(entry);
            } else if let Some(program) = self.programs.get(&pid) {
                let before = self.states_when_asked.get(&pid);
                if before == Some(&program.state) && entry.state != program.state {
                    warn!(
                        pid,
                        "The status file and the list of Claude's sessions do not agree"
                    );
                }
            } else if self.read(pid) == Reading::Missing {
                // Without a file, nothing tells us when its status changes. So what the list says would soon be wrong.
                self.set(pid, record_of(entry, None), State::Unknown, true);
            }
        }
        for pid in asked {
            if !self.programs.contains_key(&pid) && self.read(pid) == Reading::Unclear {
                warn!(
                    pid,
                    "A status file names no session, and neither does the list"
                );
            }
        }
    }

    /// The list has no answer. That is no harm for a file that cannot be read, which is read again. But when the start of a process
    /// does not fit, its session is missing, and nothing else would say so.
    pub(crate) fn hear_nothing(&mut self) {
        for pid in std::mem::take(&mut self.asked) {
            let Reading::Clear(record) = self.read(pid) else {
                continue;
            };
            if !self.is_warned_of_start
                && matches!((self.find)(pid, record.started), Found::Another)
            {
                self.is_warned_of_start = true;
                warn!(
                    pid,
                    "A status file names a process that started at another moment, and the list of Claude's sessions cannot be \
                     asked. A killed session leaves such a file. If running sessions are missing here, Claude Code writes that \
                     moment in a new way"
                );
            }
        }
    }

    /// The list has something about a process that we asked about. What can be read in its file still wins. The list is not asked
    /// again before something changes: it would say the same.
    fn hear_of_unsure(&mut self, entry: Listed) {
        let (pid, listed) = (entry.pid, entry.state);
        let (record, state, is_same) = match self.read(pid) {
            Reading::Clear(record) => {
                let is_same = record.session == entry.session;
                match record.state {
                    Some(state) if state != State::Unknown => (record, state, is_same),
                    _ if is_same => (record, listed, true),
                    // The process goes on with another session by now.
                    _ => return,
                }
            }
            Reading::Unclear => (record_of(entry, self.programs.get(&pid)), listed, true),
            Reading::Missing => return,
        };
        self.set(pid, record, state, is_same);
    }

    /// Waits for the next process that ends. It never comes back while there is none.
    pub(crate) async fn next_end(&mut self) -> Option<EndOf> {
        match self.ends.join_next().await {
            Some(Ok(end)) => Some(end),
            Some(Err(_broken)) => None,
            None => std::future::pending().await,
        }
    }

    /// Takes in every end that is known by now. What a file says about such a process does not count anymore.
    pub(crate) fn take_ends(&mut self) {
        while let Some(end) = self.ends.try_join_next() {
            self.end(end.ok());
        }
    }

    /// Takes in how such a wait went. `None` is one that broke, and it could be any.
    pub(crate) fn end(&mut self, end: Option<EndOf>) {
        let Some((pid, token, waited)) = end else {
            for program in self.programs.values_mut() {
                program.lose_end();
            }
            return;
        };
        // Another process may have the number by now.
        let Some(program) = self
            .programs
            .get_mut(&pid)
            .filter(|program| program.token == token)
        else {
            return;
        };
        match waited {
            Waited::Ended => self.forget(pid),
            Waited::Failed => {
                program.lose_end();
                program.warn_of_unwaited(pid);
            }
        }
    }

    /// Looks at each process whose end the system does not tell us, such as when a program may not open more files.
    pub(crate) fn look_at_unwaited(&mut self) {
        self.look_at_programs(|program| program.life != Life::Told);
    }

    /// Asks the system whether these processes still run. One that does not is forgotten, whatever its file says.
    fn look_at_programs(&mut self, which: fn(&Program) -> bool) {
        let which: Vec<_> = self
            .programs
            .iter()
            .filter(|(_, program)| which(program))
            .map(|(pid, program)| (*pid, program.token, program.started, program.began))
            .collect();
        for (pid, token, started, known) in which {
            match (self.find)(pid, started) {
                Found::Ended | Found::Another => self.forget(pid),
                Found::Runs { began, .. } if is_another(known, began) => {
                    self.forget(pid);
                    self.left_behind.insert(pid);
                }
                Found::Runs { handle, began } => {
                    // One that is told of already needs no second thread.
                    let is_told = self.life_of(pid) == Some(Life::Told);
                    let life = if is_told {
                        Life::Told
                    } else {
                        self.wait_for(pid, token, handle)
                    };
                    if let Some(program) = self.programs.get_mut(&pid) {
                        program.life = life;
                        program.began = known.or(began);
                    }
                }
                Found::Unsure => {
                    if let Some(program) = self.programs.get_mut(&pid) {
                        program.life = Life::Unsure;
                    }
                }
            }
        }
    }

    /// What there is to report, by the ID of the session. Two programs can run one session. Then the one that a person has to
    /// look at first counts.
    pub(crate) fn facts(&self) -> BTreeMap<String, Facts> {
        let mut all = BTreeMap::<String, Facts>::new();
        for program in self.programs.values() {
            let mut facts = Facts {
                state: Some(match program.life {
                    Life::Told | Life::Untold => program.state,
                    Life::Unsure => State::Unknown,
                }),
                folder: program.folder.clone(),
                open_url: program.open_url.clone(),
                ..Facts::new(
                    opsfloor_claude::session(&program.session),
                    AgentKind::Session,
                )
            };
            if let Some(other) = all.remove(&program.session) {
                let (mut first, second) = if urgency(other.state) >= urgency(facts.state) {
                    (other, facts)
                } else {
                    (facts, other)
                };
                first.open_url = first.open_url.or(second.open_url);
                facts = first;
            }
            all.insert(program.session.clone(), facts);
        }
        all
    }

    fn read(&self, pid: u32) -> Reading {
        read(&self.folder.join(file_name(pid)))
    }

    /// Gives a file some time. One that says nothing for the same reason as before gets no more.
    fn doubt(&mut self, pid: u32, doubt: Doubt) {
        if self.doubts.get(&pid).is_none_or(|(old, _)| *old != doubt) {
            let until = Instant::now() + doubt.passes_within();
            self.doubts.insert(pid, (doubt, until));
        }
    }

    /// Takes over what a file says. The list is asked about what we do not understand.
    fn believe(&mut self, pid: u32, record: Record) {
        self.doubts.remove(&pid);
        if record.started.is_none() && self.left_behind.contains(&pid) {
            self.unsure.insert(pid);
            return;
        }
        let state = record.state.unwrap_or(State::Unknown);
        match self.set(pid, record, state, false) {
            // Most likely a killed session left the file, and the number is used again. But if a new version of Claude Code writes
            // the start in another way, every session would be missing, and that would look calm.
            Fit::Another => {
                self.unsure.insert(pid);
            }
            Fit::Runs if state == State::Unknown => {
                self.unsure.insert(pid);
            }
            Fit::Runs | Fit::Ended => {}
        }
    }

    /// Takes over what is known of a process, if it runs. `is_listed` says that the list names this session for it.
    fn set(&mut self, pid: u32, record: Record, state: State, is_listed: bool) -> Fit {
        if let Some(program) = self
            .programs
            .get_mut(&pid)
            .filter(|program| program.is_vouched_for || program.started == record.started)
        {
            program.session = record.session;
            program.folder = record.folder;
            program.open_url = record.open_url;
            program.state = state;
            return Fit::Runs;
        }
        let mut found = (self.find)(pid, record.started);
        let is_vouched_for = is_listed && matches!(found, Found::Another);
        if is_vouched_for {
            found = (self.find)(pid, None);
        }
        let token = self.next_token;
        self.next_token += 1;
        let (life, began) = match found {
            // A file that a killed program left, or one that ends right now.
            Found::Ended => return Fit::Ended,
            Found::Another => return Fit::Another,
            Found::Runs { handle, began } => (self.wait_for(pid, token, handle), began),
            Found::Unsure => (Life::Unsure, None),
        };
        let mut program = Program {
            token,
            started: record.started.filter(|_| !is_vouched_for),
            began,
            is_vouched_for,
            life,
            session: record.session,
            folder: record.folder,
            open_url: record.open_url,
            state,
            is_warned_of: false,
        };
        if program.life != Life::Told {
            program.warn_of_unwaited(pid);
        }
        self.programs.insert(pid, program);
        self.left_behind.remove(&pid);
        Fit::Runs
    }

    fn life_of(&self, pid: u32) -> Option<Life> {
        self.programs.get(&pid).map(|program| program.life)
    }

    /// Waits for the end of a process that runs, if the system lets us.
    fn wait_for(&mut self, pid: u32, token: u64, handle: Option<Handle>) -> Life {
        let Some(handle) = handle else {
            return Life::Untold;
        };
        self.ends
            .spawn(async move { (pid, token, ended(handle).await) });
        Life::Told
    }

    fn forget(&mut self, pid: u32) {
        self.programs.remove(&pid);
        self.doubts.remove(&pid);
        self.unsure.remove(&pid);
        self.asked.remove(&pid);
    }
}

impl Program {
    /// Nobody will tell us of its end anymore.
    fn lose_end(&mut self) {
        if self.life == Life::Told {
            self.life = Life::Untold;
        }
    }

    fn warn_of_unwaited(&mut self, pid: u32) {
        if !self.is_warned_of {
            self.is_warned_of = true;
            warn!(
                pid,
                "The system does not tell when this session's process ends, so it is looked for every 15 seconds"
            );
        }
    }
}

/// Whether two starts that the system named are those of two processes.
fn is_another(known: Option<u64>, began: Option<u64>) -> bool {
    known.is_some() && began.is_some() && known != began
}

/// A record made of an entry of the list, and of what was known about the process before.
fn record_of(entry: Listed, known: Option<&Program>) -> Record {
    let known = known.filter(|known| known.session == entry.session);
    Record {
        session: entry.session,
        started: known.and_then(|known| known.started),
        state: Some(entry.state),
        folder: entry.folder,
        open_url: known.and_then(|known| known.open_url.clone()),
        is_here: true,
    }
}

const fn urgency(state: Option<State>) -> u8 {
    match state {
        Some(State::Waiting(_)) => 4,
        Some(State::Working) => 3,
        Some(State::Unknown) | None => 2,
        Some(State::Idle) => 1,
        Some(State::Ended) => 0,
    }
}

#[cfg(test)]
impl Sessions {
    /// Sessions whose processes a test makes up.
    pub(crate) fn with_find(folder: PathBuf, find: fn(u32, Option<u64>) -> Found) -> Self {
        Self {
            find,
            ..Self::new(folder)
        }
    }
}

/// With processes that are made up. The tests beside `src` have real ones.
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use opsfloor_core::agent::WaitingFor;
    use tempfile::TempDir;

    use super::*;

    const RUNS: Found = Found::Runs {
        handle: None,
        began: None,
    };
    const PID: u32 = 42;
    const PERMISSION: State = State::Waiting(Some(WaitingFor::Permission));

    struct Test {
        folder: TempDir,
        sessions: Sessions,
    }

    impl Test {
        fn new(find: fn(u32, Option<u64>) -> Found) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let sessions = Sessions::with_find(folder.path().to_path_buf(), find);
            Self { folder, sessions }
        }

        fn write(&mut self, text: &str) {
            fs::write(self.folder.path().join(file_name(PID)), text).unwrap();
            self.sessions.look_at(PID);
        }

        fn status(&mut self, session: &str, started: u64, status: &str) {
            self.write(&format!(
                r#"{{"sessionId": "{session}", "procStart": "{started}", "status": "{status}"}}"#
            ));
        }

        /// The sessions, and what they do.
        fn all(&self) -> Vec<(String, State)> {
            let facts = self.sessions.facts();
            facts
                .into_iter()
                .map(|(session, facts)| (session, facts.state.unwrap()))
                .collect()
        }

        fn is(&self, session: &str, state: State) {
            assert_eq!(self.all(), [(session.to_owned(), state)]);
        }

        fn list_says(&mut self, session: &str, state: State) {
            self.sessions.hear(vec![Listed {
                pid: PID,
                session: session.to_owned(),
                folder: None,
                state,
            }]);
        }
    }

    fn runs(_pid: u32, _started: Option<u64>) -> Found {
        RUNS
    }

    /// The process started at 7, whatever its file says.
    fn started_at_7(_pid: u32, started: Option<u64>) -> Found {
        if started.is_none_or(|started| started == 7) {
            RUNS
        } else {
            Found::Another
        }
    }

    #[test]
    fn the_end_of_an_earlier_process_does_not_end_the_one_with_its_number() {
        let mut test = Test::new(runs);
        test.status("first", 1, "busy");
        let first = test.sessions.programs[&PID].token;
        test.status("second", 2, "idle");
        test.is("second", State::Idle);
        test.sessions.end(Some((PID, first, Waited::Ended)));
        test.is("second", State::Idle);
        let second = test.sessions.programs[&PID].token;
        test.sessions.end(Some((PID, second, Waited::Ended)));
        assert_eq!(test.all(), []);
    }

    #[test]
    fn a_known_process_with_another_start_is_looked_for_again() {
        let mut test = Test::new(started_at_7);
        test.status("first", 7, "busy");
        test.status("second", 8, "idle");
        test.is("first", State::Working);
        assert!(test.sessions.has_questions());
    }

    #[test]
    fn an_answer_that_is_older_than_the_file_does_not_count() {
        let mut test = Test::new(runs);
        test.status("one", 1, "dreaming");
        test.sessions.ask();
        test.status("one", 1, "sleeping");
        test.list_says("one", PERMISSION);
        test.is("one", State::Unknown);
        assert!(
            test.sessions.has_questions(),
            "The new status is asked about"
        );
        test.sessions.ask();
        test.list_says("one", PERMISSION);
        test.is("one", PERMISSION);
    }

    #[test]
    fn what_the_list_says_of_another_session_does_not_count() {
        let mut test = Test::new(runs);
        test.status("new", 1, "dreaming");
        test.sessions.ask();
        test.list_says("old", State::Idle);
        test.is("new", State::Unknown);
    }

    #[test]
    fn the_list_is_asked_once_until_something_changes() {
        let mut test = Test::new(started_at_7);
        for (listed, status) in [("another", "busy"), ("another", "dreaming")] {
            test.status("one", 8, status);
            assert!(test.sessions.has_questions());
            test.sessions.ask();
            test.list_says(listed, State::Idle);
            assert!(!test.sessions.has_questions());
            assert_eq!(test.all(), []);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_file_that_cannot_be_read_is_read_again_until_it_can() {
        let mut test = Test::new(runs);
        test.status("one", 1, "idle");
        test.write("{");
        let began = Instant::now();
        let mut looks = Vec::new();
        while began.elapsed() < Duration::from_mins(1) {
            let next = test.sessions.next_doubt().unwrap();
            tokio::time::sleep_until(next).await;
            test.sessions.settle_doubts(next);
            looks.push(began.elapsed());
            test.is("one", State::Unknown);
            assert_eq!(test.sessions.has_questions(), looks.len() == 1);
            test.sessions.ask();
            test.sessions.hear_nothing();
        }
        assert!(looks.len() > 5, "{looks:?}");
        assert!(looks[1] < Duration::from_millis(500), "{looks:?}");
        // Nobody says that it can be read now: the test does not call `look_at`.
        let whole = r#"{"sessionId": "one", "procStart": "1", "status": "waiting"}"#;
        fs::write(test.folder.path().join(file_name(PID)), whole).unwrap();
        let next = test.sessions.next_doubt().unwrap();
        assert!(next <= Instant::now() + HEARTBEAT_EVERY);
        test.sessions.settle_doubts(next);
        test.is("one", State::Waiting(None));
        assert_eq!(test.sessions.next_doubt(), None);
    }

    impl Test {
        /// Nobody watched for a while, and now somebody does again.
        fn is_watched_again(&mut self) {
            assert!(self.sessions.look_at_all().unwrap());
        }
    }

    #[test]
    fn after_a_gap_a_process_that_got_the_number_of_a_dead_one_is_no_session() {
        static BEGAN: AtomicU64 = AtomicU64::new(7);
        fn find(_pid: u32, started: Option<u64>) -> Found {
            let began = BEGAN.load(Ordering::Relaxed);
            if started.is_none_or(|started| started == began) {
                Found::Runs {
                    handle: None,
                    began: Some(began),
                }
            } else {
                Found::Another
            }
        }

        // One whose file says when it started, one that the list vouched for, and one whose file does not say it.
        for file in [
            r#"{"sessionId": "one", "procStart": "7", "status": "waiting"}"#,
            r#"{"sessionId": "one", "procStart": "8", "status": "waiting"}"#,
            r#"{"sessionId": "one", "status": "waiting"}"#,
        ] {
            BEGAN.store(7, Ordering::Relaxed);
            let mut test = Test::new(find);
            test.write(file);
            test.sessions.ask();
            test.list_says("one", State::Waiting(None));
            test.is("one", State::Waiting(None));
            test.is_watched_again();
            test.is("one", State::Waiting(None));

            BEGAN.store(9, Ordering::Relaxed);
            test.is_watched_again();
            assert_eq!(test.all(), [], "{file}");
            test.sessions.ask();
            test.sessions.hear(Vec::new());
            test.is_watched_again();
            assert_eq!(test.all(), [], "The list does not name it: {file}");
            // The other process runs a session as well, and now it writes the file.
            test.status("two", 9, "idle");
            test.is("two", State::Idle);
        }
    }

    #[test]
    fn one_that_the_system_says_nothing_about_is_unknown_until_it_does() {
        static SAYS: AtomicBool = AtomicBool::new(false);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            if SAYS.load(Ordering::Relaxed) {
                RUNS
            } else {
                Found::Unsure
            }
        }

        let mut test = Test::new(find);
        test.status("one", 1, "waiting");
        test.is("one", State::Unknown);
        SAYS.store(true, Ordering::Relaxed);
        test.sessions.look_at_unwaited();
        test.is("one", State::Waiting(None));
        SAYS.store(false, Ordering::Relaxed);
        test.is_watched_again();
        test.is("one", State::Unknown);
    }

    #[test]
    fn what_a_session_did_before_a_gap_does_not_count_after_it() {
        let mut test = Test::new(runs);
        test.status("one", 1, "waiting");
        test.write("{");
        test.is("one", State::Waiting(None));
        test.sessions.lose_sight();
        test.is_watched_again();
        test.is("one", State::Unknown);
    }

    #[test]
    fn a_file_without_a_start_counts_again_when_it_changes_or_the_list_names_it() {
        static BEGAN: AtomicU64 = AtomicU64::new(7);
        fn find(_pid: u32, _started: Option<u64>) -> Found {
            Found::Runs {
                handle: None,
                began: Some(BEGAN.load(Ordering::Relaxed)),
            }
        }

        let file = |status: &str| format!(r#"{{"sessionId": "one", "status": "{status}"}}"#);
        let mut test = Test::new(find);
        test.write(&file("waiting"));
        test.is("one", State::Waiting(None));
        BEGAN.store(8, Ordering::Relaxed);
        test.is_watched_again();
        assert_eq!(test.all(), []);
        test.sessions.ask();
        test.list_says("one", State::Idle);
        test.is("one", State::Waiting(None));

        BEGAN.store(9, Ordering::Relaxed);
        test.is_watched_again();
        assert_eq!(test.all(), []);
        test.write(&file("busy"));
        test.is("one", State::Working);
    }
}
