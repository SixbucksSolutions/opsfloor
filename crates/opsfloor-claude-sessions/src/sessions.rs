//! What is known of each process that runs a session, and what that says about the sessions.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind},
    path::PathBuf,
    time::Duration,
};

use opsfloor_core::source::{AgentKind, Facts, State};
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
    started: Option<u64>,
    session: String,
    folder: Option<String>,
    open_url: Option<String>,
    state: State,
    /// The start in its file is not that of the process, and the list says that it runs all the same. Then the number has to do.
    is_vouched_for: bool,
    /// Whether the system tells us when it ends.
    is_waited_for: bool,
}

/// Why the file of a process says nothing right now. It gets some time before that counts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Doubt {
    /// It is not there.
    Missing,
    /// It is there, and holds no status that can be read.
    Unclear,
}

impl Doubt {
    const fn passes_within(self) -> Duration {
        match self {
            Self::Missing => CLOSES_WITHIN,
            Self::Unclear => SETTLES_WITHIN,
        }
    }
}

/// How the wait for the end of a process went, and which one it was.
type EndOf = (u32, u64, Waited);

/// All processes that run a session on this machine.
#[derive(Debug)]
pub(crate) struct Sessions {
    /// Where the status files are.
    folder: PathBuf,
    programs: BTreeMap<u32, Program>,
    /// The files that say nothing, and until when they have time.
    doubts: BTreeMap<u32, (Doubt, Instant)>,
    /// Those whose time is up, or whose status we do not know. The list has to be asked about them.
    unsure: BTreeSet<u32>,
    /// Those that the list was asked about.
    asked: BTreeSet<u32>,
    /// What each process did when the list was asked.
    states_when_asked: BTreeMap<u32, State>,
    ends: JoinSet<EndOf>,
    next_token: u64,
}

