//! What Claude Code's records say about the sessions that run now.
//!
//! | Where, under `~/.claude` | What is read there |
//! |---|---|
//! | `sessions/<pid>.json` | Which program runs which session, its folder and title |
//! | `projects/<folder>/<session>.jsonl` | The session's model, effort, speed and commands, who started it, and the end of its subagents' commands |
//! | `projects/<folder>/<session>/subagents/agent-<id>.meta.json` | That a subagent is there, its parent, title and end |
//! | `projects/<folder>/<session>/subagents/agent-<id>.jsonl` | The subagent's model, effort, speed, folder and commands |
//!
//! Each change goes the same way: look at the files that changed, watch the folders that matter now, make the facts of every agent
//! anew, and report those that are different. So what is reported never depends on the order in which the news came.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, Metadata},
    io::ErrorKind,
    mem,
    path::{Path, PathBuf},
};

use jiff::{SignedDuration, Timestamp};
use notify::RecursiveMode;
use opsfloor_core::{
    agent::{AgentKey, Kind, ParentFrom},
    source::{AgentKind, Facts, Parent, Report, State},
};

use crate::{
    ProjectOf, Running,
    chat_file::ChatFile,
    lines::Moment,
    note::Note,
    origin::{self, Origin, Past},
    programs::Program,
    watches::{News, Watches},
};

/// Why the records are looked at.
#[derive(Debug)]
pub(crate) enum Look {
    /// To read everything, for the first time or anew.
    All,
    /// The system noticed something.
    News(News),
    /// Some file could not be read the last time.
    Again,
    /// Time has passed. This is an exemption from the rule that news is pushed: `opsfloor-claude-sessions` waits for the end of each
    /// program and says so at once, and the floor drops its subagents then. So this only catches what is left.
    Tick,
}

/// When a file was last written, and its length.
type Version = (Option<Timestamp>, u64);

/// A subagent, by its two files.
#[derive(Debug, Default)]
struct Subagent {
    note: Note,
    /// Which version of its note was read.
    noted: Option<Version>,
    file: ChatFile,
}

impl Subagent {
    /// When either of its files was last written.
    fn written(&self) -> Option<Timestamp> {
        self.noted
            .and_then(|(written, _)| written)
            .max(self.file.written)
    }

    /// Whether its files say that it can still run, under a program that has run since then.
    fn is_open(&self, since: Option<Timestamp>) -> bool {
        // A subagent whose program was killed has no recorded end. Its files are older than the session's next program.
        !self.note.finished && since.is_some_and(|since| self.written() >= Some(since))
    }
}

/// A session, by its chat's file and its subagents.
#[derive(Debug, Default)]
struct Chat {
    /// The folder under `projects` with the chat's file, once it is there.
    home: Option<PathBuf>,
    file: ChatFile,
    subagents: BTreeMap<String, Subagent>,
}

impl Chat {
    /// Whether a task or the call that began it is over, as the session's file or that of a subagent says.
    fn has_ended(&self, id: &str) -> bool {
        self.file.said.ended(id).is_some()
            || self
                .subagents
                .values()
                .any(|subagent| subagent.file.said.ended(id).is_some())
    }

    /// Whether a subagent works now.
    fn works(&self, id: &str, subagent: &Subagent, since: Option<Timestamp>) -> bool {
        // When a session comes back in a program that was there before, only this tells that its old subagents are over
        let ended = self.file.said.ended(id);
        subagent.is_open(since)
            && !subagent.file.said.stopped
            && ended.is_none_or(|ended| subagent.written() > Some(ended))
    }
}

/// How much earlier than the status file Claude Code may write what belongs to a session that comes into a running program. After
/// `/clear`, the note of a subagent that runs on was 3 ms apart from it. Tried on 2026-12-29.
const TOGETHER: SignedDuration = SignedDuration::from_secs(1);

