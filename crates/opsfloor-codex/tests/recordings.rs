//! Every line of every recording of Codex, and what a person would see after it.
//!
//! The README of `opsfloor-recordings` says what happened in each one, and what a person would call true.

#![expect(
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unreachable,
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]

use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
use opsfloor_codex::{
    opening::Opening,
    read::{self, Prompt, Reader},
    thread::{Sort, Thread, asks_a_person_since},
};
use opsfloor_core::{
    agent::WaitingFor,
    source::{AgentKind, State},
};
use opsfloor_recordings::codex::{self, Change, Event};
use tempfile::TempDir;

/// One thread, as the source of `#0007` has to treat it.
struct Watched {
    reader: Box<dyn Reader>,
    now: Option<Thread>,
}

/// A chat that is played again, one event at a time.
struct Replay {
    root: TempDir,
    /// When the recording began.
    began: Option<Timestamp>,
    threads: BTreeMap<String, Watched>,
    /// Which threads a program has open, and how it came to that.
    open: BTreeMap<String, (bool, Opening)>,
    prompts: Vec<(String, Prompt)>,
    /// The threads that wait for an answer and for no permission, by what Codex's server says. The hook does not run for them.
    asked_a_question: BTreeSet<String>,
}

/// The made-up IDs differ in their last digits.
fn short(id: &str) -> &str {
    id.get(id.len() - 2..).unwrap().trim_start_matches('0')
}

/// The thread that a file is about.
fn thread_of(file: &str) -> Option<String> {
    let name = file.rsplit('/').next()?;
    let name = name
        .strip_suffix(".jsonl")
        .or_else(|| name.strip_suffix(".lock"))?;
    name.get(name.len().checked_sub(36)?..).map(str::to_owned)
}

impl Replay {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            began: None,
            threads: BTreeMap::new(),
            open: BTreeMap::new(),
            prompts: Vec::new(),
            asked_a_question: BTreeSet::new(),
        }
    }

    fn at(&self, event: &Event) -> Timestamp {
        let ms = i64::try_from(event.ms).unwrap();
        self.began.unwrap_or_default() + SignedDuration::from_millis(ms)
    }

    /// Does what one line of the recording says, and reads every file again.
    fn play(&mut self, event: &Event) {
        event.apply(self.root.path()).unwrap();
        let at = self.at(event);
        match &event.change {
            Change::Append { file, line } if file != "session_index.jsonl" => {
                if self.began.is_none() {
                    let written: Timestamp = line["timestamp"].as_str().unwrap().parse().unwrap();
                    let ms = i64::try_from(event.ms).unwrap();
                    self.began = Some(written - SignedDuration::from_millis(ms));
                }
                let id = thread_of(file).unwrap();
                let file = self.root.path().join(file);
                let watched = self.threads.entry(id).or_insert_with(|| Watched {
                    reader: read::open(&file),
                    now: None,
                });
                // One that comes only now says the same as one that saw each line
                let late = read::open(&file).read().unwrap();
                assert_eq!(late, watched.reader.read().unwrap());
            }
            Change::Lock { file, held } => self.lock(file, *held, at),
            Change::Remove { file } => self.lock(file, false, at),
            Change::Status { thread, flags, .. } => {
                if flags.iter().any(|flag| flag == "waitingOnUserInput") {
                    self.asked_a_question.insert(thread.clone());
                } else {
                    self.asked_a_question.remove(thread);
                }
            }
            Change::Asked { thread } if !self.asked_a_question.contains(thread) => {
                self.note(thread, at);
            }
            _ => {}
        }
        for watched in self.threads.values_mut() {
            watched.now = watched.reader.read().unwrap();
        }
    }

    fn lock(&mut self, file: &str, held: bool, at: Timestamp) {
        let (open, opening) = self.open.entry(thread_of(file).unwrap()).or_default();
        if held && !*open {
            opening.opened_at = Some(at);
        } else if *open && !held {
            opening.closed_at = Some(at);
        }
        *open = held;
    }

    /// The hook notes a prompt.
    fn note(&mut self, thread: &str, asked_at: Timestamp) {
        let turn_id = self.threads[thread]
            .now
            .as_ref()
            .and_then(Thread::open_turn)
            .map(|turn| turn.id.clone());
        // A note without its turn has to come to the same
        for turn_id in [turn_id, None] {
            let prompt = Prompt { turn_id, asked_at };
            self.prompts.push((thread.to_owned(), prompt));
        }
    }

    fn needs_permission(&self, id: &str, thread: &Thread) -> bool {
        let mut open = self
            .prompts
            .iter()
            .filter(|(of, _)| of == id)
            .map(|(_, prompt)| {
                let threads = self.threads.values().filter_map(|one| one.now.as_ref());
                asks_a_person_since(id, prompt.asked_at, threads).is_some_and(|asked_at| {
                    let turn_id = prompt.turn_id.clone();
                    let prompt = Prompt { turn_id, asked_at };
                    thread.can_wait_for(asked_at) && !self.threads[id].reader.is_over(&prompt)
                })
            });
        let mut needs = false;
        while let (Some(with_turn), Some(without)) = (open.next(), open.next()) {
            assert_eq!(with_turn, without);
            needs |= with_turn;
        }
        needs
    }

    /// Each agent on the list, by the rules of the contract, and what it does.
    fn seen(&self) -> BTreeMap<String, String> {
        let mut seen = BTreeMap::new();
        for (id, watched) in &self.threads {
            let (open, opening) = self.open.get(id).copied().unwrap_or_default();
            let Some(mut thread) = watched.now.clone().filter(|_| open) else {
                continue;
            };
            if let Some(moment) = opening.turns_over_before() {
                thread.end_turns_from_before(moment);
            }
            let Some(facts) = thread.facts(None) else {
                continue;
            };
            let does = match facts.state {
                _ if self.needs_permission(id, &thread) => "needs permission",
                Some(State::Working) => "works",
                Some(State::Idle) => "idle",
                Some(State::Waiting(Some(WaitingFor::Answer))) => "asks",
                _ => unreachable!(),
            };
            let who = match facts.kind {
                AgentKind::Session => "chat",
                AgentKind::Subagent { .. } => "subagent",
            };
            seen.insert(id.clone(), format!("{who} {} {does}", short(id)));
        }
        seen
    }
}

