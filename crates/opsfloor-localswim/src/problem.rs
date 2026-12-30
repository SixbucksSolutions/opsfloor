//! Why the cards cannot be seen now, in words that hold nothing of a card, no address and no token.

use crate::credential::NoCredential;

/// What a request asks for. It is what the log names.
pub(crate) type What = &'static str;

/// Why the source cannot see every open board now. It goes into the log as it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum Problem {
    #[error(transparent)]
    NoCredential(#[from] NoCredential),
    #[error("localswim does not answer")]
    NotThere,
    #[error("localswim refuses the token")]
    Refused,
    #[error("The live events of localswim ended")]
    Ended,
    #[error("The live events of localswim have no heartbeat")]
    Mute,
    #[error("localswim did not finish its answer for {0}")]
    Broken(What),
    #[error("localswim answered {status} for {what}")]
    Status { what: What, status: u16 },
    #[error("localswim's answer for {0} has a form that this program does not know")]
    Form(What),
    #[error("localswim itself cannot open a board")]
    Board,
    #[error("A board changed again and again while it was read")]
    Moving,
    #[error("localswim's answer for a board is older than its list of boards says")]
    Behind,
}

impl Problem {
    /// Whether address, token and live events have to be had anew. Everything else is tried again on the same connection.
    pub(crate) const fn is_of_connection(self) -> bool {
        matches!(
            self,
            Self::NoCredential(_) | Self::NotThere | Self::Refused | Self::Ended | Self::Mute
        )
    }
}