/// How a session came into a program that had another one before. `/clear` and `/resume` do that, and leave `startedAt` as it was.
#[derive(Clone, Debug)]
struct Joined {
    since: Timestamp,
    /// The commands in the background that the session before it left. They run on, and tell this session of their end.
    commands: BTreeSet<String>,
    /// The session before it, as where it comes from. It counts until the session's own file says something. After `/clear`, that is
    /// a few milliseconds later, and `/resume` goes to a session whose file is full.
    origin: Origin,
}

/// A session that runs, by its programs. Two of them can have the same chat open.
#[derive(Clone, Copy, Debug)]
struct Session<'programs> {
    /// The one that started last.
    program: &'programs Program,
    /// Since when a program of it has run without a break.
    since: Option<Timestamp>,
    /// Since when it has been in such a program. What is older belongs to a program that is gone.
    joined: Option<Timestamp>,
    idle: bool,
    waiting: bool,
}

/// What a session was before a `/clear`, by its old chat's file. That file is read once, since nothing writes into it anymore.
#[derive(Debug)]
struct Earlier {
    origin: Origin,
    began: Option<Timestamp>,
}

/// All that is known now, and what was reported of it.
pub(crate) struct Records {
    sessions: PathBuf,
    projects: PathBuf,
    project_of: ProjectOf,
    running: Running,
    watches: Watches,
    /// By their files.
    programs: BTreeMap<PathBuf, Program>,
    /// By the program's file.
    joined: BTreeMap<PathBuf, Joined>,
    /// The numbers of those that run.
    alive: BTreeSet<u32>,
    chats: BTreeMap<String, Chat>,
    /// What the sessions were before. `None` when the file is not there or cannot be read now.
    earlier: BTreeMap<String, Option<Earlier>>,
    /// What each folder's project is.
    known_projects: BTreeMap<PathBuf, Option<String>>,
    /// Whether a program's file changed, so that it has to be found out which of them run.
    unchecked: bool,
    /// Sessions whose chat may be in another folder now.
    moved: BTreeSet<String>,
    /// Files that could not be read, or held half of something.
    unread: BTreeSet<PathBuf>,
    reported: Option<BTreeMap<AgentKey, Facts>>,
}

impl Records {
    pub(crate) fn new(
        root: &Path,
        project_of: ProjectOf,
        running: Running,
        watches: Watches,
    ) -> Self {
        Self {
            sessions: root.join("sessions"),
            projects: root.join("projects"),
            project_of,
            running,
            watches,
            programs: BTreeMap::new(),
            joined: BTreeMap::new(),
            alive: BTreeSet::new(),
            chats: BTreeMap::new(),
            earlier: BTreeMap::new(),
            known_projects: BTreeMap::new(),
            unchecked: false,
            moved: BTreeSet::new(),
            unread: BTreeSet::new(),
            reported: None,
        }
    }

    /// Whether some file has to be looked at again soon.
    pub(crate) fn has_unread(&self) -> bool {
        !self.unread.is_empty()
    }

    /// Whether the system refuses to watch some folder. Then nothing may be reported, and only [`Look::All`] helps.
    pub(crate) const fn is_blind(&self) -> bool {
        self.watches.is_blind()
    }

    /// Looks at the files, and gives what is new since the last time.
    pub(crate) fn look(&mut self, why: Look) -> Vec<Report> {
        let mut paths = BTreeSet::new();
        match why {
            Look::All => self.start_over(&mut paths),
            Look::News(news) if news.missed => self.start_over(&mut paths),
            Look::News(news) => {
                for folder in &news.gone {
                    self.watches.forget(folder);
                }
                paths = news.paths;
            }
            Look::Again => paths = mem::take(&mut self.unread),
            Look::Tick => {
                paths = mem::take(&mut self.unread);
                self.known_projects.clear();
                self.earlier.retain(|_, earlier| earlier.is_some());
                self.unchecked = true;
            }
        }
        // Watching a folder can show that there is more to read and to watch in it
        loop {
            for path in mem::take(&mut paths) {
                self.visit(&path);
            }
            if mem::take(&mut self.unchecked) {
                self.check_programs();
                self.find_moved();
            }
            paths = self.watches.set(&self.folders());
            if paths.is_empty() {
                break;
            }
        }
        if self.is_blind() {
            // Silence makes the agents unknown, and that is true. Once we see again, everything is reported anew
            self.reported = None;
            return Vec::new();
        }
        self.report()
    }

