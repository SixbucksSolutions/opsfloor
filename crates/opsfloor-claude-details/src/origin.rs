//! Where a chat comes from: which session started it, and which ones it was before a `/clear`.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! A chat's file has a line `derived-from` with a list of sessions. It is not documented. What stands here was tried on 2026-12-30
//! with Claude Code 2.1.358, and the README of `opsfloor-recordings` says more.
//!
//! - **An entry with `started`** says who started the session that it names there. Only those that name the chat itself count: a
//!   chat that was forked has the entries of the other one too. The first one is the direct starter. After it come earlier selves of
//!   the starter, and those above it.
//! - **`via: clear`** names the chat's own earlier self. The list of a chat in the Claude app still says who started it, and that of
//!   another chat does not. So its earlier selves have to be asked.
//! - **What is not understood MUST cost only the link.** It names nobody then, and the session is shown at the top.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use serde_json::Value;

/// The form of the line that we know.
const VERSION: u64 = 1;

/// One entry that says who started a session.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Start {
    /// The session that was started.
    started: String,
    /// Who started it. `None` when it was no session of this machine, or something that we do not know.
    by: Option<String>,
}

/// What the last line `derived-from` of a chat says.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Origin {
    starts: Vec<Start>,
    /// What the chat was before a `/clear`.
    earlier: Vec<String>,
}

impl Origin {
    /// Reads the line. One that is not understood says nothing.
    pub(crate) fn from_line(line: &Value) -> Self {
        Self::read(line).unwrap_or_default()
    }

    /// A chat that was this one before.
    pub(crate) fn cleared(earlier: &str) -> Self {
        Self {
            starts: Vec::new(),
            earlier: vec![earlier.to_owned()],
        }
    }

    fn read(line: &Value) -> Option<Self> {
        if line.get("v")?.as_u64()? != VERSION {
            return None;
        }
        let mut origin = Self::default();
        for entry in line.get("sessions")?.as_array()? {
            let entry = entry.as_object()?;
            let text = |key: &str| entry.get(key).and_then(Value::as_str);
            let session = text("id")
                .filter(|_| text("type") == Some("claude_code_session"))
                .filter(|id| is_id(id));
            match (text("via")?, text("started")) {
                (via, Some(started)) => origin.starts.push(Start {
                    started: started.to_owned(),
                    by: session
                        .filter(|_| ["launch", "subprocess"].contains(&via))
                        .map(str::to_owned),
                }),
                ("clear", None) => origin.earlier.extend(session.map(str::to_owned)),
                // What stands before this was taken over from the other chat, and that one goes on by itself
                ("fork", None) => origin.earlier.clear(),
                // Such as `compact`, which names the chat itself
                _ => {}
            }
        }
        Some(origin)
    }
}

/// Whether it can be the ID of a session. It becomes the name of a file that is looked for.
fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// What is known of one chat, whether it runs or is an earlier self of one that does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Past<'chats> {
    pub(crate) origin: &'chats Origin,
    /// The time of its first line that has one.
    pub(crate) began: Option<Timestamp>,
}

/// A chat and all that it was before, the newest first. `of` says what is known of a chat.
pub(crate) fn selves<'chats>(
    chat: &'chats str,
    of: impl Fn(&str) -> Option<Past<'chats>>,
) -> Vec<&'chats str> {
    let mut selves = vec![chat];
    let mut at = 0;
    while let Some(past) = selves.get(at).map(|chat| of(chat)) {
        for earlier in past.iter().flat_map(|past| &past.origin.earlier) {
            if !selves.contains(&earlier.as_str()) {
                selves.push(earlier);
            }
        }
        at += 1;
    }
    selves
}

