//! The API: who runs, who needs a person, and each change as it happens.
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
//! - **Nothing that hangs takes the rest with it.** The loop has a thread of its own, and so has each source. A source that hangs harms
//!   only itself: its agents turn unknown, and the other sources, the loop and the answers go on.
//! - **All clients read from one queue of fixed length.** One that falls too far behind loses its place in it and gets everything
//!   anew. So it holds up nobody, and it does not fill the memory.
//!
//! # What is in the log
//!
//! The API writes no title and no folder into the log. What a source gives as its error is written as it is, so a source MUST NOT put
//! either into its error.

mod driver;
mod ending;
mod hidden;
mod rooms;
mod routes;
#[cfg(test)]
mod tests;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
};

use axum::Router;
use opsfloor_core::{floor::Floor, source::Source};
use tokio::runtime::Builder;
use tracing::error;

use crate::{driver::Driver, rooms::Rooms};

pub use crate::ending::{Ending, StillRuns};

/// Runs the sources, and gives the API that says what they see, and a way to wait for the end of it all.
///
/// When the loop cannot start, or ends by a mistake of ours, the log says so and every call answers 503.
///
/// # How it ends
///
/// The loop and the sources end once the router and all of its connections are gone. A page that is open keeps its connection for
/// ever, so axum's graceful shutdown never finishes by itself. Whoever serves the router MUST give that a time limit, or drop the
/// server without it. After that, [`Ending::wait`] waits until the sources have ended. One that hangs is left behind after a second, so
/// it does not hold up the end of the program.
pub fn start(sources: Vec<Box<dyn Source>>) -> (Router, Ending) {
    start_with(Floor::new(), sources)
}

/// Does the same as [`start`], and tells every page that this is a drill, in which somebody can make a source silent on purpose.
///
/// It gives no way to do that. Whoever calls this puts it into the sources, and MUST NOT do so without calling this.
pub fn start_drill(sources: Vec<Box<dyn Source>>) -> (Router, Ending) {
    start_with(Floor::for_a_drill(), sources)
}

fn start_with(floor: Floor, sources: Vec<Box<dyn Source>>) -> (Router, Ending) {
    let mut rooms = Rooms::default();
    let (asker, driver) = Driver::new(floor, sources, |name| rooms.add(name));
    let (runs, ended) = mpsc::channel();
    let started = thread::Builder::new()
        .name("floor".to_owned())
        .spawn(move || {
            run(driver);
            drop(rooms);
            // Whoever waits for the end hears of it by this.
            drop(runs);
        });
    if let Err(why) = started {
        error!(%why, "The floor has no thread, so nobody knows who runs");
    }
    (routes::router(asker), Ending::new(ended))
}

/// Runs the loop on this thread, with a clock of its own, until nobody can ask anymore.
fn run(driver: Driver) {
    let clock = match Builder::new_current_thread().enable_time().build() {
        Ok(clock) => clock,
        Err(why) => {
            error!(%why, "The floor has no clock, so nobody knows who runs");
            return;
        }
    };
    // Whatever the panic left behind is dropped, and nobody sees it.
    if catch_unwind(AssertUnwindSafe(|| clock.block_on(driver.run()))).is_err() {
        // The text of a panic can quote a title, so it stays out of the log.
        error!(
            "The floor's loop panicked, so nobody knows who runs. Rust wrote where to the error output. Start OpsFloor again"
        );
    }
}
