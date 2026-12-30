//! Reads a whole card, by `docs/signing-a-card.md`, "Reading a card" and "Which comment is the newest".
//!
//! The order of what happened comes from the board's activity alone, never from a time or an ID.

use std::collections::HashMap;

use jiff::Timestamp;
use opsfloor_core::card::{CardCall, Signature};

use crate::comment::Mark;

/// A comment of an agent that signs or calls.
#[derive(Clone, Debug)]
pub(crate) struct Marked {
    /// localswim's ID of the comment.
    pub(crate) id: String,
    pub(crate) at: Timestamp,
    pub(crate) mark: Mark,
}

/// What happened to a card, in the order in which it did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    /// The comment with this ID was written.
    Comment(String),
    Move {
        /// Whether it left a lane that says that it needs a person.
        from_needs: bool,
        /// Whether it came into such a lane.
        to_needs: bool,
        at: Timestamp,
    },
}

/// What is known of a card.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Reading {
    pub(crate) call: Option<CardCall>,
    pub(crate) work: Option<Signature>,
}

/// The comments, the activity and the lane do not fit together, since something changed between two readings, or the activity lacks
/// something. The card has to be read again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Unclear;

/// Reads a card that is made at `made`, and is now in a lane that needs a person, or not.
pub(crate) fn read(
    marked: &[Marked],
    steps: &[Step],
    needs_now: bool,
    made: Timestamp,
) -> Result<Reading, Unclear> {
    let by_id: HashMap<&str, &Marked> = marked.iter().map(|one| (one.id.as_str(), one)).collect();
    let stay = Stay::of(steps, needs_now, made);
    if stay.needs != needs_now {
        return Err(Unclear);
    }

    let mut found = 0;
    let mut work = None;
    let mut call = None;
    for (place, step) in steps.iter().enumerate() {
        let Step::Comment(id) = step else { continue };
        let Some(one) = by_id.get(id.as_str()) else {
            continue;
        };
        found += 1;
        match &one.mark {
            Mark::Work(link) => work = Some((link, one.at)),
            Mark::Call { what, signed } if stay.left.is_none_or(|left| left < place) => {
                call = Some((what, signed));
            }
            Mark::Call { .. } => {}
        }
    }
    if found != by_id.len() {
        return Err(Unclear);
    }
    let (what, signed) = call.unwrap_or((&None, &None));
    Ok(Reading {
        call: needs_now.then(|| CardCall {
            what: what.clone(),
            signed: signed.clone(),
            since: stay.since,
        }),
        work: work.and_then(|(link, at)| {
            Some(Signature {
                link: link.clone()?,
                at,
            })
        }),
    })
}

/// What is sure of a card whose order is not known: where it is, and nothing about who wrote what.
pub(crate) fn without_order(steps: &[Step], needs_now: bool, made: Timestamp) -> Reading {
    Reading {
        call: needs_now.then(|| CardCall {
            what: None,
            signed: None,
            since: Stay::of(steps, needs_now, made).since,
        }),
        work: None,
    }
}

/// The card's time in the lanes that need a person.
struct Stay {
    /// Whether it is there after the last move.
    needs: bool,
    /// When it came there the last time. A card that was never moved there has been there since it was made.
    since: Timestamp,
    /// Which step took it away the last time.
    left: Option<usize>,
}

