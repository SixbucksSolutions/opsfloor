//! Has the files of threads read, many side by side, where waiting for the disk is allowed.

use std::{
    collections::BTreeMap,
    fmt,
    io::ErrorKind,
    sync::{Arc, Mutex, PoisonError},
};

use opsfloor_codex::read::{Open, Reader, Unreadable};
use tokio::{
    sync::Semaphore,
    task::{JoinSet, spawn_blocking},
};

use crate::chats::{Done, Read};

/// How many files are read at a time. The disk gives no more than that at once, and each reader can need memory.
const AT_A_TIME: usize = 8;

/// The readers. Each remembers how far it came in its file.
pub(crate) struct Reading {
    open: Open,
    /// One for each thread that was read, with the visit that it belongs to. It is away while it reads.
    readers: BTreeMap<String, (u64, Shared)>,
    running: JoinSet<Done>,
    places: Arc<Semaphore>,
}

/// A thread has one read at a time, so nobody ever waits for this lock.
type Shared = Arc<Mutex<Box<dyn Reader>>>;

impl fmt::Debug for Reading {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Reading")
            .field("running", &self.running.len())
            .finish_non_exhaustive()
    }
}

impl Reading {
    pub(crate) fn new(open: Open) -> Self {
        Self {
            open,
            readers: BTreeMap::new(),
            running: JoinSet::new(),
            places: Arc::new(Semaphore::new(AT_A_TIME)),
        }
    }

    /// Lets go of the readers of threads that do not matter anymore.
    pub(crate) fn keep(&mut self, is_known: impl Fn(&str) -> bool) {
        self.readers.retain(|thread, _| is_known(thread));
    }

    /// Begins a read.
    pub(crate) fn begin(&mut self, read: Read) {
        let known = self.readers.get(&read.thread);
        let known = known.filter(|(visit, _)| *visit == read.visit);
        let reader = known.map_or_else(
            || Arc::new(Mutex::new((self.open)(&read.file))),
            |(_, reader)| Arc::clone(reader),
        );
        let used = (read.visit, Arc::clone(&reader));
        self.readers.insert(read.thread.clone(), used);
        let places = Arc::clone(&self.places);
        self.running.spawn(async move {
            // It fails only when nobody lends places anymore, and then nobody waits for this either.
            let place = places.acquire_owned().await;
            let Read {
                thread,
                visit,
                prompts,
                ..
            } = read;
            let done = spawn_blocking(move || {
                let _place = place;
                // A reader that broke off in the middle is as good as any: it goes on where it was.
                let mut reader = reader.lock().unwrap_or_else(PoisonError::into_inner);
                let result = reader.read();
                let judged = prompts.into_iter().map(|asks| {
                    let is_over = reader.is_over(&asks.prompt());
                    (asks, is_over)
                });
                let judged = if result.is_ok() {
                    judged.collect()
                } else {
                    Vec::new()
                };
                (result, judged)
            })
            .await;
            // The text of a panic could hold a line of the chat, so it is not passed on.
            let (result, judged) =
                done.unwrap_or_else(|_broke| (Err(Unreadable(ErrorKind::Other)), Vec::new()));
            Done {
                thread,
                visit,
                result,
                judged,
            }
        });
    }

    /// Waits for the next read that is done.
    pub(crate) async fn next(&mut self) -> Done {
        loop {
            match self.running.join_next().await {
                Some(Ok(done)) => return done,
                // The runtime ends.
                Some(Err(_ended)) => {}
                None => std::future::pending().await,
            }
        }
    }
}
