//! localswim's live events. They say that something changed, and not where.

use std::{io, pin::Pin, time::Duration};

use futures::TryStreamExt as _;
use reqwest::Response;
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt as _, Lines},
    time::{Instant, timeout_at},
};
use tokio_util::io::StreamReader;

use crate::problem::Problem;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Event {
    /// Something is different somewhere. localswim also sends two of these at the start.
    Change,
    Heartbeat,
}

pub(crate) struct Events {
    lines: Lines<Pin<Box<dyn AsyncBufRead + Send>>>,
    /// How long nothing at all may come.
    mute_after: Duration,
    heard: Instant,
}

impl Events {
    pub(crate) fn new(response: Response, mute_after: Duration) -> Self {
        let bytes = response.bytes_stream().map_err(io::Error::other);
        let reader: Pin<Box<dyn AsyncBufRead + Send>> = Box::pin(StreamReader::new(bytes));
        Self {
            lines: reader.lines(),
            mute_after,
            heard: Instant::now(),
        }
    }

    /// Waits for the next one. Nothing is lost when the waiting is given up.
    pub(crate) async fn next(&mut self) -> Result<Event, Problem> {
        loop {
            // What has come already is read first, however long ago that was.
            let line = timeout_at(self.heard + self.mute_after, self.lines.next_line())
                .await
                .map_err(|_elapsed| Problem::Mute)?
                .map_err(|_why| Problem::Ended)?
                .ok_or(Problem::Ended)?;
            self.heard = Instant::now();
            // Every event has one line of data. What is in it does not matter: a look finds out.
            if line.starts_with("data:") {
                return Ok(Event::Change);
            }
            if line.starts_with(':') {
                return Ok(Event::Heartbeat);
            }
        }
    }
}
