//! One line of a thread's file, and only what OpsFloor needs of it.
//!
//! A line holds text of the chat, so nothing here can be printed: no type has a `Debug`. What has another form than the one that is known is
//! taken for missing, and does not spoil the rest of the line.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};

use super::script::{self, Uses};
use crate::thread::Failure;

/// How many characters of a title are kept.
const TITLE: usize = 200;

/// What the Codex app and the editors put in front of what a person wrote, when they add something of their own. Codex takes what is behind it for
/// the title (read in its source at 0.180.0 on 2026-12-30).
const REQUEST: &str = "## My request for Codex:";

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Line {
    #[serde(deserialize_with = "loose")]
    pub(super) timestamp: Option<String>,
    /// The number of the line in the thread. In a file that goes on from another one it does not begin at 0.
    #[serde(deserialize_with = "loose")]
    pub(super) ordinal: Option<u64>,
    #[serde(rename = "type", deserialize_with = "loose")]
    pub(super) kind: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) payload: Payload,
}

/// The fields of every kind of line together, since the kind can stand behind them.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Payload {
    #[serde(rename = "type", deserialize_with = "loose")]
    pub(super) kind: Option<String>,

    // Of the first line
    #[serde(deserialize_with = "loose")]
    pub(super) id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) session_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) parent_thread_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) source: Source,
    #[serde(deserialize_with = "loose")]
    pub(super) thread_source: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) agent_path: Option<String>,
    /// Which line is the first one that is not copied from the parent.
    #[serde(deserialize_with = "loose")]
    pub(super) subagent_history_start_ordinal: Option<u64>,
    /// Where the lines before the first one are, when somebody went back to an earlier message.
    #[serde(deserialize_with = "loose")]
    pub(super) history_base: HistoryBase,

    // What the thread runs on
    #[serde(deserialize_with = "loose")]
    pub(super) cwd: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) model: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) effort: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) thread_settings: Option<Settings>,
    #[serde(deserialize_with = "loose")]
    pub(super) approval_policy: Policy,

    // Of a turn
    #[serde(deserialize_with = "loose")]
    pub(super) turn_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) turn_attribution: Option<Attribution>,
    #[serde(deserialize_with = "loose")]
    pub(super) error: Failed,

    // Of a call and its output
    #[serde(deserialize_with = "loose")]
    pub(super) call_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) name: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) namespace: Option<String>,
    /// The script of an `exec`.
    #[serde(deserialize_with = "loose")]
    pub(super) input: Uses,
    #[serde(deserialize_with = "loose")]
    pub(super) arguments: Waits,
    #[serde(deserialize_with = "loose")]
    pub(super) output: Running,

    /// What is finished, in a thread of today.
    #[serde(deserialize_with = "loose")]
    pub(super) item: Item,

    // The same in a thread that an older Codex began, where a message has no `item`
    #[serde(deserialize_with = "loose")]
    pub(super) message: Title,
    #[serde(deserialize_with = "loose")]
    pub(super) delivery: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) questions: Several,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct HistoryBase {
    /// The ID of a file. Codex calls it that of a thread, which it is only for a thread's first file.
    #[serde(deserialize_with = "loose")]
    pub(super) thread_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) end_ordinal_exclusive: Option<u64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    #[serde(deserialize_with = "loose")]
    pub(super) cwd: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) model: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) reasoning_effort: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) service_tier: Option<String>,
}

/// Who or what began a turn.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Attribution {
    #[serde(deserialize_with = "loose")]
    pub(super) turn_trigger: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) parent_turn_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) initiating_agent_path: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Item {
    #[serde(rename = "type", deserialize_with = "loose")]
    pub(super) kind: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) delivery: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) questions: Several,
    #[serde(deserialize_with = "loose")]
    pub(super) content: Title,
}

/// What made a thread: a word for a chat, and more than that for what another thread or Codex itself started.
#[derive(Default)]
pub(super) enum Source {
    #[default]
    Missing,
    Word(String),
    Made(Made),
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Made {
    #[serde(deserialize_with = "loose")]
    pub(super) subagent: Option<By>,
    #[serde(deserialize_with = "loose")]
    pub(super) internal: Option<String>,
}

/// Another thread or Codex itself made it.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct By {
    #[serde(deserialize_with = "loose")]
    pub(super) thread_spawn: Option<Spawn>,
    #[serde(deserialize_with = "loose")]
    pub(super) other: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Spawn {
    #[serde(deserialize_with = "loose")]
    pub(super) parent_thread_id: Option<String>,
    #[serde(deserialize_with = "loose")]
    pub(super) agent_path: Option<String>,
}

/// What a `wait` was given. For every other call it is empty.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Waits {
    /// The script that it waits for.
    #[serde(deserialize_with = "loose")]
    pub(super) cell_id: Option<String>,
    /// How long it waits.
    #[serde(deserialize_with = "loose")]
    pub(super) yield_time_ms: Option<u64>,
}