    /// Forgets the chats and the watches, so that all is read again and reported as a whole. Something was missed, and that can be the
    /// end of a watch as well.
    fn start_over(&mut self, paths: &mut BTreeSet<PathBuf>) {
        self.watches.forget_all();
        self.unread.clear();
        // First, while the chats are known: a session can have left commands to the next one in its program
        self.list_programs();
        self.chats.clear();
        self.earlier.clear();
        self.known_projects.clear();
        self.reported = None;
        paths.insert(self.projects.clone());
    }

    /// The folders to watch now. A folder that is not there yet is watched for in the one above it.
    fn folders(&self) -> BTreeMap<PathBuf, RecursiveMode> {
        let mut folders = BTreeMap::new();
        let mut watch = |folder: &Path| {
            if let Some(there) = folder.ancestors().find(|folder| folder.is_dir()) {
                folders.insert(there.to_owned(), RecursiveMode::NonRecursive);
            }
        };
        watch(&self.sessions);
        if cfg!(windows) {
            // While a folder is watched there, no folder above it can be moved, and Claude Code moves those of a chat that goes to
            // another worktree. One watch from the top is in nobody's way, and costs no more.
            watch(&self.projects);
            if let Some(mode) = folders.get_mut(&self.projects) {
                *mode = RecursiveMode::Recursive;
            }
            return folders;
        }
        for (session, chat) in &self.chats {
            if let Some(home) = &chat.home {
                let own = home.join(session);
                watch(home);
                watch(&own.join("subagents"));
            } else {
                watch(&self.projects);
                if let Some(folder) = self.folder_of(session) {
                    watch(&self.projects.join(folder_name(folder)));
                }
            }
        }
        folders
    }

    /// Looks at one file, or at all that matters in one folder.
    fn visit(&mut self, path: &Path) {
        if path == self.sessions {
            self.list_programs();
        } else if path.parent() == Some(&self.sessions) {
            if path.extension().is_some_and(|end| end == "json") {
                self.read_program(path);
            }
        } else if let Ok(inside) = path.strip_prefix(&self.projects) {
            let names: Vec<&str> = inside.iter().filter_map(|name| name.to_str()).collect();
            match *names.as_slice() {
                [] | [_] => self.visit_home(path),
                [_, file] => {
                    let session = file.strip_suffix(".jsonl").unwrap_or(file);
                    if self.chats.contains_key(session) {
                        self.visit_chat(session, path);
                    }
                }
                [_, session, "subagents"] => self.list_subagents(session),
                [_, session, "subagents", file] => {
                    let Some(id) = file.strip_prefix("agent-") else {
                        return;
                    };
                    if let Some(id) = id.strip_suffix(".meta.json") {
                        self.read_note(session, id);
                    } else if let Some(id) = id.strip_suffix(".jsonl") {
                        self.read_subagent(session, id);
                    }
                }
                _ => {}
            }
        }
    }

    /// Something is new in the folder of a project, or in all of them.
    fn visit_home(&mut self, folder: &Path) {
        let here: Vec<String> = self
            .chats
            .iter()
            .filter(|(_, chat)| {
                chat.home
                    .as_ref()
                    .is_none_or(|home| home.starts_with(folder))
            })
            .map(|(session, _)| session.clone())
            .collect();
        for session in here {
            if self.is_at_home(&session) {
                self.read_chat(&session);
                self.list_subagents(&session);
            } else {
                self.find(&session);
            }
        }
    }

    /// A chat's file changed, or the folder with its subagents, or one of them went to another project's folder.
    fn visit_chat(&mut self, session: &str, path: &Path) {
        let home = self
            .chats
            .get(session)
            .and_then(|chat| chat.home.as_deref());
        if home.is_none() || home != path.parent() || !self.is_at_home(session) {
            self.find(session);
        } else if path.extension().is_some() {
            self.read_chat(session);
        } else {
            self.list_subagents(session);
        }
    }

