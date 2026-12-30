//! The source that knows which cards of localswim need a person, and which agents work on one.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! It implements [`Source`], names itself with [`SourceInfo::of_cards`], and says all that it knows in one
//! [`Report::Cards`](opsfloor_core::source::Report::Cards). It MUST only read, and localswim's token MUST NOT reach a log, an error or a
//! report. What a comment means is in `docs/signing-a-card.md`, and the crate's README says what localswim gives and what that costs.
//!
//! # Where the news comes from
//!
//! localswim pushes "something changed", and does not say where. So each such event leads to one look:
//!
//! 1. The list of boards says which ones have a new revision.
//! 2. The activity of such a board says which cards were touched since the last look.
//! 3. Those cards alone are read again, each with its comments and its own activity.
//!
//! Every revision of a board has an entry in its activity. When one is missing, or an entry names no card, the whole board is read again.
//! Events that come during a look lead to one more look after it, however many they are.
//!
//! # When it says that it is alive
//!
//! It has no clock for that. localswim's own heartbeat, every 15 seconds, leads to a look as well, and only a look that saw every open
//! board ends in a report. So a heartbeat of this source means "I see every open board right now".
//!
//! # When it says nothing
//!
//! When it cannot know, it sends nothing, and the floor notices that after its 45 seconds. That is so when localswim is not there or
//! refuses the token, when one open board cannot be read, when an answer has a form that this program does not know, and when the live
//! events have no heartbeat. The log says why, once, and again when it works. The source tries again for as long as it takes, and reads
//! address and token anew for each connection, since each cold start of localswim makes new ones.

mod boards;
mod client;
mod comment;
mod credential;
mod events;
mod history;
mod problem;
#[cfg(test)]
mod tests;
mod watch;
mod wire;

use std::{
    fmt::{self, Debug, Formatter},
    sync::Arc,
};

use opsfloor_core::source::{Reporter, Running, Source, SourceInfo};

pub use crate::credential::{Credential, NoCredential};
use crate::watch::{Pace, watch};

/// Says where localswim is now. It MAY block, and is asked again for each connection.
pub(crate) type Credentials = Arc<dyn Fn() -> Result<Credential, NoCredential> + Send + Sync>;

/// Watches the cards of one localswim.
pub struct Localswim {
    credentials: Credentials,
    pace: Pace,
}

impl Localswim {
    /// Watches the localswim that this computer names: with its files on Windows, and elsewhere with the environment variables
    /// `LOCALSWIM_URL` and `LOCALSWIM_TOKEN`. It need not be there yet: until it is, the source does not report.
    #[must_use]
    pub fn new() -> Self {
        Self::with_credentials(Credential::of_this_computer)
    }

    /// Watches the localswim that `credentials` names. It is asked again for each connection, and MAY block.
    #[must_use]
    pub fn with_credentials(
        credentials: impl Fn() -> Result<Credential, NoCredential> + Send + Sync + 'static,
    ) -> Self {
        Self {
            credentials: Arc::new(credentials),
            pace: Pace::REAL,
        }
    }
}

impl Default for Localswim {
    fn default() -> Self {
        Self::new()
    }
}

impl Debug for Localswim {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Localswim").finish_non_exhaustive()
    }
}

impl Source for Localswim {
    fn info(&self) -> SourceInfo {
        SourceInfo::of_cards("localswim", "localswim")
    }

    fn run(self: Box<Self>, reporter: Reporter) -> Running {
        Box::pin(async move {
            tokio::select! {
                () = reporter.closed() => {}
                () = watch(self.credentials, self.pace, &reporter) => {}
            }
            Ok(())
        })
    }
}