/// The cell of a script that still runs, as its output says. The rest of the output is not kept.
#[derive(Default)]
pub(super) struct Running(pub(super) Option<String>);

/// What Codex puts in front of that ID (read in its source at 0.180.0, and seen on 2026-12-30).
const RUNNING: &str = "Script running with cell ID ";

/// When Codex asks for permission.
#[derive(Clone, Copy, Default)]
pub(super) struct Policy {
    /// Codex refuses more access by itself, and asks neither its reviewer nor a person. `false` for a policy that is not known.
    pub(super) refuses_access: bool,
}

/// A policy that says for each sort of prompt whether Codex asks.
#[derive(Default, Deserialize)]
#[serde(default)]
struct EachSort {
    #[serde(deserialize_with = "loose")]
    granular: Granular,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Granular {
    #[serde(deserialize_with = "loose")]
    request_permissions: Option<bool>,
}

/// What the error of a turn means. Its text is not kept.
#[derive(Clone, Copy, Default)]
pub(super) struct Failed(pub(super) Option<Failure>);

/// Whether Codex tries again after an error of this kind.
#[derive(Clone, Copy, Default)]
struct TriedAgain(bool);

/// After these errors Codex runs a review again (read in its source at 0.180.0 on 2026-12-30, `should_retry_guardian_review`).
const TRIED_AGAIN: [&str; 5] = [
    "flex_unavailable",
    "internal_server_error",
    "policy_capacity_unavailable",
    "rate_limit_exceeded",
    "server_overloaded",
];

/// After these ones too, when the server gave no status or one of those in [`is_worth_another_try`].
const CONNECTION: [&str; 4] = [
    "http_connection_failed",
    "response_stream_connection_failed",
    "response_stream_disconnected",
    "response_too_many_failed_attempts",
];

const fn is_worth_another_try(status: Option<u64>) -> bool {
    matches!(status, None | Some(408 | 429 | 500..=599))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ErrorOfTurn {
    #[serde(deserialize_with = "loose")]
    codex_error_info: TriedAgain,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Connection {
    #[serde(deserialize_with = "loose")]
    http_status_code: Option<u64>,
}

/// Whether a list has anything in it.
#[derive(Clone, Copy, Default)]
pub(super) struct Several(pub(super) bool);

/// What a message has for a title: the first line of what a person wrote. The rest of the message is never kept.
#[derive(Default)]
pub(super) struct Title {
    pub(super) text: Option<String>,
    /// It stood behind [`REQUEST`], and so it beats what stood before that.
    asked: bool,
}

impl Title {
    fn of(message: &str) -> Self {
        let request = message.split_once(REQUEST).map(|(_, request)| request);
        let text = request.unwrap_or(message).trim().lines().next();
        Self {
            text: text
                .map(|line| line.trim_end().chars().take(TITLE).collect())
                .filter(|line: &String| !line.is_empty()),
            asked: request.is_some(),
        }
    }

    /// A message can have several pieces of text.
    fn or(self, next: Self) -> Self {
        if self.text.is_none() || (next.asked && !self.asked) {
            next
        } else {
            self
        }
    }
}

/// A piece of a message. One that is a picture has no text.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Piece {
    #[serde(deserialize_with = "loose")]
    text: Title,
}

/// The first piece of an output.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Status {
    #[serde(deserialize_with = "loose")]
    text: Running,
}

/// What a value of any form is worth. Each form that a type does not name is worth nothing.
trait Loose: Default {
    fn text(_text: &str) -> Self {
        Self::default()
    }

    fn number(_number: u64) -> Self {
        Self::default()
    }

    fn truth(_truth: bool) -> Self {
        Self::other()
    }

    /// Any other value that is no list, no object and not `null`.
    fn other() -> Self {
        Self::default()
    }

    fn object<'de, A>(mut object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        while object.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Self::default())
    }

    fn list<'de, A>(mut list: A) -> Result<Self, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while list.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Self::default())
    }
}

fn loose<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Loose,
{
    deserializer.deserialize_any(AnyForm(PhantomData))
}

struct AnyForm<T>(PhantomData<T>);

impl<'de, T: Loose> Visitor<'de> for AnyForm<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::truth(value))
    }

    fn visit_i64<E>(self, _value: i64) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::other())
    }

    fn visit_u64<E>(self, value: u64) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::number(value))
    }

    fn visit_f64<E>(self, _value: f64) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::other())
    }

    fn visit_str<E>(self, value: &str) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::text(value))
    }

    fn visit_unit<E>(self) -> Result<T, E>
    where
        E: Error,
    {
        Ok(T::default())
    }

    fn visit_map<A>(self, object: A) -> Result<T, A::Error>
    where
        A: MapAccess<'de>,
    {
        T::object(object)
    }

    fn visit_seq<A>(self, list: A) -> Result<T, A::Error>
    where
        A: SeqAccess<'de>,
    {
        T::list(list)
    }
}

