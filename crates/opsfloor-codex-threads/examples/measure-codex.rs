//! Measures how long each piece of news takes to its report, and what the source costs: `measure-codex [<old threads> [<seconds at rest>]]`. And with
//! `measure-codex 0 0 <chats> <prompts>`, what it costs when so many chats are at work, each in a turn in which Codex's reviewer answered so many
//! prompts.
//!
//! It needs no Codex: it makes a home, locks and files of its own in a temporary folder, and takes them away again. As Codex does, it keeps the file
//! of a thread open and only adds to it.

#![expect(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unwrap_in_result,
    clippy::indexing_slicing,
    reason = "A command for us alone talks to the one who runs it, and stops at a surprise"
)]

use std::{
    env,
    fs::{self, File, OpenOptions},
    io::Write as _,
    process,
    time::{Duration, Instant},
};

use jiff::SignedDuration;
use notify as _;
use opsfloor_codex as _;
use opsfloor_codex_hook::Kind;
use opsfloor_codex_live as _;
use opsfloor_core::source::{Facts, Report, Reporter, Source as _, SourceReport, State, reports};
use sysinfo::{Pid, ProcessesToUpdate, System};
use tokio::{
    sync::mpsc::Receiver,
    time::{sleep, timeout},
};
use tracing as _;
use tracing_subscriber as _;
use uuid::Uuid;

#[path = "../tests/made_up/codex.rs"]
mod codex;

use codex::{Codex, id_from, made_up, now};

/// How often each piece of news is measured.
const ROUNDS: u32 = 20;

