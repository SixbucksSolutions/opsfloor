//! Where the sources run.

use std::io;

use opsfloor_core::source::SourceId;
use tokio::runtime::{Builder, Handle, Runtime};

/// One runtime with one thread for each source. What a source spawns runs there too.
///
/// A source can hold on to its thread, such as by reading a slow disk. If it shares a runtime, that thread can be the one that
/// watches the network and the timers for all, and Tokio lets no other take that over. Then nothing on that runtime wakes anymore.
#[derive(Default)]
pub(crate) struct Rooms(Vec<Runtime>);

impl Rooms {
    /// Makes one more, for the source with this name.
    pub(crate) fn add(&mut self, name: &SourceId) -> io::Result<Handle> {
        let room = Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name(name.to_string())
            .enable_all()
            .build()?;
        let handle = room.handle().clone();
        self.0.push(room);
        Ok(handle)
    }
}

impl Drop for Rooms {
    /// Leaves behind a source that hangs. To wait for it could take for ever.
    fn drop(&mut self) {
        for room in self.0.drain(..) {
            room.shutdown_background();
        }
    }
}
