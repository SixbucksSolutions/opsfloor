//! What is known of every open board, and one look at what has changed.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use futures::future::{join_all, try_join_all};
use jiff::Timestamp;
use opsfloor_core::card::{self, CardFacts, CardNumber};
use tracing::warn;

use crate::{
    client::Client,
    comment::Mark,
    history::{Marked, Reading, Step, Unclear, read, without_order},
    problem::Problem,
    wire::{
        Availability, BoardsPage, Card, CommentsPage, EntriesPage, Kind, Listed, Role, TouchesPage,
        UsersPage,
    },
};

/// After this many cards, reading the whole board is less work.
const CARDS_AT_ONCE: usize = 32;
/// How often a card is read when what we have of it does not fit together.
const CARD_TRIES: usize = 3;
/// localswim wants a span of time for the activity. Its clock is not ours, so the span has no real end.
const FIRST_TIME: &str = "2000-01-01 00:00:00+00:00";
const LAST_TIME: &str = "2099-12-31 23:59:59+00:00";

/// Every open board, as it was at the last look. It starts empty with each connection.
#[derive(Default)]
pub(crate) struct Boards {
    by_id: BTreeMap<String, Board>,
    /// Those that the log has a word about.
    odd: BTreeSet<String>,
}

/// An open board.
#[derive(Clone)]
struct Board {
    /// Up to which revision everything is known.
    revision: u64,
    /// When that revision was made, by localswim's clock.
    at: Timestamp,
    ground: Ground,
    /// The cards that an agent works on or that need a person, by localswim's ID.
    cards: HashMap<String, CardFacts>,
}

/// What a card is read against.
#[derive(Clone)]
struct Ground {
    board: card::Board,
    link: String,
    lanes: HashMap<String, Role>,
    users: HashMap<String, Kind>,
}

/// What was written on a board since the last look.
struct Changes {
    revision: u64,
    at: Timestamp,
    cards: BTreeSet<String>,
}

impl Boards {
    /// Finds out what has changed. When it fails, what it could read is kept, and the rest is read by the next look.
    pub(crate) async fn look(&mut self, client: &Client) -> Result<(), Problem> {
        let listed = client.list::<BoardsPage>("boards", &[]).await?;
        for board in &listed {
            // Nobody has seen one. It calls nobody, since it is closed, but somebody may wonder.
            if board.availability == Availability::Closed
                && board.error_code.is_some()
                && self.odd.insert(board.id.clone())
            {
                warn!(
                    board = board.id,
                    "localswim names an error for a board that is closed. The board is passed over like any closed one"
                );
            }
        }
        let (open, others): (Vec<_>, Vec<_>) = listed
            .into_iter()
            .filter(|board| board.availability != Availability::Closed)
            .partition(|board| {
                board.availability == Availability::Open
                    && board.error_code.is_none()
                    && board.revision.is_some()
            });
        self.by_id
            .retain(|id, _| open.iter().any(|board| board.id == *id));

        let changed = open.iter().filter_map(|listed| {
            let known = self.by_id.get(&listed.id);
            (known.map(|known| known.revision) != listed.revision)
                .then(|| Board::read(client, listed, known))
        });
        let mut result = if others.is_empty() {
            Ok(())
        } else {
            Err(Problem::Board)
        };
        for read in join_all(changed).await {
            match read {
                Ok(board) => {
                    self.by_id.insert(board.ground.board.id.clone(), board);
                }
                Err(why) if why.is_of_connection() => return Err(why),
                Err(why) => result = Err(why),
            }
        }
        result
    }

    /// Every card that an agent works on or that needs a person, always in the same order.
    pub(crate) fn cards(&self) -> Vec<CardFacts> {
        let mut cards: Vec<_> = self
            .by_id
            .values()
            .flat_map(|board| board.cards.values().cloned())
            .collect();
        cards.sort_by_cached_key(|facts| facts.card.key());
        cards
    }
}

