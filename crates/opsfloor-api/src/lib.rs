//! The API: who runs, and each change as it happens.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! [`start`] takes the sources and gives the paths of [`opsfloor_core::description`]. It opens no port and guards nothing: whoever
//! calls it MUST put the guard around what it gives.
//!
//! # How it works
//!
//! - **One loop owns the [floor](opsfloor_core::floor::Floor) and its clock** ([`driver`]). Every report, every question and every
//!   heartbeat goes through it. So an answer, and a heartbeat too, always says that the loop is alive.
//! - **A client that connects is handled between two reports.** It gets everything there is at that moment, and from there on each
//!   change, with none missing and none twice.
//! - **All clients read from one queue of fixed length.** One that falls too far behind loses its place in it and gets everything
//!   anew. So it holds up nobody, and it does not fill the memory.
//!
//! # What is in the log
//!
//! The API writes no title and no folder into the log. What a source gives as its error is written as it is, so a source MUST NOT put
//! either into its error.

mod driver;
mod hidden;
mod routes;
#[cfg(test)]
mod tests;

use std::thread;

use axum::Router;
use opsfloor_core::source::Source;
use tokio::runtime::{Builder, Handle};
use tracing::error;

use crate::driver::Driver;

/// Runs the sources, and gives the API that says what they see. Everything ends once the router and all connections are gone.
///
/// The loop that owns the floor has a thread of its own. On the runtime that the sources share, one that hangs right after a report
/// would take the loop with it: Tokio puts a task that was just woken where no other thread takes it from. Then nobody would notice
/// the silence. When the thread cannot start, every call answers that OpsFloor has to be started again.
///
/// # Panics
///
/// When it is called outside of a Tokio runtime.
pub fn start(sources: Vec<Box<dyn Source>>) -> Router {
    let (asker, driver) = Driver::new(sources, &Handle::current());
    let started = thread::Builder::new()
        .name("floor".to_owned())
        .spawn(
            move || match Builder::new_current_thread().enable_time().build() {
                Ok(clock) => clock.block_on(driver.run()),
                Err(why) => error!(%why, "The floor has no clock, so nobody knows who runs"),
            },
        );
    if let Err(why) = started {
        error!(%why, "The floor has no thread, so nobody knows who runs");
    }
    routes::router(asker)
}