impl Loose for Option<String> {
    /// An empty text says as little as none.
    fn text(text: &str) -> Self {
        (!text.is_empty()).then(|| text.to_owned())
    }
}

impl Loose for Option<u64> {
    fn number(number: u64) -> Self {
        Some(number)
    }
}

impl Loose for Option<bool> {
    fn truth(truth: bool) -> Self {
        Some(truth)
    }
}

impl Loose for Uses {
    fn text(text: &str) -> Self {
        script::uses(text)
    }
}

impl Loose for Waits {
    /// The arguments of a call are JSON inside of a text.
    fn text(text: &str) -> Self {
        if text.contains("cell_id") {
            serde_json::from_str(text).unwrap_or_default()
        } else {
            Self::default()
        }
    }
}

impl Loose for Running {
    fn text(text: &str) -> Self {
        let id = text.strip_prefix(RUNNING);
        let id = id.and_then(|rest| rest.lines().next()).map(str::trim_end);
        Self(id.filter(|id| !id.is_empty()).map(str::to_owned))
    }

    /// The first piece is Codex's own, and the others are what the script said.
    fn list<'de, A>(mut list: A) -> Result<Self, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let first = list.next_element::<One<Status>>()?;
        while list.next_element::<IgnoredAny>()?.is_some() {}
        Ok(first.map_or_default(|One(status)| status.text))
    }
}

impl Loose for Policy {
    fn text(text: &str) -> Self {
        Self {
            refuses_access: text == "never",
        }
    }

    fn object<'de, A>(object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        let policy: EachSort = fields(object)?;
        Ok(Self {
            refuses_access: policy.granular.request_permissions == Some(false),
        })
    }
}

impl Loose for Failed {
    fn text(_text: &str) -> Self {
        Self(Some(Failure::ForGood))
    }

    fn number(_number: u64) -> Self {
        Self(Some(Failure::ForGood))
    }

    fn other() -> Self {
        Self(Some(Failure::ForGood))
    }

    fn list<'de, A>(mut list: A) -> Result<Self, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while list.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Self(Some(Failure::ForGood)))
    }

    fn object<'de, A>(object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        let error: ErrorOfTurn = fields(object)?;
        Ok(Self(Some(if error.codex_error_info.0 {
            Failure::TriedAgain
        } else {
            Failure::ForGood
        })))
    }
}

impl Loose for TriedAgain {
    fn text(text: &str) -> Self {
        Self(TRIED_AGAIN.contains(&text))
    }

    fn object<'de, A>(mut object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut again = Self(false);
        while let Some((kind, One(connection))) =
            object.next_entry::<String, One<Option<Connection>>>()?
        {
            again = Self(
                CONNECTION.contains(&kind.as_str())
                    && connection
                        .is_some_and(|failed| is_worth_another_try(failed.http_status_code)),
            );
        }
        Ok(again)
    }
}

impl Loose for Several {
    fn list<'de, A>(mut list: A) -> Result<Self, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut several = Self(false);
        while list.next_element::<IgnoredAny>()?.is_some() {
            several = Self(true);
        }
        Ok(several)
    }
}

impl Loose for Title {
    fn text(text: &str) -> Self {
        Self::of(text)
    }

    fn list<'de, A>(mut list: A) -> Result<Self, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut title = Self::default();
        while let Some(One(piece)) = list.next_element::<One<Piece>>()? {
            title = title.or(piece.text);
        }
        Ok(title)
    }
}

impl Loose for Source {
    fn text(text: &str) -> Self {
        Self::Word(text.to_owned())
    }

    fn object<'de, A>(object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        fields(object).map(Self::Made)
    }
}

impl Loose for Option<By> {
    /// For some of them, Codex writes one word, such as `review`.
    fn text(text: &str) -> Self {
        Some(By {
            thread_spawn: None,
            other: Some(text.to_owned()),
        })
    }

    fn object<'de, A>(object: A) -> Result<Self, A::Error>
    where
        A: MapAccess<'de>,
    {
        fields(object).map(Some)
    }
}

/// An entry of a list, in any form.
struct One<T>(T);

impl<'de, T: Loose> Deserialize<'de> for One<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        loose(deserializer).map(Self)
    }
}

fn fields<'de, A, T>(object: A) -> Result<T, A::Error>
where
    A: MapAccess<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(MapAccessDeserializer::new(object))
}

/// An object whose fields are known. Any other form is worth none of them.
macro_rules! object {
    ($($name:ident),*) => {$(
        impl Loose for $name {
            fn object<'de, A>(object: A) -> Result<Self, A::Error>
            where
                A: MapAccess<'de>,
            {
                fields(object)
            }
        }

        impl Loose for Option<$name> {
            fn object<'de, A>(object: A) -> Result<Self, A::Error>
            where
                A: MapAccess<'de>,
            {
                fields(object).map(Some)
            }
        }
    )*};
}

object!(
    Payload,
    HistoryBase,
    Settings,
    Attribution,
    Item,
    Spawn,
    Piece,
    Status,
    Granular,
    Connection
);