impl Board {
    async fn read(client: &Client, listed: &Listed, known: Option<&Self>) -> Result<Self, Problem> {
        let named = listed.revision.ok_or(Problem::Board)?;
        if let Some(known) = known {
            match known.follow(client, named).await {
                Ok(Some(board)) => return Ok(board),
                // Something is not as it was when the whole board was read, so that is done again.
                Ok(None) | Err(Problem::Moving) => {}
                Err(why) => return Err(why),
            }
        }
        let board = Self::whole(client, &listed.id).await?;
        // What is older than the list lacks something that is known to be there.
        if board.revision < named {
            return Err(Problem::Moving);
        }
        Ok(board)
    }

    async fn whole(client: &Client, id: &str) -> Result<Self, Problem> {
        let whole = client.whole(id).await?;
        if whole.board.id != id {
            return Err(Problem::Form("a board"));
        }
        let users = client
            .list::<UsersPage>("users", &[("board_id", id)])
            .await?;
        let board = card::Board {
            id: whole.board.id,
            name: whole.board.name,
        };
        let ground = Ground {
            link: client.link(&board),
            board,
            lanes: whole
                .lanes
                .into_iter()
                .map(|lane| (lane.id, lane.role))
                .collect(),
            users: users.into_iter().map(|user| (user.id, user.kind)).collect(),
        };
        let cards = whole.cards.into_iter().map(async |card| {
            let id = card.id.clone();
            Ok::<_, Problem>((id, ground.card(client, card).await?))
        });
        let cards = try_join_all(cards)
            .await?
            .into_iter()
            .filter_map(|(id, facts)| Some((id, facts?)))
            .collect();
        Ok(Self {
            revision: whole.board.revision,
            at: whole.board.updated_at,
            ground,
            cards,
        })
    }

    /// Reads only the cards that were touched since, up to the revision that the list named. `None` when that is not enough.
    async fn follow(&self, client: &Client, named: u64) -> Result<Option<Self>, Problem> {
        let Some(changes) = self.changes(client, named).await? else {
            return Ok(None);
        };
        let cards = changes.cards.into_iter().map(async |id| {
            let facts = match client.card(&id).await? {
                Some(card) => self.ground.card(client, card).await?,
                None => None,
            };
            Ok::<_, Problem>((id, facts))
        });
        let mut board = self.clone();
        for (id, facts) in try_join_all(cards).await? {
            match facts {
                Some(facts) => board.cards.insert(id, facts),
                None => board.cards.remove(&id),
            };
        }
        board.revision = changes.revision;
        board.at = changes.at;
        Ok(Some(board))
    }

    /// `None` when the activity does not account for every revision since, up to the one that the list named, when it has something that is about no card, or when it is
    /// about too many.
    async fn changes(&self, client: &Client, named: u64) -> Result<Option<Changes>, Problem> {
        let query = [
            ("board_id", self.ground.board.id.as_str()),
            ("view", "monitor"),
            (
                "from",
                &self.at.strftime("%Y-%m-%d %H:%M:%S+00:00").to_string(),
            ),
            ("to", LAST_TIME),
        ];
        let mut changes = Changes {
            revision: self.revision,
            at: self.at,
            cards: BTreeSet::new(),
        };
        let touches = client.list::<TouchesPage>("activities", &query).await?;
        for touch in touches {
            // Those of the same second, which are known.
            if touch.revision <= self.revision {
                continue;
            }
            // One revision can have several entries, one after the other.
            let is_next = [changes.revision, changes.revision + 1].contains(&touch.revision);
            if !is_next || touch.cards.is_empty() {
                return Ok(None);
            }
            changes.revision = touch.revision;
            changes.at = touch.at;
            changes
                .cards
                .extend(touch.cards.into_iter().map(|card| card.card_id));
        }
        // The list can name an older one than we know, when somebody put an old board back.
        let is_enough = named > self.revision
            && changes.revision >= named
            && changes.cards.len() <= CARDS_AT_ONCE;
        Ok(is_enough.then_some(changes))
    }
}

