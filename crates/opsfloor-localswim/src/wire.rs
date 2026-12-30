//! What localswim answers, as far as we use it. All of it was tried on 2026-12-30.
//!
//! What we do not name is passed over. What we name and is not there, or has another type, makes the answer one that we do not know.

use jiff::Timestamp;
use serde::{Deserialize, de::DeserializeOwned};

use crate::problem::What;

/// One page of a list.
pub(crate) trait Page: DeserializeOwned {
    type Item;

    /// What the log calls the list.
    const WHAT: What;

    fn next_cursor(&self) -> Option<&str>;

    fn items(self) -> Vec<Self::Item>;
}

#[derive(Debug, Deserialize)]
pub(crate) struct BoardsPage {
    boards: Vec<Listed>,
    next_cursor: Option<String>,
}

/// A board in the list of all boards.
#[derive(Debug, Deserialize)]
pub(crate) struct Listed {
    pub(crate) id: String,
    /// It grows by one with everything that is written on the board.
    pub(crate) revision: Option<u64>,
    pub(crate) availability: Availability,
    /// What keeps localswim from the board.
    pub(crate) error_code: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Availability {
    Open,
    Closed,
    /// localswim is not done with it, or cannot open it.
    #[serde(other)]
    Other,
}

/// The whole board, with every card that is not archived.
#[derive(Debug, Deserialize)]
pub(crate) struct Whole {
    pub(crate) board: Board,
    pub(crate) lanes: Vec<Lane>,
    pub(crate) cards: Vec<Card>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Board {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) revision: u64,
    /// When its last revision was made.
    pub(crate) updated_at: Timestamp,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Lane {
    pub(crate) id: String,
    #[serde(rename = "role")]
    pub(crate) role: Role,
}

/// What a lane is for, whatever its label says.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    /// A person has to do something.
    NeedsInput,
    /// The work is over.
    Completed,
    /// Neither: `ordinary`, `blocked`, `ready_for_review`, and what may come.
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Card {
    pub(crate) id: String,
    pub(crate) created_at: Timestamp,
    pub(crate) ticket: u32,
    pub(crate) title: String,
    pub(crate) lane_id: String,
    pub(crate) archived: bool,
    pub(crate) comment_count: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UsersPage {
    users: Vec<User>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct User {
    pub(crate) id: String,
    pub(crate) kind: Kind,
}

/// Who a user is. Another kind is one that we do not know: it could sign or not, and nobody could say.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Human,
    /// All agents are one user of this kind.
    Bot,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CommentsPage {
    comments: Vec<Comment>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Comment {
    pub(crate) id: String,
    pub(crate) created_at: Timestamp,
    pub(crate) text: String,
    pub(crate) author_id: String,
}

/// The activity of a board, in the view `monitor`: small, and it says which cards.
#[derive(Debug, Deserialize)]
pub(crate) struct TouchesPage {
    activities: Vec<Touch>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Touch {
    pub(crate) revision: u64,
    pub(crate) at: Timestamp,
    /// Empty when it is about the board, a lane or a rule.
    pub(crate) cards: Vec<Touched>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Touched {
    pub(crate) card_id: String,
}

/// The activity of one card, in the view `full`: it says which comment, and from which lane to which.
#[derive(Debug, Deserialize)]
pub(crate) struct EntriesPage {
    activities: Vec<Entry>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Entry {
    pub(crate) revision: u64,
    pub(crate) at: Timestamp,
    pub(crate) resource_type: String,
    pub(crate) resource_id: String,
    pub(crate) field: Option<String>,
    pub(crate) before: Option<String>,
    pub(crate) after: Option<String>,
}

macro_rules! page {
    ($page:ty, $items:ident: $item:ty, $what:literal) => {
        impl Page for $page {
            type Item = $item;

            const WHAT: What = $what;

            fn next_cursor(&self) -> Option<&str> {
                self.next_cursor.as_deref()
            }

            fn items(self) -> Vec<$item> {
                self.$items
            }
        }
    };
}

page!(BoardsPage, boards: Listed, "the list of boards");
page!(UsersPage, users: User, "the users of a board");
page!(CommentsPage, comments: Comment, "the comments of a card");
page!(TouchesPage, activities: Touch, "what was changed on a board");
page!(EntriesPage, activities: Entry, "the history of a card");
