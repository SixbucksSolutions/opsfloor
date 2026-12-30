//! A card of a board, and what an agent wrote on it.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A board that cards are on.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Board {
    /// The ID that its own service gives it. It MUST be unique among all boards.
    pub id: String,
    /// What a person calls it. A client MUST show it as text, and MUST NOT run it.
    pub name: String,
}

/// The number of a card on its board, as Terry reads it: `#` and at least four digits.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, ToSchema)]
#[serde(transparent)]
#[schema(examples("#0054"))]
pub struct CardNumber(String);

impl CardNumber {
    /// Writes a number as it is shown.
    #[must_use]
    pub fn new(number: u32) -> Self {
        Self(format!("#{number:04}"))
    }

    /// The number as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A card, as the API gives it. Its board and its number together name it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
pub struct Card {
    /// The board that it is on.
    pub board: Board,
    /// Its number on that board.
    pub number: CardNumber,
    /// Its title. It can be text from an agent: a client MUST show it as text, and MUST NOT run it.
    pub title: String,
    /// The link that opens it, or its board where a card has no link of its own. So two cards can have the same one. It can begin with
    /// `http:` when the board is on this computer. A client MUST NOT follow one that begins with `javascript:` or `data:`.
    pub url: String,
}

impl Card {
    /// What names it. Two cards with the same one are the same card.
    #[must_use]
    pub fn key(&self) -> CardKey {
        CardKey {
            board: self.board.id.clone(),
            number: self.number.clone(),
        }
    }
}

/// What names a card, whatever its title or its link are now.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CardKey {
    /// The ID of its board.
    pub board: String,
    /// Its number on that board.
    pub number: CardNumber,
}

/// An agent signed a card with the link to its own chat, and that signature counts.
///
/// Which signature counts, when two agents signed or one is broken, is in `docs/signing-a-card.md`. The source of the cards reads it,
/// and the floor never does.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Signature {
    /// The link, letter by letter as it was signed. The floor finds the agent by it, and by nothing else.
    pub link: String,
    /// When the agent signed. When an agent signed several cards, the one that it signed last is the one that it works on.
    pub at: Timestamp,
}

/// A card is in a lane that says that it needs a person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CardCall {
    /// What the person has to do, as whoever moved the card wrote it. `None` when nobody wrote it, and never an empty text. The page then shows the card's title,
    /// so a source MUST NOT put the title here.
    pub what: Option<String>,
    /// The link with which the agent that calls signed. `None` when no signature counts.
    pub signed: Option<String>,
    /// When the card came into that lane.
    pub since: Timestamp,
}

/// Everything that one source of cards knows about one card.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CardFacts {
    /// Which card, and how it is shown.
    pub card: Card,
    /// The agents that work on it, for their `ticket`. It MUST be empty when the work on the card is over.
    pub worked_on: Vec<Signature>,
    /// That it needs a person. `None` in every other lane.
    pub call: Option<CardCall>,
}

impl CardFacts {
    /// A card that nobody works on, and that needs nobody.
    #[must_use]
    pub const fn new(card: Card) -> Self {
        Self {
            card,
            worked_on: Vec::new(),
            call: None,
        }
    }
}