fn main() {
    let mut words = env::args().skip(1).map(|word| word.parse().unwrap());
    let old = words.next().unwrap_or(1000);
    let rests = Duration::from_secs(words.next().unwrap_or(60));
    let chats = words.next().unwrap_or(0);
    let prompts = words.next().unwrap_or(200);
    if chats > 0 {
        many_prompts(chats, prompts);
        return;
    }
    let mut codex = Codex::new();
    let threads = fill(&codex, old);
    // One of them is open from the start, and has its file in a folder of long ago.
    if let Some(oldest) = threads.iter().min() {
        codex.open(*oldest);
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut cost = Cost::begin();
    println!("Before: {}", cost.since_last());
    runtime.block_on(async {
        let source = codex.source(Box::new(made_up));
        let (sender, mut incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        let begin = Instant::now();
        tokio::spawn(Box::new(source).run(reporter));
        let report = incoming.recv().await.expect("A first report comes");
        assert!(
            matches!(&report.report, Report::Snapshot(all) if all.len() == threads.len().min(1)),
            "The open one is in it"
        );
        let first = begin.elapsed().as_millis();
        println!("First report with {old} old threads: {first} ms");
        println!("After it: {}", cost.since_last());

        let mut times = Times::default();
        for _round in 0..ROUNDS {
            round(&mut codex, &mut incoming, &mut times).await;
        }
        times.print();
        println!("After {ROUNDS} rounds: {}", cost.since_last());

        // At rest with one chat open that does nothing.
        codex.new_chat();
        let rest = async { while incoming.recv().await.is_some() {} };
        assert!(timeout(rests, rest).await.is_err(), "It goes on");
        println!("At rest: {}", cost.since_last());
    });
}

/// Every chat writes a line ten times in a second while one after the other asks a person.
fn many_prompts(chats: u64, prompts: u64) {
    let mut codex = Codex::new();
    let prompts = i64::try_from(prompts).unwrap();
    // This program holds the locks, and no turn of it can be older than itself. So the prompts come fast, and all of them are over at the end.
    let every = SignedDuration::from_millis(5);
    let began_at = now();
    let mut open = Vec::new();
    for _chat in 0..chats {
        let thread = id_from(began_at);
        codex.open(thread);
        let mut file = append(&codex, thread, &format!("{thread} chat"));
        writeln!(file, "begin {began_at} 1").unwrap();
        codex.note(Kind::Turn, thread, began_at);
        let reviewer = id_from(began_at);
        codex.open(reviewer);
        let mut its_file = append(&codex, reviewer, &format!("{reviewer} reviewer {thread}"));
        for number in 0..prompts {
            let asked_at = began_at + every * i32::try_from(number).unwrap();
            codex.note(Kind::Asks, thread, asked_at);
            let ended_at = asked_at + SignedDuration::from_millis(2);
            writeln!(
                its_file,
                "begin {asked_at} {number}\nend {ended_at} {number}"
            )
            .unwrap();
        }
        open.push((thread, file));
    }
    let over_at = began_at + every * i32::try_from(prompts).unwrap();
    std::thread::sleep(over_at.duration_since(now()).try_into().unwrap_or_default());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut cost = Cost::begin();
    println!("Before: {}", cost.since_last());
    runtime.block_on(async {
        let source = codex.source(Box::new(made_up));
        let (sender, mut incoming) = reports();
        let reporter = Reporter::new(source.info().id, sender);
        let begin = Instant::now();
        tokio::spawn(Box::new(source).run(reporter));
        incoming.recv().await.expect("A first report comes");
        println!("First report: {} ms", begin.elapsed().as_millis());
        println!("After it: {}", cost.since_last());
        let mut files: Vec<_> = open
            .iter()
            .map(|(_, file)| file.try_clone().unwrap())
            .collect();
        tokio::spawn(async move {
            loop {
                for file in &mut files {
                    // An answer to nothing that is asked later
                    writeln!(file, "over {began_at}").unwrap();
                    sleep(Duration::from_millis(100) / u32::try_from(chats).unwrap()).await;
                }
            }
        });
        let mut times = Times::default();
        for number in 0..ROUNDS {
            let place = usize::try_from(number).unwrap() % open.len();
            let (thread, file) = &mut open[place];
            let id = thread.to_string();
            let asked_at = now();
            codex.note(Kind::Asks, *thread, asked_at);
            let calls = |report: &Report| {
                of(report, &id)
                    .is_some_and(|facts| matches!(facts.state, Some(State::Waiting(Some(_)))))
            };
            times
                .take("A prompt for a person", &mut incoming, calls)
                .await;
            writeln!(file, "over {asked_at}").unwrap();
            let works = |report: &Report| {
                of(report, &id).is_some_and(|facts| facts.state == Some(State::Working))
            };
            times.take("Its answer", &mut incoming, works).await;
        }
        times.print();
        println!("At work: {}", cost.since_last());
    });
}

/// Threads of the last 100 days, each with a name and a note of the hook.
fn fill(codex: &Codex, old: u64) -> Vec<Uuid> {
    let mut threads = Vec::new();
    let mut names = Vec::new();
    for number in 0..old {
        let days = i64::try_from(number % 100).unwrap();
        let made_at = now() - SignedDuration::from_hours(24 * days);
        let thread = id_from(made_at);
        threads.push(thread);
        codex.write(thread, &format!("{thread} chat"));
        codex.note(Kind::Turn, thread, made_at);
        writeln!(
            names,
            r#"{{"id":"{thread}","thread_name":"Thread {number}","updated_at":"{made_at}"}}"#
        )
        .unwrap();
    }
    fs::write(codex.home().join("session_index.jsonl"), names).unwrap();
    threads
}

/// One chat from its opening to its end, in the order in which Codex does it.
async fn round(codex: &mut Codex, incoming: &mut Receiver<SourceReport>, times: &mut Times) {
    let thread = id_from(now());
    let id = thread.to_string();
    let does = |state: State| {
        let id = id.clone();
        move |report: &Report| of(report, &id).is_some_and(|facts| facts.state == Some(state))
    };
    codex.open(thread);
    let mut file = append(codex, thread, &format!("{thread} chat"));
    writeln!(file, "begin {} 1", now()).unwrap();
    times
        .take(
            "A new chat with its first turn",
            incoming,
            does(State::Working),
        )
        .await;
    codex.note(Kind::Turn, thread, now());

    let asked_at = now();
    codex.note(Kind::Asks, thread, asked_at);
    let calls = |report: &Report| {
        of(report, &id).is_some_and(|facts| matches!(facts.state, Some(State::Waiting(Some(_)))))
    };
    times.take("A prompt for a person", incoming, calls).await;
    writeln!(file, "over {asked_at}").unwrap();
    times
        .take("Its answer", incoming, does(State::Working))
        .await;

    codex.name(thread, "Another name");
    let named = |report: &Report| {
        of(report, &id).is_some_and(|facts| facts.title.as_deref() == Some("Another name"))
    };
    times.take("A new name", incoming, named).await;

    let subagent = id_from(now());
    codex.open(subagent);
    let mut its_file = append(codex, subagent, &format!("{subagent} subagent {thread}"));
    writeln!(its_file, "begin {} 1", now()).unwrap();
    let its_id = subagent.to_string();
    times
        .take("A subagent", incoming, |report| {
            of(report, &its_id).is_some()
        })
        .await;
    writeln!(its_file, "end {} 1", now()).unwrap();
    times
        .take("The end of its turn", incoming, |report| {
            is_gone(report, &its_id)
        })
        .await;
    codex.close(subagent);

    writeln!(file, "end {} 1", now()).unwrap();
    times
        .take("The end of the chat's turn", incoming, does(State::Idle))
        .await;
    codex.close(thread);
    times
        .take("The chat is closed", incoming, |report| {
            is_gone(report, &id)
        })
        .await;
}

fn append(codex: &Codex, thread: Uuid, line: &str) -> File {
    codex.write(thread, line);
    let mut options = OpenOptions::new();
    options.append(true).open(codex.file(thread)).unwrap()
}

/// What is reported of this agent.
fn of<'a>(report: &'a Report, id: &str) -> Option<&'a Facts> {
    match report {
        Report::Changed(facts) => Some(&**facts).filter(|facts| facts.key.lab_id == id),
        _ => None,
    }
}