/// A recording, the calls behind which the hook noted a prompt, and its [`story`].
type Story = (&'static str, &'static [usize], &'static [&'static str]);

/// Checked by hand on 2026-12-30 against what the README says of each recording. It leaves out what no file says:
///
/// - In `allowed` the person had answered at 25, and in the other ones with a prompt one or two lines before it shows.
/// - In `question-waits` an older model waits for an answer from 26 to 30, and that looks like a command that runs.
const STORIES: &[Story] = &[
    (
        "allowed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 needs permission",
            "27 chat 1 works",
            "39 chat 1 idle",
            "41 chat 1 leaves",
        ],
    ),
    (
        "allowed-soon",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 needs permission",
            "28 chat 1 works",
            "35 chat 1 idle",
            "37 chat 1 leaves",
        ],
    ),
    (
        "asks-anyway",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "22 chat 1 needs permission",
            "26 chat 1 works",
            "33 chat 1 idle",
            "35 chat 1 leaves",
        ],
    ),
    (
        "compressed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 idle",
            "26 chat 1 leaves",
            "36 chat 1 idle",
            "40 chat 1 leaves",
        ],
    ),
    (
        "denied",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 needs permission",
            "28 chat 1 works",
            "34 chat 1 idle",
            "37 chat 1 leaves",
        ],
    ),
    (
        "exec",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "27 chat 1 idle",
            "28 chat 1 leaves",
        ],
    ),
    (
        "fast",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "23 chat 1 idle",
            "26 chat 1 leaves",
        ],
    ),
    (
        "interrupted",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "26 chat 1 idle",
            "29 chat 1 works",
            "40 chat 1 idle",
            "42 chat 1 leaves",
        ],
    ),
    (
        "killed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "23 subagent 13 works",
            "48 chat 1 leaves",
            "49 subagent 13 leaves",
            "52 chat 1 idle",
            "56 chat 1 works",
            "69 chat 1 idle",
            "71 chat 1 leaves",
        ],
    ),
    (
        "question",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "22 chat 1 asks",
            "39 chat 1 works",
            "44 chat 1 idle",
            "47 chat 1 leaves",
        ],
    ),
    (
        "question-closed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 asks",
            "35 chat 1 leaves",
            "39 chat 1 asks",
            "42 chat 1 leaves",
        ],
    ),
    (
        "question-ignored",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "20 chat 1 asks",
            "37 chat 1 works",
            "43 chat 1 idle",
            "45 chat 1 leaves",
        ],
    ),
    (
        "question-steered",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "20 chat 1 asks",
            "30 chat 1 works",
            "41 chat 1 idle",
            "43 chat 1 leaves",
        ],
    ),
    (
        "question-stopped",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "24 chat 1 asks",
            "35 chat 1 idle",
            "37 chat 1 leaves",
        ],
    ),
    (
        "question-waits",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "39 chat 1 idle",
            "42 chat 1 leaves",
        ],
    ),
    (
        "refused",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "48 chat 1 idle",
            "52 chat 1 works",
            "80 chat 1 idle",
            "82 chat 1 leaves",
        ],
    ),
    (
        "renamed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "25 chat 1 idle",
            "31 chat 1 works",
            "45 chat 1 idle",
            "48 chat 1 leaves",
        ],
    ),
    (
        "resumed",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "23 chat 1 idle",
            "26 chat 1 leaves",
            "30 chat 1 idle",
            "34 chat 1 works",
            "46 chat 1 idle",
            "48 chat 1 leaves",
        ],
    ),
    (
        "reviewed",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "45 chat 1 idle",
            "48 chat 1 leaves",
        ],
    ),
    (
        "standard",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "24 chat 1 idle",
            "26 chat 1 leaves",
        ],
    ),
    (
        "subagent-asks",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "41 subagent 13 works",
            "60 subagent 13 needs permission",
            "64 subagent 13 works",
            "71 subagent 13 leaves",
            "82 chat 1 idle",
            "85 chat 1 leaves",
        ],
    ),
    (
        "subagent-asks-anyway",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "27 subagent 12 works",
            "49 subagent 12 needs permission",
            "53 subagent 12 works",
            "66 subagent 12 leaves",
            "71 chat 1 idle",
            "74 chat 1 leaves",
        ],
    ),
    (
        "subagent-message",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "46 subagent 14 works",
            "95 subagent 14 leaves",
            "100 chat 1 idle",
            "103 chat 1 leaves",
        ],
    ),
    (
        "subagent-reviewed",
        &[],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "60 subagent 20 works",
            "104 subagent 20 leaves",
            "115 chat 1 idle",
            "118 chat 1 leaves",
        ],
    ),
    (
        "subagents",
        &[],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "42 subagent 13 works",
            "91 subagent 25 works",
            "120 subagent 25 leaves",
            "128 subagent 13 leaves",
            "140 chat 1 idle",
            "143 chat 1 works",
            "151 subagent 13 works",
            "165 subagent 13 leaves",
            "178 chat 1 idle",
            "181 chat 1 leaves",
        ],
    ),
    (
        "reviewed",
        &[20],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "20 chat 1 needs permission",
            "22 chat 1 works",
            "45 chat 1 idle",
            "48 chat 1 leaves",
        ],
    ),
    (
        "refused",
        &[22, 58],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "22 chat 1 needs permission",
            "25 chat 1 works",
            "48 chat 1 idle",
            "52 chat 1 works",
            "58 chat 1 needs permission",
            "61 chat 1 works",
            "80 chat 1 idle",
            "82 chat 1 leaves",
        ],
    ),
    (
        "subagent-reviewed",
        &[74],
        &[
            "5 chat 1 idle",
            "6 chat 1 works",
            "60 subagent 20 works",
            "74 subagent 20 needs permission",
            "76 subagent 20 works",
            "104 subagent 20 leaves",
            "115 chat 1 idle",
            "118 chat 1 leaves",
        ],
    ),
    (
        "exec",
        &[18],
        &[
            "4 chat 1 idle",
            "5 chat 1 works",
            "27 chat 1 idle",
            "28 chat 1 leaves",
        ],
    ),
];

