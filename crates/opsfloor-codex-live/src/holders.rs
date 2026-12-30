//! Notices when a program that holds a lock ends.

pub(crate) use system::Holders;

/// Linux has a handle for a process, which becomes readable when it ends.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        collections::{BTreeMap, BTreeSet},
        os::fd::OwnedFd,
        sync::Arc,
        thread,
    };

    use rustix::{
        event::{PollFd, PollFlags, Timespec, poll},
        io::Errno,
        process::{Pid, PidfdFlags, pidfd_open},
    };
    use tokio::sync::Notify;

    #[derive(Debug)]
    enum Holder {
        /// A thread waits for its end.
        Watched(Arc<OwnedFd>),
        Ended,
        /// The system does not let us wait for it, such as when this program may not open more files.
        Unsure,
    }

    /// The programs that hold a lock.
    #[derive(Debug, Default)]
    pub(crate) struct Holders {
        /// One that let go of all its locks stays in here until it ends. So each has one thread, however often it opens something.
        all: BTreeMap<u32, Holder>,
        one_ended: Arc<Notify>,
    }

    impl Holders {
        /// Watches these processes too from now on.
        pub(crate) fn follow(&mut self, processes: &BTreeSet<u32>) {
            for holder in self.all.values_mut() {
                if matches!(holder, Holder::Watched(handle) if has_ended(handle)) {
                    *holder = Holder::Ended;
                }
            }
            self.all.retain(|process, holder| {
                matches!(holder, Holder::Watched(_)) || processes.contains(process)
            });
            for process in processes {
                let holder = self.all.entry(*process).or_insert(Holder::Unsure);
                if matches!(holder, Holder::Unsure) {
                    *holder = Holder::watch(*process, Arc::clone(&self.one_ended));
                }
            }
        }

        /// Whether this process is sure to have ended.
        pub(crate) fn has_ended(&self, process: u32) -> bool {
            match self.all.get(&process) {
                Some(Holder::Ended) => true,
                Some(Holder::Watched(handle)) => has_ended(handle),
                Some(Holder::Unsure) | None => false,
            }
        }

        /// Whether the end of each of them will be noticed.
        pub(crate) fn hears_all(&self) -> bool {
            !self
                .all
                .values()
                .any(|holder| matches!(holder, Holder::Unsure))
        }

        /// Waits until one of them ends.
        pub(crate) async fn one_ends(&self) {
            self.one_ended.notified().await;
        }
    }

    impl Holder {
        /// The thread stays until the process ends, also when nobody watches anymore. It keeps no program from ending.
        fn watch(process: u32, tell: Arc<Notify>) -> Self {
            let Some(number) = i32::try_from(process).ok().and_then(Pid::from_raw) else {
                return Self::Unsure;
            };
            let handle = match pidfd_open(number, PidfdFlags::empty()) {
                Ok(handle) => Arc::new(handle),
                Err(Errno::SRCH) => return Self::Ended,
                Err(_why) => return Self::Unsure,
            };
            let waits_for = Arc::clone(&handle);
            let thread = thread::Builder::new()
                .name("codex-end".to_owned())
                .spawn(move || {
                    while poll(&mut [PollFd::new(&waits_for, PollFlags::IN)], None)
                        == Err(Errno::INTR)
                    {}
                    tell.notify_one();
                });
            thread.map_or(Self::Unsure, |_runs| Self::Watched(handle))
        }
    }

    fn has_ended(handle: &OwnedFd) -> bool {
        let at_once = Timespec::default();
        poll(&mut [PollFd::new(handle, PollFlags::IN)], Some(&at_once)).is_ok_and(|ready| ready > 0)
    }

    #[cfg(test)]
    mod tests {
        use std::{process::Command, time::Duration};

        use tokio::time::timeout;

        use super::*;

        #[tokio::test]
        async fn the_end_of_a_program_is_noticed_once() {
            let mut child = Command::new("sleep").arg("60").spawn().unwrap();
            let processes = BTreeSet::from([child.id()]);
            let mut holders = Holders::default();
            holders.follow(&processes);
            assert!(holders.hears_all());
            assert!(!holders.has_ended(child.id()));
            child.kill().unwrap();
            holders.one_ends().await;
            assert!(holders.has_ended(child.id()));
            // Its number stays in the list of locks while a program that it started has the file. That must not wake us all the time.
            holders.follow(&processes);
            assert!(holders.has_ended(child.id()));
            let again = timeout(Duration::from_millis(50), holders.one_ends());
            assert!(again.await.is_err());
            child.wait().unwrap();
            holders.follow(&BTreeSet::new());
            assert!(!holders.has_ended(child.id()));
        }

        #[test]
        fn a_program_that_opens_and_closes_all_day_has_one_thread() {
            let own = BTreeSet::from([std::process::id()]);
            let mut holders = Holders::default();
            for _ in 0..100 {
                holders.follow(&own);
                holders.follow(&BTreeSet::new());
            }
            let Some(Holder::Watched(handle)) = holders.all.get(&std::process::id()) else {
                panic!("It is watched");
            };
            // This handle's owners are the list and one thread.
            assert_eq!(Arc::strong_count(handle), 2);
        }
    }
}

/// Windows does not say who holds a lock, so there is nobody to watch. A look each second finds out.
#[cfg(windows)]
mod system {
    use std::{collections::BTreeSet, future::pending};

    #[derive(Debug, Default)]
    pub(crate) struct Holders(());

    #[expect(clippy::unused_self, reason = "It stands for the one of Linux")]
    impl Holders {
        pub(crate) const fn follow(&mut self, _processes: &BTreeSet<u32>) {}

        pub(crate) const fn has_ended(&self, _process: u32) -> bool {
            false
        }

        pub(crate) const fn hears_all(&self) -> bool {
            false
        }

        pub(crate) async fn one_ends(&self) {
            pending::<()>().await;
        }
    }
}