impl Ground {
    /// Reads what a card says. `None` when nobody works on it and it needs nobody.
    async fn card(&self, client: &Client, mut card: Card) -> Result<Option<CardFacts>, Problem> {
        for _try in 1..CARD_TRIES {
            match self.card_once(client, &card).await? {
                Ok(facts) => return Ok(facts),
                Err(Unsure { .. }) => match client.card(&card.id).await? {
                    Some(newer) => card = newer,
                    None => return Ok(None),
                },
            }
        }
        Ok(match self.card_once(client, &card).await? {
            Ok(facts) => facts,
            Err(Unsure { facts }) => {
                warn!(
                    board = self.board.id,
                    card = card.ticket,
                    "The comments of a card do not fit its history. So nobody is named for it"
                );
                facts
            }
        })
    }

    async fn card_once(
        &self,
        client: &Client,
        card: &Card,
    ) -> Result<Result<Option<CardFacts>, Unsure>, Problem> {
        // A lane that was made since the board was read.
        let role = *self.lanes.get(&card.lane_id).ok_or(Problem::Moving)?;
        if card.archived || role == Role::Completed {
            return Ok(Ok(None));
        }
        let needs_now = role == Role::NeedsInput;
        let marked = if card.comment_count == 0 {
            Vec::new()
        } else {
            self.marked(client, card).await?
        };
        let is_signed = marked.iter().any(|one| matches!(one.mark, Mark::Work(_)));
        if !needs_now && !is_signed {
            return Ok(Ok(None));
        }
        let steps = self.steps(client, card).await?;
        Ok(match read(&marked, &steps, needs_now, card.created_at) {
            Ok(reading) => Ok(self.facts(card, reading)),
            Err(Unclear) => Err(Unsure {
                facts: self.facts(card, without_order(&steps, needs_now, card.created_at)),
            }),
        })
    }

    /// The comments of agents that sign or call.
    async fn marked(&self, client: &Client, card: &Card) -> Result<Vec<Marked>, Problem> {
        let query = [("board_id", self.board.id.as_str()), ("card_id", &card.id)];
        let mut marked = Vec::new();
        for comment in client.list::<CommentsPage>("comments", &query).await? {
            // A user that was made since the board was read.
            let kind = self.users.get(&comment.author_id).ok_or(Problem::Moving)?;
            if *kind == Kind::Human {
                continue;
            }
            marked.extend(Mark::of(&comment.text).map(|mark| Marked {
                id: comment.id,
                at: comment.created_at,
                mark,
            }));
        }
        Ok(marked)
    }

    async fn steps(&self, client: &Client, card: &Card) -> Result<Vec<Step>, Problem> {
        let query = [
            ("board_id", self.board.id.as_str()),
            ("card_id", &card.id),
            ("view", "full"),
            ("from", FIRST_TIME),
            ("to", LAST_TIME),
        ];
        let mut entries = client.list::<EntriesPage>("activities", &query).await?;
        // They come in this order already. Those of one revision stay as they are.
        entries.sort_by_key(|entry| entry.revision);
        // A lane that is not there anymore needed nobody, as far as we know. So an old call is rather dropped than kept.
        let needs = |lane: Option<String>| {
            lane.is_some_and(|lane| self.lanes.get(&lane) == Some(&Role::NeedsInput))
        };
        Ok(entries
            .into_iter()
            .filter_map(|entry| {
                if entry.resource_type == "comment" {
                    Some(Step::Comment(entry.resource_id))
                } else if entry.field.as_deref() == Some("lane_id") {
                    Some(Step::Move {
                        from_needs: needs(entry.before),
                        to_needs: needs(entry.after),
                        at: entry.at,
                    })
                } else {
                    None
                }
            })
            .collect())
    }

    fn facts(&self, card: &Card, reading: Reading) -> Option<CardFacts> {
        (reading.call.is_some() || reading.work.is_some()).then(|| CardFacts {
            card: card::Card {
                board: self.board.clone(),
                number: CardNumber::new(card.ticket),
                title: card.title.clone(),
                url: self.link.clone(),
            },
            worked_on: reading.work.into_iter().collect(),
            call: reading.call,
        })
    }
}

/// What we have of a card does not fit together.
struct Unsure {
    /// What is sure all the same.
    facts: Option<CardFacts>,
}