/// What changes for a person, with the number of the line. Behind each line that is not named, all is as before it.
///
/// `noted` are calls right behind which the hook noted a prompt. Codex's server says nothing of these, since nobody was asked: the hook runs before
/// the reviewer too.
fn story(name: &str, noted: &[usize]) -> Vec<String> {
    let mut replay = Replay::new();
    let mut before = BTreeMap::new();
    let mut story = Vec::new();
    for (number, event) in (1..).zip(codex::load(name).unwrap()) {
        replay.play(&event);
        if noted.contains(&number) {
            let Change::Append { file, .. } = &event.change else {
                panic!("Line {number} of {name} is no call");
            };
            let at = replay.at(&event) + SignedDuration::from_millis(10);
            replay.note(&thread_of(file).unwrap(), at);
        }
        let now = replay.seen();
        for (id, was) in &before {
            if !now.contains_key(id) {
                let who = String::as_str(was).split(' ').take(2).collect::<Vec<_>>();
                story.push(format!("{number} {} leaves", who.join(" ")));
            }
        }
        for (id, is) in &now {
            if before.get(id) != Some(is) {
                story.push(format!("{number} {is}"));
            }
        }
        before = now;
    }
    story
}

#[test]
fn every_line_of_every_recording_gives_what_a_person_would_say() {
    for (name, noted, expected) in STORIES {
        assert_eq!(story(name, noted), *expected, "{name}, noted at {noted:?}");
    }
    for name in codex::NAMES {
        assert!(STORIES.iter().any(|(told, ..)| *told == name), "{name}");
    }
}

