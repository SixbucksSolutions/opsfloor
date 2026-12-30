//! Whether the process of a session runs, and the moment when it ends.

use std::{
    thread,
    time::{Duration, SystemTime},
};

use tokio::sync::oneshot;
use tracing::trace;

pub(crate) use system::{Handle, find, is_later};

/// The clocks of files and of processes are not the same, and some systems count whole seconds.
const CLOCKS_DIFFER_BY: Duration = Duration::from_secs(2);

/// Whether something that began this long after 1970 did so after `moment`.
fn is_after(began: Duration, moment: SystemTime) -> bool {
    moment
        .duration_since(SystemTime::UNIX_EPOCH)
        .is_ok_and(|moment| began > moment + CLOCKS_DIFFER_BY)
}

/// What came of looking for a process.
#[derive(Debug)]
pub(crate) enum Found {
    /// It runs.
    Runs {
        /// Without one, the system does not tell us when it ends.
        handle: Option<Handle>,
        /// When it started, as this system counts. Another process with its number has another start.
        began: Option<u64>,
    },
    /// It does not run.
    Ended,
    /// A process with this number runs, and it did not start at that moment.
    Another,
    /// The system does not say, such as when this program may not open more files. So it may be long gone.
    Unsure,
}

/// How waiting for the end of a process ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Waited {
    /// The process has ended.
    Ended,
    /// The system does not let us wait, and the process may still run.
    Failed,
}

/// Waits until a process ends. The system tells that to a thread, which stays until then, also when nobody waits for this anymore.
/// It keeps no program from ending. On Linux with glibc 2.43 each thread costs 2 MiB, tokio's own too: `malloc` gives it an arena in
/// a huge page. With `GLIBC_TUNABLES=glibc.malloc.arena_max=1`, 50 sessions took 4 MB and not 170 (tried on 2026-12-29).
pub(crate) async fn ended(handle: Handle) -> Waited {
    let (tell, told) = oneshot::channel();
    let thread = thread::Builder::new()
        .name("claude-session-end".to_owned())
        .spawn(move || {
            if tell.send(handle.wait()).is_err() {
                trace!("A process ended after its source did");
            }
            // On Windows, nobody else gets the number of the process before this. So its end is told first.
            drop(handle);
        });
    match thread {
        Ok(_runs) => told.await.unwrap_or(Waited::Failed),
        Err(_why) => Waited::Failed,
    }
}

/// Linux has a handle for a process, which becomes readable when it ends.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        fs,
        io::ErrorKind,
        os::fd::OwnedFd,
        time::{Duration, SystemTime},
    };

    use rustix::{
        event::{PollFd, PollFlags, poll},
        io::Errno,
        process::{Pid, PidfdFlags, pidfd_open},
    };

    use super::{Found, Waited, is_after};

    #[derive(Debug)]
    pub(crate) struct Handle(OwnedFd);

    impl Handle {
        pub(super) fn wait(&self) -> Waited {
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
            Ok(stat) => {
                let began = began(&stat);
                if fits(began, started) {
                    Found::Runs { handle, began }
                } else {
                    Found::Another
                }
            }
            Err(why) if why.kind() == ErrorKind::NotFound => Found::Ended,
            // It ended while its file was read.
            Err(why) if why.raw_os_error() == Some(Errno::SRCH.raw_os_error()) => Found::Ended,
            Err(_why) => Found::Unsure,
        }
    }

    /// Whether the process started after `moment`. `false` when the system does not say.
    pub(crate) fn is_later(pid: u32, moment: SystemTime) -> bool {
        let read = |file: &str| fs::read_to_string(file).ok();
        let since_1970 = || {
            let all = read("/proc/stat")?;
            let booted = all.lines().find_map(|line| line.strip_prefix("btime "))?;
            let began = began(&read(&format!("/proc/{pid}/stat"))?)?;
            // Linux gives programs 100 ticks for each second, whatever it counts itself.
            Some(
                Duration::from_secs(booted.trim().parse().ok()?)
                    + Duration::from_millis(began * 10),
            )
        };
        since_1970().is_some_and(|began| is_after(began, moment))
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
    fn began(stat: &str) -> Option<u64> {
        fields(stat).nth(19)?.parse().ok()
    }

    fn fits(began: Option<u64>, started: Option<u64>) -> bool {
        started.is_none() || began.is_none() || began == started
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const STAT: &str =
            "42 (a) (b)) S 1 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 298443 1000 1";

        #[test]
        fn the_start_tells_a_process_from_a_later_one() {
            let began = began(STAT);
            assert_eq!(began, Some(298_443));
            assert!(fits(began, Some(298_443)));
            assert!(fits(began, None));
            assert!(!fits(began, Some(298_444)));
        }

        #[test]
        fn a_killed_process_has_ended_before_its_parent_looks_at_it() {
            let mut child = std::process::Command::new("sleep")
                .arg("60")
                .spawn()
                .unwrap();
            let Found::Runs {
                handle: Some(handle),
                began: Some(_),
            } = find(child.id(), None)
            else {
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
    use std::time::{Duration, SystemTime};

    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    use super::{Found, Waited, is_after};

    #[derive(Debug)]
    pub(crate) struct Handle {
        pid: Pid,
        /// It holds the process open. So its number belongs to nobody else meanwhile.
        system: Box<System>,
    }

    impl Handle {
        pub(super) fn wait(&self) -> Waited {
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
            return Found::Unsure;
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid, own]),
            false,
            ProcessRefreshKind::nothing(),
        );
        match system.process(pid) {
            Some(process) if !fits(process.start_time(), started) => Found::Another,
            Some(process) => Found::Runs {
                began: Some(process.start_time()).filter(|began| *began != 0),
                handle: Some(Handle { pid, system }),
            },
            None if system.process(own).is_some() => Found::Ended,
            // Not even our own process was found, so this says nothing about any other.
            None => Found::Unsure,
        }
    }

    /// Whether the process started after `moment`. `false` when the system does not say.
    pub(crate) fn is_later(pid: u32, moment: SystemTime) -> bool {
        matches!(
            find(pid, None),
            Found::Runs { began: Some(began), .. } if is_after(Duration::from_secs(began), moment)
        )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_older_than_a_process_that_got_the_number_of_its_writer() {
        let now = SystemTime::now();
        let own = std::process::id();
        assert!(!is_later(own, now));
        assert!(is_later(own, now - Duration::from_hours(24 * 365)));
        assert!(!is_later(u32::MAX, SystemTime::UNIX_EPOCH));
    }
}