    fn is_at_home(&self, session: &str) -> bool {
        self.chats
            .get(session)
            .and_then(|chat| chat.home.as_ref())
            .is_some_and(|home| chat_file(home, session).is_file())
    }

    /// Where the session's newest program works.
    fn folder_of(&self, session: &str) -> Option<&Path> {
        self.live_sessions()
            .get(session)
            .and_then(|session| session.program.folder.as_deref())
    }

    /// The folder with a chat's file. It is not always the one that is named after the session's folder.
    fn home_of(&self, session: &str) -> Option<PathBuf> {
        let newest = fs::read_dir(&self.projects)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter_map(|home| {
                let about = fs::metadata(chat_file(&home, session)).ok()?;
                Some((about.modified().ok()?, home))
            })
            .max();
        newest.map(|(_, home)| home)
    }

    /// Finds the folder with a chat's file, and reads all of it.
    fn find(&mut self, session: &str) {
        let newest = self.home_of(session);
        let Some(chat) = self.chats.get_mut(session) else {
            return;
        };
        let Some(home) = newest else {
            // What it said until now stays, until it is there again
            chat.home = None;
            return;
        };
        if chat.home.as_ref() != Some(&home) {
            *chat = Chat {
                home: Some(home),
                ..Chat::default()
            };
        }
        self.read_chat(session);
        self.list_subagents(session);
    }

    /// Looks for the chats that may have moved, and again for those that have no file yet. A chat gets one with its first question.
    fn find_moved(&mut self) {
        let mut sessions = mem::take(&mut self.moved);
        let missing = self.chats.iter().filter(|(_, chat)| chat.home.is_none());
        sessions.extend(missing.map(|(session, _)| session.clone()));
        for session in sessions {
            self.find(&session);
        }
    }

