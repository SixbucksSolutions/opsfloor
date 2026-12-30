//! How whoever started the API waits for its end.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

/// The loop and the sources did not end in time.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("The floor did not end in time")]
pub struct StillRuns;

/// Waits for the end of the loop and of the sources. It does not cause it: they end once the router and all of its connections are gone.
#[derive(Debug)]
#[must_use = "Without it, the program can be over before the sources have ended"]
pub struct Ending(Receiver<()>);

impl Ending {
    /// Nothing is ever sent. The other side is dropped at the end.
    pub(crate) const fn new(ended: Receiver<()>) -> Self {
        Self(ended)
    }

    /// Holds up this thread until the end, and no longer than `limit`. A source that hangs is left behind after a second.
    ///
    /// # Errors
    /// When the loop still runs at the limit, such as when somebody still has the router.
    pub fn wait(self, limit: Duration) -> Result<(), StillRuns> {
        match self.0.recv_timeout(limit) {
            Err(RecvTimeoutError::Timeout) => Err(StillRuns),
            Ok(()) | Err(RecvTimeoutError::Disconnected) => Ok(()),
        }
    }
}
