//! Whether the process of a session runs, and the moment when it ends.

use std::thread;

use tokio::sync::oneshot;
use tracing::trace;

pub(crate) use system::{Handle, find};

/// What came of looking for a process.
#[derive(Debug)]
pub(crate) enum Found {
    /// It runs. Without a handle, the system does not tell us when it ends.
    Runs(Option<Handle>),
    /// It does not run.
    Ended,
    /// A process with this number runs, and it did not start at that moment.
    Another,
}

/// How waiting for the end of a process ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Waited {
    /// The process has ended.
    Ended,
    /// The system does not let us wait, and the process may still run.
    Failed,
}

/// A thread that only waits needs little. With the usual 2 MiB, Linux gave each one a whole huge page of memory (measured on
/// 2026-12-29: 100 MB for 50 sessions).
const STACK: usize = 128 * 1024;

/// Waits until a process ends. The system tells that to a thread, which stays until then, also when nobody waits for this anymore.
/// It keeps no program from ending.
pub(crate) async fn ended(handle: Handle) -> Waited {
    let (tell, told) = oneshot::channel();
    let thread = thread::Builder::new()
        .name("claude-session-end".to_owned())
        .stack_size(STACK)
        .spawn(move || {
            if tell.send(handle.wait()).is_err() {
                trace!("A process ended after its source did");
            }
        });
    match thread {
        Ok(_runs) => told.await.unwrap_or(Waited::Failed),
        Err(_why) => Waited::Failed,
    }
}

/// Linux has a handle for a process, which becomes readable when it ends.
#[cfg(target_os = "linux")]
mod system {
    use std::{fs, io::ErrorKind, os::fd::OwnedFd};

    use rustix::{
        event::{PollFd, PollFlags, poll},
        io::Errno,
        process::{Pid, PidfdFlags, pidfd_open},
    };

    use super::{Found, Waited};

    #[derive(Debug)]
    pub(crate) struct Handle(OwnedFd);

    impl Handle {
        pub(super) fn wait(self) -> Waited {
            loop {
                match poll(&mut [PollFd::new(&self.0, PollFlags::IN)], None) {
                    Ok(_ready) => return Waited::Ended,
                    Err(Errno::INTR) => {}
                    Err(_why) => return Waited::Failed,
                }
            }
        }
    }

    /// Looks for the process `pid` that started at `started`, in clock ticks since the machine did.
    pub(crate) fn find(pid: u32, started: Option<u64>) -> Found {
        let Some(number) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
            return Found::Ended;
        };
        // The handle comes first. So when the start fits after that, the handle is for that very process.
        let handle = match pidfd_open(number, PidfdFlags::empty()) {
            Ok(handle) => Some(Handle(handle)),
            Err(Errno::SRCH) => return Found::Ended,
            Err(_why) => None,
        };
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) if has_ended(&stat) => Found::Ended,
            Ok(stat) if !fits(&stat, started) => Found::Another,
            Err(why) if why.kind() == ErrorKind::NotFound => Found::Ended,
            _ => Found::Runs(handle),
        }
    }

    /// The fields of the file from the third on. The name of the program stands before them in brackets, and can hold anything.
    fn fields(stat: &str) -> impl Iterator<Item = &str> {
        let (_, fields) = stat.rsplit_once(')').unwrap_or_default();
        fields.split_ascii_whitespace()
    }

    /// A process that has ended stays there until its parent looks at it.
    fn has_ended(stat: &str) -> bool {
        matches!(fields(stat).next(), Some("Z" | "X"))
    }

    /// The start is field 22.
    fn fits(stat: &str, started: Option<u64>) -> bool {
        let began: Option<u64> = fields(stat).nth(19).and_then(|began| began.parse().ok());
        started.is_none() || began.is_none() || began == started
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const STAT: &str =
            "42 (a) (b)) S 1 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 298443 1000 1";

        #[test]
        fn the_start_tells_a_process_from_a_later_one() {
            assert!(fits(STAT, Some(298_443)));
            assert!(fits(STAT, None));
            assert!(!fits(STAT, Some(298_444)));
        }

        #[test]
        fn a_killed_process_has_ended_before_its_parent_looks_at_it() {
            let mut child = std::process::Command::new("sleep")
                .arg("60")
                .spawn()
                .unwrap();
            let Found::Runs(Some(handle)) = find(child.id(), None) else {
                panic!("It runs");
            };
            child.kill().unwrap();
            assert_eq!(handle.wait(), Waited::Ended);
            assert!(matches!(find(child.id(), None), Found::Ended));
            child.wait().unwrap();
        }

        #[test]
        fn one_that_waits_for_its_parent_has_ended() {
            assert!(has_ended(&STAT.replace(" S ", " Z ")));
            assert!(!has_ended(STAT));
        }
    }
}

/// Windows lets a thread wait for a process. `sysinfo` does that without unsafe code of ours. It falls back to asking
/// every 10 ms by itself if Windows does not let it wait, which nobody has seen with a program of the same user.
#[cfg(not(target_os = "linux"))]
mod system {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    use super::{Found, Waited};

    #[derive(Debug)]
    pub(crate) struct Handle {
        pid: Pid,
        /// It holds the process open. So its number belongs to nobody else meanwhile.
        system: Box<System>,
    }

    impl Handle {
        pub(super) fn wait(self) -> Waited {
            let process = self.system.process(self.pid);
            match process.and_then(sysinfo::Process::wait) {
                Some(_status) => Waited::Ended,
                None => Waited::Failed,
            }
        }
    }

    /// Looks for the process `pid` that started at `started`, in units of 100 ns since the year 1601.
    pub(crate) fn find(pid: u32, started: Option<u64>) -> Found {
        let pid = Pid::from_u32(pid);
        let own = Pid::from_u32(std::process::id());
        let Ok(mut system) = System::new().map(Box::new) else {
            return Found::Runs(None);
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid, own]),
            false,
            ProcessRefreshKind::nothing(),
        );
        match system.process(pid) {
            Some(process) if !fits(process.start_time(), started) => Found::Another,
            Some(_process) => Found::Runs(Some(Handle { pid, system })),
            None if system.process(own).is_some() => Found::Ended,
            // Not even our own process was found, so this says nothing about any other.
            None => Found::Runs(None),
        }
    }

    /// `sysinfo` knows the start in whole seconds since 1970, and gives 0 when Windows does not say.
    fn fits(began: u64, started: Option<u64>) -> bool {
        const FROM_1601_TO_1970: u64 = 11_644_473_600;
        began == 0
            || started.is_none_or(|started| {
                (started / 10_000_000).checked_sub(FROM_1601_TO_1970) == Some(began)
            })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// From the recording `windows/killed`. Claude Code started 0.3 s before the moment in its `startedAt`.
        const STARTED: u64 = 134_430_646_612_966_023;

        #[test]
        fn the_start_tells_a_process_from_a_later_one() {
            assert!(fits(1_798_591_061, Some(STARTED)));
            assert!(fits(1_798_591_061, None));
            assert!(fits(0, Some(STARTED)));
            assert!(!fits(1_798_591_062, Some(STARTED)));
        }
    }
}