impl Sessions {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            programs: BTreeMap::new(),
            doubts: BTreeMap::new(),
            unsure: BTreeSet::new(),
            asked: BTreeSet::new(),
            states_when_asked: BTreeMap::new(),
            ends: JoinSet::new(),
            next_token: 0,
        }
    }

    /// Reads every file. A process whose file is not there stays, and its file counts as missing.
    pub(crate) fn look_at_all(&mut self) -> io::Result<()> {
        let mut all: BTreeSet<u32> = self.programs.keys().copied().collect();
        match fs::read_dir(&self.folder) {
            Ok(files) => {
                for file in files {
                    all.extend(process_of(&file?.path()));
                }
            }
            Err(why) if why.kind() == ErrorKind::NotFound => {}
            Err(why) => return Err(why),
        }
        for pid in all {
            self.look_at(pid);
        }
        Ok(())
    }

    /// Reads the file of a process after it changed.
    pub(crate) fn look_at(&mut self, pid: u32) {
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

    /// When a file has had its time. `None` when none has to be looked at again.
    pub(crate) fn next_doubt(&self) -> Option<Instant> {
        self.doubts.values().map(|(_, until)| *until).min()
    }

    /// Looks once more at each file that has had its time. One that still says nothing leaves its session `unknown`.
    pub(crate) fn settle_doubts(&mut self, now: Instant) {
        let due: Vec<u32> = self
            .doubts
            .iter()
            .filter(|(_, (_, until))| *until <= now)
            .map(|(pid, _)| *pid)
            .collect();
        for pid in due {
            self.doubts.remove(&pid);
            match self.read(pid) {
                Reading::Clear(record) if !record.is_here => {}
                Reading::Clear(record) => self.believe(pid, record),
                nothing => {
                    if let Some(program) = self.programs.get_mut(&pid) {
                        program.state = State::Unknown;
                    }
                    // The list is made of the files, so it has nothing about one that is not there.
                    if nothing == Reading::Unclear {
                        self.unsure.insert(pid);
                    }
                }
            }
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

    /// The list has something about a process that we asked about. What can be read in its file still wins.
    fn hear_of_unsure(&mut self, entry: Listed) {
        let (pid, listed) = (entry.pid, entry.state);
        match self.read(pid) {
            Reading::Clear(record) => {
                let is_same = record.session == entry.session;
                match record.state {
                    Some(state) if state != State::Unknown => self.set(pid, record, state, is_same),
                    _ if is_same => self.set(pid, record, listed, true),
                    // The process goes on with another session by now.
                    _ => {}
                }
            }
            Reading::Unclear => {
                let record = record_of(entry, self.programs.get(&pid));
                self.set(pid, record, listed, true);
            }
            Reading::Missing => {}
        }
    }

    /// Waits for the next process that ends. It never comes back while there is none.
    pub(crate) async fn next_end(&mut self) -> Option<EndOf> {
        match self.ends.join_next().await {
            Some(Ok(end)) => Some(end),
            Some(Err(_broken)) => None,
            None => std::future::pending().await,
        }
    }

    /// Takes in how such a wait went. `None` is one that broke, and it could be any.
    pub(crate) fn end(&mut self, end: Option<EndOf>) {
        let Some((pid, token, waited)) = end else {
            for program in self.programs.values_mut() {
                program.is_waited_for = false;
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
                program.is_waited_for = false;
                warn_of_unwaited(pid);
            }
        }
    }

    /// Looks at each process whose end the system does not tell us. This alone is asked on a timer, and is there for the case that
    /// the system refuses, such as when a program may not open more files.
    pub(crate) fn look_at_unwaited(&mut self) {
        let unwaited: Vec<_> = self
            .programs
            .iter()
            .filter(|(_, program)| !program.is_waited_for)
            .map(|(pid, program)| (*pid, program.token, program.started))
            .collect();
        for (pid, token, started) in unwaited {
            match find(pid, started) {
                Found::Ended | Found::Another => self.forget(pid),
                Found::Runs(handle) => {
                    let is_waited_for = self.wait_for(pid, token, handle);
                    if let Some(program) = self.programs.get_mut(&pid) {
                        program.is_waited_for = is_waited_for;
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
                state: Some(program.state),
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

    /// Takes over what a file says. The list is asked about a status that we do not know.
    fn believe(&mut self, pid: u32, record: Record) {
        self.doubts.remove(&pid);
        let state = record.state.unwrap_or(State::Unknown);
        if state == State::Unknown {
            self.unsure.insert(pid);
        }
        self.set(pid, record, state, false);
    }

    /// `is_listed` says that the list names this session for this process.
    fn set(&mut self, pid: u32, record: Record, state: State, is_listed: bool) {
        let known = self
            .programs
            .get(&pid)
            .filter(|program| program.is_vouched_for || program.started == record.started)
            .map(|program| (program.token, program.is_vouched_for, program.is_waited_for));
        let (token, is_vouched_for, is_waited_for) = if let Some(known) = known {
            known
        } else {
            let mut found = find(pid, record.started);
            let is_vouched_for = is_listed && matches!(found, Found::Another);
            if is_vouched_for {
                found = find(pid, None);
            }
            match found {
                // A file that a killed program left, or one that ends right now.
                Found::Ended => {
                    self.unsure.remove(&pid);
                    return;
                }
                // Most likely such a file too, and its number is used again. But if a new version of Claude Code writes the start
                // in another way, every session would be missing, and that would look calm. So the list has to say.
                Found::Another => {
                    if !is_listed {
                        self.unsure.insert(pid);
                    }
                    return;
                }
                Found::Runs(handle) => {
                    let token = self.next_token;
                    self.next_token += 1;
                    let is_waited_for = self.wait_for(pid, token, handle);
                    if !is_waited_for {
                        warn_of_unwaited(pid);
                    }
                    (token, is_vouched_for, is_waited_for)
                }
            }
        };
        self.programs.insert(
            pid,
            Program {
                token,
                started: record.started.filter(|_| !is_vouched_for),
                is_vouched_for,
                session: record.session,
                folder: record.folder,
                open_url: record.open_url,
                state,
                is_waited_for,
            },
        );
    }

    /// Says whether the system will tell us.
    fn wait_for(&mut self, pid: u32, token: u64, handle: Option<Handle>) -> bool {
        handle.is_some_and(|handle| {
            self.ends
                .spawn(async move { (pid, token, ended(handle).await) });
            true
        })
    }

    fn forget(&mut self, pid: u32) {
        self.programs.remove(&pid);
        self.doubts.remove(&pid);
        self.unsure.remove(&pid);
        self.asked.remove(&pid);
    }
}

fn warn_of_unwaited(pid: u32) {
    warn!(
        pid,
        "The system does not tell when this session's process ends, so each heartbeat looks for it"
    );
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
