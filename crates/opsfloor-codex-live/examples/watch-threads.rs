//! Prints each report about the Codex threads of this machine with its time: `watch-threads [--all-the-time] [<home of Codex>]`.
//!
//! With `--all-the-time` it also looks without a pause, and says at the end of each second how often. That is for trying whether Codex is
//! disturbed. It prints whole IDs of threads, which open them, and nothing that a chat says.

#![expect(
    clippy::print_stdout,
    clippy::use_debug,
    reason = "A command for us alone talks to the one who runs it"
)]

use std::{
    env,
    error::Error,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use notify as _;
use opsfloor_codex_live::{LiveThreads, look_once};
#[cfg(target_os = "linux")]
use rustix as _;
use tempfile as _;
use thiserror as _;
use tracing as _;
use uuid as _;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut all_the_time = false;
    let mut home = None;
    for word in env::args_os().skip(1) {
        if word == "--all-the-time" {
            all_the_time = true;
        } else {
            home = Some(PathBuf::from(word));
        }
    }
    let home = home
        .or_else(|| env::var_os("CODEX_HOME").map(PathBuf::from))
        .or_else(|| Some(env::home_dir()?.join(".codex")))
        .ok_or("Name the home of Codex")?;

    if all_the_time {
        let home = home.clone();
        thread::spawn(move || {
            loop {
                let (start, mut looks, mut refused) = (Instant::now(), 0, 0);
                let mut last = String::new();
                while start.elapsed() < Duration::from_secs(1) {
                    looks += 1;
                    if let Err(why) = look_once(&home) {
                        refused += 1;
                        last = format!(". The last one: {why}");
                    }
                }
                println!("{looks} looks in a second, {refused} of them refused{last}");
            }
        });
    }
    let mut threads = LiveThreads::watch(home);
    while let Some(report) = threads.next().await {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        println!("{now} {report:?}");
    }
    Err("The watching broke".into())
}