/// Each thread of a recording as it is at the end: what it is, what it runs on, and for each turn whether a person began it.
fn at_the_end(name: &str) -> Vec<String> {
    let mut replay = Replay::new();
    for event in codex::load(name).unwrap() {
        replay.play(&event);
    }
    let threads = replay.threads.into_values();
    let told = threads.filter_map(|watched| watched.now).map(|thread| {
        let sort = match &thread.sort {
            Sort::Chat => "chat".to_owned(),
            Sort::Subagent { session, parent } => {
                format!("subagent of {} in {}", short(parent), short(session))
            }
            Sort::Reviewer { of } => format!("reviewer of {}", short(of)),
            Sort::Internal => "internal".to_owned(),
        };
        let turns: Vec<_> = thread
            .turns
            .iter()
            .map(|turn| turn.started_by_a_person)
            .collect();
        let of = |text: Option<String>| text.unwrap_or_else(|| "-".to_owned());
        format!(
            "{} is a {sort}, {}, {}, {} {} {:?}, {turns:?}{}",
            short(&thread.id),
            of(thread.title),
            of(thread.folder),
            of(thread.model),
            of(thread.effort),
            thread.speed.unwrap(),
            if thread.answers_itself {
                ", answers itself"
            } else {
                ""
            },
        )
    });
    told.collect()
}

#[test]
fn what_each_thread_is_and_runs_on() {
    let is = |name: &str, expected: &[&str]| assert_eq!(at_the_end(name), expected, "{name}");
    is(
        "fast",
        &["1 is a chat, Text removed, /work/fast, gpt-6-luna low Fast, [true]"],
    );
    is(
        "standard",
        &["1 is a chat, Text removed, /work/standard, gpt-6-luna low Standard, [true]"],
    );
    is(
        "renamed",
        &["1 is a chat, Text removed, /work/renamed, gpt-6.1-terra medium Standard, [true, true]"],
    );
    is(
        "exec",
        &["1 is a chat, Text removed, /work/exec, gpt-6-luna low Fast, [true], answers itself"],
    );
    is(
        "subagents",
        &[
            "1 is a chat, Text removed, /work/subagents, gpt-6-luna low Fast, [true, true]",
            "13 is a subagent of 1 in 1, outer, /work/subagents, gpt-6-luna low Fast, [false, false]",
            "25 is a subagent of 13 in 1, inner, /work/subagents, gpt-6-luna low Fast, [false]",
        ],
    );
    is(
        "subagent-reviewed",
        &[
            "1 is a chat, Text removed, /work/subagent-reviewed, gpt-6-luna low Fast, [true]",
            "20 is a subagent of 1 in 1, outer, /work/subagent-reviewed, gpt-6-luna low Fast, [false]",
            "24 is a reviewer of 20, -, /work/subagent-reviewed, codex-auto-review low Fast, [false]",
        ],
    );
}