/// Who started each of these sessions, which all run now. One that nobody started, as far as we know, is left out.
///
/// The one that is named runs now, when it does: it is what the starter became by `/clear`. No session is its own parent, and no
/// two are each other's, also not over others between them.
pub(crate) fn parents<'chats>(
    live: &BTreeSet<&'chats str>,
    of: impl Fn(&str) -> Option<Past<'chats>>,
) -> BTreeMap<&'chats str, &'chats str> {
    let selves: BTreeMap<&str, Vec<&str>> =
        live.iter().map(|chat| (*chat, selves(chat, &of))).collect();
    let mut now = BTreeMap::new();
    for (chat, selves) in &selves {
        for one in selves {
            now.insert(*one, *chat);
        }
    }
    // One that still runs under its old ID is itself
    now.extend(live.iter().map(|chat| (*chat, *chat)));

    let mut parents = BTreeMap::new();
    for (chat, selves) in &selves {
        // The oldest one knows best: a later one can also name who opened the chat again
        let start = selves.iter().rev().find_map(|one| {
            of(one)?.origin.starts.iter().find(|start| {
                let by = start.by.as_deref();
                start.started == *one && by.is_none_or(|by| !selves.contains(&by))
            })
        });
        if let Some(by) = start.and_then(|start| start.by.as_deref()) {
            let parent = now.get(by).copied().unwrap_or(by);
            if parent != *chat {
                parents.insert(*chat, parent);
            }
        }
    }

    let began = |chat: &str| {
        let selves = selves.get(chat).into_iter().flatten();
        selves.filter_map(|one| of(one)?.began).min()
    };
    for chat in live {
        let mut way = vec![*chat];
        while let Some(parent) = way.last().and_then(|last| parents.get(last)).copied() {
            if let Some(at) = way.iter().position(|one| *one == parent) {
                // A session can open an older one again. The one that began first was not started by one that came later
                let circle = way.iter().skip(at);
                if let Some(first) = circle.min_by_key(|one| (began(one), **one)) {
                    parents.remove(first);
                }
                break;
            }
            way.push(parent);
        }
    }
    parents
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The chats of a test, each with its entries and the second in which it began.
    struct Chats(BTreeMap<&'static str, (Origin, i64)>);

    impl Chats {
        fn new<const COUNT: usize>(chats: [(&'static str, i64, Value); COUNT]) -> Self {
            let read = |sessions: Value| {
                Origin::from_line(&json!({"type": "derived-from", "v": 1, "sessions": sessions}))
            };
            Self(
                chats
                    .into_iter()
                    .map(|(chat, began, sessions)| (chat, (read(sessions), began)))
                    .collect(),
            )
        }

        /// `child < parent` for each session that has one, when these run.
        fn parents(&self, live: &[&'static str]) -> Vec<String> {
            let of = |chat: &str| {
                let (origin, began) = self.0.get(chat)?;
                Some(Past {
                    origin,
                    began: Timestamp::from_second(*began).ok(),
                })
            };
            parents(&live.iter().copied().collect(), of)
                .into_iter()
                .map(|(child, parent)| format!("{child} < {parent}"))
                .collect()
        }
    }

    fn by(via: &str, by: &str, started: &str) -> Value {
        json!({"type": "claude_code_session", "id": by, "via": via, "started": started})
    }

    fn nobody(started: &str) -> Value {
        json!({"type": "unknown", "id": null, "via": "launch", "started": started})
    }

    fn was(earlier: &str) -> Value {
        json!({"type": "claude_code_session", "id": earlier, "via": "clear"})
    }

    #[test]
    fn a_child_stands_under_what_its_starter_is_now() {
        // As the Claude app writes it: `lead3` was cleared twice, and started a child before, between and after
        let chats = Chats::new([
            ("lead1", 1, json!([nobody("lead1")])),
            (
                "lead2",
                3,
                json!([
                    nobody("lead2"),
                    by("launch", "lead1", "lead2"),
                    was("lead1")
                ]),
            ),
            (
                "lead3",
                5,
                json!([
                    nobody("lead3"),
                    by("launch", "lead2", "lead3"),
                    by("launch", "lead1", "lead3"),
                    was("lead2")
                ]),
            ),
            (
                "one",
                2,
                json!([by("launch", "lead1", "one"), nobody("one")]),
            ),
            (
                "two",
                4,
                json!([
                    by("launch", "lead2", "two"),
                    by("launch", "lead1", "two"),
                    nobody("two")
                ]),
            ),
            (
                "three",
                6,
                json!([
                    by("launch", "lead3", "three"),
                    by("launch", "lead2", "three"),
                    by("launch", "lead1", "three"),
                    nobody("three")
                ]),
            ),
        ]);
        assert_eq!(chats.parents(&["lead1", "one"]), ["one < lead1"]);
        assert_eq!(
            chats.parents(&["lead2", "one", "two"]),
            ["one < lead2", "two < lead2"]
        );
        assert_eq!(
            chats.parents(&["lead3", "one", "two", "three"]),
            ["one < lead3", "three < lead3", "two < lead3"]
        );
        // While it does not run, only the old name is known
        assert_eq!(chats.parents(&["one"]), ["one < lead1"]);
        // Somebody opened the old one again, so both run
        assert_eq!(
            chats.parents(&["lead1", "lead3", "one", "three"]),
            ["one < lead1", "three < lead3"]
        );
    }

    #[test]
    fn a_child_that_was_cleared_keeps_its_starter() {
        // Outside of the app, the new list names the old self alone
        let chats = Chats::new([
            ("lead", 1, json!([])),
            ("child1", 2, json!([by("subprocess", "lead", "child1")])),
            ("child2", 3, json!([was("child1")])),
            // And another session opened this one again
            (
                "child3",
                4,
                json!([was("child2"), by("subprocess", "other", "child3")]),
            ),
        ]);
        assert_eq!(chats.parents(&["lead", "child2"]), ["child2 < lead"]);
        assert_eq!(
            chats.parents(&["lead", "child3", "other"]),
            ["child3 < lead"]
        );
    }

    #[test]
    fn a_child_of_the_app_that_was_cleared_keeps_its_starter() {
        // Not seen yet: put together from the lists of a child and of a cleared session. The first file may be gone
        for sessions in [
            json!([
                by("launch", "lead", "child2"),
                nobody("child2"),
                by("launch", "child1", "child2"),
                was("child1")
            ]),
            json!([
                by("launch", "child1", "child2"),
                by("launch", "lead", "child2"),
                nobody("child2"),
                was("child1")
            ]),
        ] {
            let chats = Chats::new([("lead", 1, json!([])), ("child2", 3, sessions)]);
            assert_eq!(chats.parents(&["lead", "child2"]), ["child2 < lead"]);
        }
    }

    #[test]
    fn a_fork_is_not_what_the_other_chat_became() {
        let chats = Chats::new([
            ("lead1", 1, json!([])),
            ("lead2", 2, json!([was("lead1")])),
            (
                "fork",
                4,
                json!([
                    was("lead1"),
                    by("subprocess", "stranger", "lead2"),
                    json!({"type": "claude_code_session", "id": "lead2", "via": "fork"}),
                    by("subprocess", "starter", "fork")
                ]),
            ),
            ("child", 3, json!([by("launch", "lead1", "child")])),
        ]);
        assert_eq!(
            chats.parents(&["lead2", "fork", "child"]),
            ["child < lead2", "fork < starter"]
        );
        assert_eq!(
            chats.parents(&["fork", "child"]),
            ["child < lead1", "fork < starter"]
        );
    }

    #[test]
    fn no_session_is_above_itself() {
        let chats = Chats::new([
            // Its own old self and itself, as a starter
            (
                "self2",
                9,
                json!([
                    by("launch", "self2", "self2"),
                    by("launch", "self1", "self2"),
                    was("self1")
                ]),
            ),
            ("old", 1, json!([by("subprocess", "young", "old")])),
            ("young", 2, json!([by("launch", "old", "young")])),
            // A circle of three, and one that only leads to it
            ("a", 5, json!([by("launch", "c", "a")])),
            ("b", 3, json!([by("launch", "a", "b")])),
            ("c", 4, json!([by("launch", "b", "c")])),
            ("d", 1, json!([by("launch", "a", "d")])),
            // Two that name each other as what they were
            ("x", 1, json!([was("y")])),
            ("y", 2, json!([was("x")])),
        ]);
        assert_eq!(chats.parents(&["self2"]), Vec::<String>::new());
        assert_eq!(chats.parents(&["old", "young"]), ["young < old"]);
        assert_eq!(
            chats.parents(&["a", "b", "c", "d"]),
            ["a < c", "c < b", "d < a"]
        );
        assert_eq!(chats.parents(&["x", "y"]), Vec::<String>::new());
    }

    #[test]
    fn in_a_circle_the_first_self_says_who_began_first() {
        let chats = Chats::new([
            ("lead1", 1, json!([])),
            (
                "lead2",
                3,
                json!([was("lead1"), by("subprocess", "child", "lead2")]),
            ),
            ("child", 2, json!([by("launch", "lead1", "child")])),
        ]);
        assert_eq!(chats.parents(&["lead2", "child"]), ["child < lead2"]);
    }

    #[test]
    fn what_is_not_understood_names_nobody() {
        let good = json!([by("launch", "lead", "child"), was("before")]);
        let line =
            |v: Value, sessions: Value| Origin::from_line(&json!({"v": v, "sessions": sessions}));
        assert_eq!(line(json!(1), good.clone()).starts.len(), 1);
        for bad in [
            line(json!(2), good.clone()),
            line(json!("1"), good.clone()),
            line(json!(1), json!({"0": by("launch", "lead", "child")})),
            line(json!(1), json!(["lead"])),
            line(json!(1), json!([{"id": "lead", "started": "child"}])),
            Origin::from_line(&json!({"sessions": good})),
            Origin::from_line(&json!({"v": 1})),
            Origin::from_line(&json!("derived-from")),
        ] {
            assert_eq!(bad, Origin::default());
        }
    }

    #[test]
    fn a_starter_that_we_do_not_know_hides_those_above_it() {
        for first in [
            nobody("child"),
            json!({"type": "codex_session", "id": "lead", "via": "launch", "started": "child"}),
            by("schedule", "lead", "child"),
            by("launch", "../lead", "child"),
            json!({"type": "claude_code_session", "id": 7, "via": "launch", "started": "child"}),
        ] {
            let chats = Chats::new([("child", 1, json!([first, by("launch", "above", "child")]))]);
            assert_eq!(chats.parents(&["child"]), Vec::<String>::new());
        }
    }
}
