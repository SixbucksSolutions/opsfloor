//! Reads the files of Codex threads and says how each thread is: `read-thread <file>...`.
//!
//! Behind each one stands how long it took, and at the end the most memory that the program had, on Linux. For Codex's own files it only reads. Of what a chat
//! says it prints the title alone.

#![expect(
    clippy::print_stdout,
    clippy::use_debug,
    reason = "A command for us alone talks to the one who runs it"
)]

use std::{env, fs, path::Path, time::Instant};

use jiff as _;
use opsfloor_codex::read;
use opsfloor_core as _;
#[cfg(test)]
use opsfloor_recordings as _;
use ruzstd as _;
use serde as _;
use serde_json as _;
#[cfg(test)]
use tempfile as _;
use thiserror as _;
use tracing as _;

fn main() {
    tracing_subscriber::fmt().init();
    for file in env::args_os().skip(1) {
        let start = Instant::now();
        let thread = read::open(Path::new(&file)).read();
        let took = start.elapsed();
        match thread {
            Err(why) => println!("{why}"),
            Ok(None) => println!("Nothing yet"),
            Ok(Some(thread)) => {
                println!(
                    "{}: {:?}, {:?}, {:?} {:?} {:?}, project {:?}",
                    thread.id,
                    thread.sort,
                    thread.title,
                    thread.model,
                    thread.effort,
                    thread.speed,
                    thread.project
                );
                let of_a_person = thread
                    .turns
                    .iter()
                    .filter(|turn| turn.started_by_a_person)
                    .count();
                println!(
                    "    {} turns, {of_a_person} of a person, {} failed, {}, {} open questions{}",
                    thread.turns.len(),
                    thread
                        .turns
                        .iter()
                        .filter(|turn| turn.failed.is_some())
                        .count(),
                    if thread.open_turn().is_some() {
                        "one of them open"
                    } else {
                        "none of them open"
                    },
                    thread.questions.len(),
                    if thread.answers_itself {
                        ", answers itself"
                    } else {
                        ""
                    }
                );
            }
        }
        println!("    Read in {took:?}");
    }
    if let Ok(about) = fs::read_to_string("/proc/self/status")
        && let Some(most) = about.lines().find_map(|line| line.strip_prefix("VmHWM:"))
    {
        println!("Most memory: {}", most.trim());
    }
}