    fn list_programs(&mut self) {
        let files: BTreeSet<PathBuf> = fs::read_dir(&self.sessions)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| file.extension().is_some_and(|end| end == "json"))
            .collect();
        self.programs.retain(|file, _| files.contains(file));
        self.joined.retain(|file, _| files.contains(file));
        self.unchecked = true;
        for file in files {
            self.read_program(&file);
        }
    }

    fn read_program(&mut self, file: &Path) {
        match fs::read(file) {
            Ok(text) => {
                let Some(program) = Program::from_json(&text) else {
                    self.unread.insert(file.to_owned());
                    return;
                };
                if let Some(folder) = &program.folder {
                    self.known_projects.remove(folder);
                }
                // A chat goes to another project's folder when its session goes to another worktree
                let before = self.programs.get(file).cloned();
                let before = before.as_ref();
                if before.is_some_and(|before| before.folder != program.folder) {
                    self.moved.insert(program.session.clone());
                }
                if before.is_some_and(|before| before.started_at != program.started_at) {
                    self.joined.remove(file);
                } else if let Some(before) =
                    before.filter(|before| before.session != program.session)
                {
                    let when = written(file).unwrap_or_else(Timestamp::now);
                    let joined = Joined {
                        since: when.checked_sub(TOGETHER).unwrap_or(when),
                        commands: self.left_running(file, &before.session),
                        origin: Origin::cleared(&before.session),
                    };
                    self.joined.insert(file.to_owned(), joined);
                }
                self.programs.insert(file.to_owned(), program);
                self.unchecked = true;
            }
            Err(why) if why.kind() == ErrorKind::NotFound => {
                self.programs.remove(file);
                self.joined.remove(file);
                self.unchecked = true;
            }
            Err(_busy) => {
                self.unread.insert(file.to_owned());
            }
        }
    }

    /// The commands in the background that a session leaves to the next one in the same program.
    fn left_running(&mut self, program: &Path, session: &str) -> BTreeSet<String> {
        // Its last lines may not have been noticed yet
        self.read_chat(session);
        let Some(chat) = self.chats.get(session) else {
            return BTreeSet::new();
        };
        let since = self
            .live_sessions()
            .get(session)
            .and_then(|session| session.joined);
        let own = chat.file.said.in_background(since);
        let inherited = self
            .joined
            .get(program)
            .into_iter()
            .flat_map(|joined| joined.commands.iter().map(String::as_str));
        own.chain(inherited)
            .filter(|task| !chat.has_ended(task))
            .map(str::to_owned)
            .collect()
    }

    /// Finds out which programs run, and forgets the chats of the others.
    fn check_programs(&mut self) {
        let programs: Vec<Program> = self.programs.values().cloned().collect();
        if let Some(alive) = (self.running)(&programs) {
            self.alive = alive;
        }
        let live: BTreeSet<String> = self
            .live_sessions()
            .into_keys()
            .map(str::to_owned)
            .collect();
        self.chats.retain(|session, _| live.contains(session));
        for session in live {
            self.chats.entry(session).or_default();
        }
    }

    fn live_sessions(&self) -> BTreeMap<&str, Session<'_>> {
        let mut sessions = BTreeMap::<&str, Session<'_>>::new();
        for (file, program) in self
            .programs
            .iter()
            .filter(|(_, program)| self.alive.contains(&program.pid))
        {
            let since = program.started_at;
            let joined = self.joined.get(file).map(|joined| joined.since).max(since);
            sessions
                .entry(&program.session)
                .and_modify(|session| {
                    session.since = session.since.min(since);
                    session.joined = session.joined.min(joined);
                    session.idle &= program.idle;
                    session.waiting |= program.waiting;
                    if program.started_at > session.program.started_at {
                        session.program = program;
                    }
                })
                .or_insert(Session {
                    program,
                    since,
                    joined,
                    idle: program.idle,
                    waiting: program.waiting,
                });
        }
        sessions
    }

    fn joined(&self, session: &str) -> Option<Timestamp> {
        self.live_sessions().get(session)?.joined
    }

    fn read_chat(&mut self, session: &str) {
        let Some(chat) = self.chats.get_mut(session) else {
            return;
        };
        let Some(home) = &chat.home else {
            return;
        };
        let file = chat_file(home, session);
        if chat.file.read(&file).is_err() {
            self.unread.insert(file);
        }
    }

    fn list_subagents(&mut self, session: &str) {
        let Some(folder) = self.subagents_folder(session) else {
            return;
        };
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let id = name
                .to_str()
                .and_then(|name| name.strip_prefix("agent-")?.strip_suffix(".meta.json"));
            let Some(id) = id else {
                continue;
            };
            // Windows notices a change of the folder with each new note in it, and a long chat has hundreds of them
            let known = self
                .chats
                .get(session)
                .and_then(|chat| chat.subagents.get(id));
            let is_same = known.is_some_and(|known| {
                known.noted.is_some()
                    && entry.metadata().ok().map(|about| version(&about)) == known.noted
            });
            if !is_same {
                self.read_note(session, id);
            } else if known.is_some_and(|known| !known.note.finished) {
                self.read_subagent(session, id);
            }
        }
    }

    fn subagents_folder(&self, session: &str) -> Option<PathBuf> {
        let home = self.chats.get(session)?.home.as_ref()?;
        Some(home.join(session).join("subagents"))
    }

    fn read_note(&mut self, session: &str, id: &str) {
        let Some(folder) = self.subagents_folder(session) else {
            return;
        };
        let path = folder.join(format!("agent-{id}.meta.json"));
        let Some(chat) = self.chats.get_mut(session) else {
            return;
        };
        // Before the text: when it changes in between, it is read once more
        let noted = fs::metadata(&path).ok().map(|about| version(&about));
        match fs::read(&path) {
            Ok(text) => {
                let Some(note) = Note::from_json(&text) else {
                    self.unread.insert(path);
                    return;
                };
                let subagent = chat.subagents.entry(id.to_owned()).or_default();
                subagent.note = note;
                subagent.noted = noted;
                self.read_subagent(session, id);
            }
            Err(why) if why.kind() == ErrorKind::NotFound => {
                chat.subagents.remove(id);
            }
            Err(_busy) => {
                self.unread.insert(path);
            }
        }
    }

    /// Reads a subagent's own file, unless it is over: a long chat has hundreds of those.
    fn read_subagent(&mut self, session: &str, id: &str) {
        let since = self.joined(session);
        let Some(folder) = self.subagents_folder(session) else {
            return;
        };
        let path = folder.join(format!("agent-{id}.jsonl"));
        let Some(subagent) = self
            .chats
            .get_mut(session)
            .and_then(|chat| chat.subagents.get_mut(id))
        else {
            // Its note is not there yet, and brings us here again
            return;
        };
        subagent.file.written = written(&path).or(subagent.file.written);
        if !subagent.is_open(since) {
            return;
        }
        match subagent.file.read(&path) {
            Err(why) if why.kind() != ErrorKind::NotFound => {
                self.unread.insert(path);
            }
            _ => {}
        }
    }

    /// What is known of where a chat comes from, whether it runs or is what a running one was before.
    fn past_of(&self, chat: &str) -> Option<Past<'_>> {
        if let Some(Chat { file, .. }) = self.chats.get(chat) {
            let is_new = file.said.began.is_none() && file.said.origin == Origin::default();
            let joined = self
                .programs
                .iter()
                .filter(|(_, program)| is_new && program.session == chat)
                .find_map(|(file, _)| self.joined.get(file));
            if let Some(Joined { origin, .. }) = joined {
                return Some(Past {
                    origin,
                    began: None,
                });
            }
            return Some(Past {
                origin: &file.said.origin,
                began: file.said.began,
            });
        }
        let Earlier { origin, began } = self.earlier.get(chat)?.as_ref()?;
        Some(Past {
            origin,
            began: *began,
        })
    }

    /// Reads what the running sessions were before, as far back as their files go, and forgets what nobody was anymore.
    fn read_earlier(&mut self) {
        loop {
            let needed: BTreeSet<String> = self
                .chats
                .keys()
                .flat_map(|chat| origin::selves(chat, |one| self.past_of(one)))
                .filter(|one| !self.chats.contains_key(*one))
                .map(str::to_owned)
                .collect();
            self.earlier.retain(|one, _| needed.contains(one));
            let new: Vec<String> = needed
                .into_iter()
                .filter(|one| !self.earlier.contains_key(one))
                .collect();
            if new.is_empty() {
                return;
            }
            for one in new {
                let mut file = ChatFile::default();
                let read = self
                    .home_of(&one)
                    .and_then(|home| file.read(&chat_file(&home, &one)).ok());
                let earlier = read.map(|()| Earlier {
                    origin: file.said.origin,
                    began: file.said.began,
                });
                self.earlier.insert(one, earlier);
            }
        }
    }

    /// What is different from the last report.
    fn report(&mut self) -> Vec<Report> {
        let mut facts = self.facts();
        let is_new = |facts: &Facts| {
            facts.state.is_some()
                && self
                    .reported
                    .as_ref()
                    .is_none_or(|before| before.get(&facts.key) != Some(facts))
        };
        if facts.values().any(is_new) {
            // Nobody may hear that a subagent works when its program was killed a moment ago
            self.check_programs();
            facts = self.facts();
        }
        let Some(before) = self.reported.replace(facts.clone()) else {
            return vec![Report::Snapshot(facts.into_values().collect())];
        };
        let mut reports = Vec::new();
        for kind in [Kind::Session, Kind::Subagent] {
            let changed = facts
                .iter()
                .filter(|(key, facts)| before.get(*key) != Some(*facts))
                .filter(|(_, facts)| facts.kind.kind() == kind);
            reports.extend(changed.map(|(_, facts)| Report::Changed(Box::new(facts.clone()))));
        }
        for kind in [Kind::Subagent, Kind::Session] {
            let gone = before
                .iter()
                .filter(|(key, _)| !facts.contains_key(*key))
                .filter(|(_, facts)| facts.kind.kind() == kind);
            reports.extend(gone.map(|(key, _)| Report::Gone(key.clone())));
        }
        reports
    }

    /// Everything that is known about every agent that runs now.
    fn facts(&mut self) -> BTreeMap<AgentKey, Facts> {
        self.read_earlier();
        let mut known_projects = mem::take(&mut self.known_projects);
        let mut project_of = |folder: &Path| {
            known_projects
                .entry(folder.to_owned())
                .or_insert_with(|| (self.project_of)(folder))
                .clone()
        };
        let mut all = BTreeMap::new();
        let live = self.live_sessions();
        let parents = origin::parents(&live.keys().copied().collect(), |chat| self.past_of(chat));
        for (id, session) in live {
            let Some(chat) = self.chats.get(id) else {
                continue;
            };
            let commands = |file: &ChatFile, since: Option<Timestamp>, idle: bool| {
                let moment = Moment {
                    since: since?,
                    idle,
                    waiting: session.waiting,
                };
                // Without a file, nobody knows what was called
                file.written?;
                file.said.commands(moment, |id| chat.has_ended(id))
            };
            let key = opsfloor_claude::session(id);
            let said = &chat.file.said;
            let inherited: BTreeSet<&String> = self
                .programs
                .iter()
                .filter(|(_, program)| program.session == id && self.alive.contains(&program.pid))
                .filter_map(|(file, _)| self.joined.get(file))
                .flat_map(|joined| &joined.commands)
                .filter(|task| !chat.has_ended(task))
                .collect();
            let own_commands = commands(&chat.file, session.joined, session.idle);
            all.insert(
                key.clone(),
                Facts {
                    parent: parents.get(id).map(|parent| Parent {
                        key: opsfloor_claude::session(parent),
                        from: ParentFrom::Lab,
                    }),
                    project: session.program.folder.as_deref().and_then(&mut project_of),
                    title: session.program.title.clone(),
                    model: said.model.clone(),
                    effort: said.effort.clone(),
                    speed: said.speed,
                    commands: own_commands.map(|own| {
                        own.saturating_add(u32::try_from(inherited.len()).unwrap_or(u32::MAX))
                    }),
                    ..Facts::new(key.clone(), AgentKind::Session)
                },
            );
            let working = chat
                .subagents
                .iter()
                .filter(|(id, subagent)| chat.works(id, subagent, session.joined));
            for (agent, Subagent { note, file, .. }) in working {
                let own = opsfloor_claude::subagent(id, agent);
                let folder = file.said.folder.clone().or_else(|| note.worktree.clone());
                let parent = note.parent.as_deref().map_or_else(
                    || key.clone(),
                    |parent| opsfloor_claude::subagent(id, parent),
                );
                let answered = file.said.model.is_some();
                let facts = Facts {
                    state: Some(State::Working),
                    parent: Some(Parent {
                        key: parent,
                        from: ParentFrom::Lab,
                    }),
                    model: file.said.model.clone().or_else(|| note.model.clone()),
                    effort: if answered {
                        file.said.effort.clone()
                    } else {
                        note.effort.clone()
                    },
                    // Its note has none, and its session can have another one
                    speed: file.said.speed,
                    project: folder.as_deref().map(Path::new).and_then(&mut project_of),
                    folder,
                    title: note.title.clone(),
                    // One that runs on after `/clear` keeps its commands from before that
                    commands: commands(file, session.since, false),
                    ..Facts::new(
                        own.clone(),
                        AgentKind::Subagent {
                            session: key.clone(),
                        },
                    )
                };
                all.insert(own, facts);
            }
        }
        self.known_projects = known_projects;
        all
    }
}

fn chat_file(home: &Path, session: &str) -> PathBuf {
    home.join(format!("{session}.jsonl"))
}

/// When a file was last written. `None` when it is not there.
fn written(path: &Path) -> Option<Timestamp> {
    version(&fs::metadata(path).ok()?).0
}

fn version(about: &Metadata) -> Version {
    let when = about.modified().ok();
    let when = when.and_then(|when| Timestamp::try_from(when).ok());
    (when, about.len())
}

/// How Claude Code names the folder of a project: each character of the path but letters and digits is a `-`.
fn folder_name(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .encode_utf16()
        .map(|unit| {
            char::from_u32(u32::from(unit))
                .filter(char::is_ascii_alphanumeric)
                .unwrap_or('-')
        })
        .collect()
}

#[cfg(test)]
mod tests;