fn is_gone(report: &Report, id: &str) -> bool {
    matches!(report, Report::Gone(key) if key.lab_id == id)
}

/// How many milliseconds each piece of news took.
#[derive(Default)]
struct Times(Vec<(&'static str, Vec<u128>)>);

impl Times {
    async fn take(
        &mut self,
        what: &'static str,
        incoming: &mut Receiver<SourceReport>,
        is_it: impl Fn(&Report) -> bool,
    ) {
        let begin = Instant::now();
        let comes =
            async { while !is_it(&incoming.recv().await.expect("The source goes on").report) {} };
        let came = timeout(Duration::from_secs(20), comes).await;
        assert!(came.is_ok(), "Nobody reported this: {what}");
        let took = begin.elapsed().as_millis();
        match self.0.iter_mut().find(|(known, _)| *known == what) {
            Some((_, times)) => times.push(took),
            None => self.0.push((what, vec![took])),
        }
    }

    fn print(&mut self) {
        println!("Milliseconds: the shortest, the middle and the longest of {ROUNDS}");
        for (what, times) in &mut self.0 {
            times.sort_unstable();
            let middle = times[times.len() / 2];
            println!(
                "{what:<32} {:>6} {middle:>6} {:>6}",
                times[0],
                times[times.len() - 1]
            );
        }
    }
}

/// What this whole program needs, the made-up Codex in it too.
struct Cost {
    system: System,
    at: Instant,
    /// Milliseconds of one core.
    used: u64,
}

impl Cost {
    fn begin() -> Self {
        Self {
            system: System::new().unwrap(),
            at: Instant::now(),
            used: 0,
        }
    }

    fn since_last(&mut self) -> String {
        let me = Pid::from_u32(process::id());
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[me]), false);
        let me = self.system.process(me).unwrap();
        let used = me.accumulated_cpu_time();
        let line = format!(
            "{} MB of memory, and {} ms of one core in {} ms",
            me.memory() / 1_000_000,
            used - self.used,
            self.at.elapsed().as_millis(),
        );
        self.used = used;
        self.at = Instant::now();
        line
    }
}