impl Stay {
    fn of(steps: &[Step], needs_now: bool, made: Timestamp) -> Self {
        let starts_in = steps.iter().find_map(|step| match step {
            Step::Move { from_needs, .. } => Some(*from_needs),
            Step::Comment(_) => None,
        });
        let mut stay = Self {
            needs: starts_in.unwrap_or(needs_now),
            since: made,
            left: None,
        };
        for (place, step) in steps.iter().enumerate() {
            let Step::Move { to_needs, at, .. } = step else {
                continue;
            };
            match (stay.needs, *to_needs) {
                (false, true) => stay.since = *at,
                (true, false) => stay.left = Some(place),
                (true, true) | (false, false) => {}
            }
            stay.needs = *to_needs;
        }
        stay
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::tests::cases;

    const NEEDS: &str = "needs_input";

    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Event {
        Agent(String),
        Person(String),
        Lane(String),
        Archived(bool),
    }

    #[derive(Deserialize)]
    struct Whole {
        case: String,
        events: Vec<Event>,
        needs: Option<String>,
        answer: Option<String>,
        works: Option<String>,
    }

    #[derive(Deserialize)]
    struct Comment {
        id: String,
        created_at: Timestamp,
        text: String,
    }

    #[derive(Deserialize)]
    struct Entry {
        at: Timestamp,
        comment: Option<String>,
        lane: Option<String>,
    }

    #[derive(Deserialize)]
    struct Within {
        case: String,
        comments: Vec<Comment>,
        activity: Vec<Entry>,
        needs: Option<String>,
        answer: Option<String>,
        works: Option<String>,
    }

    fn at(second: usize) -> Timestamp {
        Timestamp::from_second(second.try_into().unwrap()).unwrap()
    }

    /// Reads it, and gives what the document names `needs`, `answer` and `works`.
    fn said(marked: &[Marked], steps: &[Step]) -> [Option<String>; 3] {
        let needs_now = steps
            .iter()
            .rev()
            .find_map(|step| match step {
                Step::Move { to_needs, .. } => Some(*to_needs),
                Step::Comment(_) => None,
            })
            .unwrap_or(false);
        let reading = read(marked, steps, needs_now, at(0))
            .unwrap_or_else(|Unclear| without_order(steps, needs_now, at(0)));
        let title = || Some("title".to_owned());
        [
            reading
                .call
                .as_ref()
                .and_then(|call| call.what.clone().or_else(title)),
            reading.call.and_then(|call| call.signed),
            reading.work.map(|work| work.link),
        ]
    }

    fn moves(from: &mut bool, lane: &str, at: Timestamp) -> Step {
        let to_needs = lane == NEEDS;
        let step = Step::Move {
            from_needs: *from,
            to_needs,
            at,
        };
        *from = to_needs;
        step
    }

    #[test]
    fn each_card_of_the_document_is_read_as_it_says() {
        let cases: Vec<Whole> = cases("### A whole card");
        assert_eq!(cases.len(), 24);
        for case in cases {
            let mut marked = Vec::new();
            let mut steps = Vec::new();
            let mut needs = false;
            let mut is_archived = false;
            for (second, event) in case.events.iter().enumerate() {
                let id = second.to_string();
                match event {
                    Event::Agent(text) => {
                        marked.extend(Mark::of(text).map(|mark| Marked {
                            id: id.clone(),
                            at: at(second),
                            mark,
                        }));
                        steps.push(Step::Comment(id));
                    }
                    // The source never reads the mark of what a person wrote. Here it would have been one.
                    Event::Person(text) => {
                        assert!(Mark::of(text).is_some(), "{}", case.case);
                        steps.push(Step::Comment(id));
                    }
                    Event::Lane(lane) => steps.push(moves(&mut needs, lane, at(second))),
                    Event::Archived(now) => is_archived = *now,
                }
            }
            // An archived card is not read at all. The made-up localswim shows that.
            let said = if is_archived {
                [None, None, None]
            } else {
                said(&marked, &steps)
            };
            assert_eq!(said, [case.needs, case.answer, case.works], "{}", case.case);
        }
    }

    #[test]
    fn within_one_second_the_activity_says_the_order() {
        let cases: Vec<Within> = cases("### Within one second");
        assert_eq!(cases.len(), 6);
        for case in cases {
            let marked: Vec<_> = case
                .comments
                .into_iter()
                .filter_map(|comment| {
                    Some(Marked {
                        id: comment.id,
                        at: comment.created_at,
                        mark: Mark::of(&comment.text)?,
                    })
                })
                .collect();
            let mut needs = false;
            let steps: Vec<_> = case
                .activity
                .into_iter()
                .map(|entry| match (entry.comment, entry.lane) {
                    (Some(id), None) => Step::Comment(id),
                    (None, Some(lane)) => moves(&mut needs, &lane, entry.at),
                    _ => panic!("{}", case.case),
                })
                .collect();
            let said = said(&marked, &steps);
            assert_eq!(said, [case.needs, case.answer, case.works], "{}", case.case);
        }
    }

    fn step(from_needs: bool, to_needs: bool, second: usize) -> Step {
        Step::Move {
            from_needs,
            to_needs,
            at: at(second),
        }
    }

    fn since(steps: &[Step]) -> Option<Timestamp> {
        let reading = read(&[], steps, true, at(1)).ok()?;
        Some(reading.call?.since)
    }

    #[test]
    fn a_card_calls_since_it_came_into_the_lane() {
        assert_eq!(since(&[]), Some(at(1)), "It was made there");
        assert_eq!(since(&[step(false, true, 5)]), Some(at(5)));
        let back = [
            step(false, true, 5),
            step(true, false, 6),
            step(false, true, 7),
        ];
        assert_eq!(since(&back), Some(at(7)));
        let between_two = [step(false, true, 5), step(true, true, 6)];
        assert_eq!(since(&between_two), Some(at(5)), "It never left");
    }

    #[test]
    fn a_lane_that_the_moves_do_not_lead_to_is_unclear() {
        let left = [step(false, true, 5), step(true, false, 6)];
        assert_eq!(read(&[], &left, true, at(1)), Err(Unclear));
        assert_eq!(
            read(&[], &[step(false, true, 5)], false, at(1)),
            Err(Unclear)
        );
    }
}
