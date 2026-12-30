//! One note, and the name of its file.

use std::{
    fmt,
    io::{self, BufRead as _, BufReader},
    str::FromStr as _,
};

use jiff::Timestamp;
use serde::Deserialize;
use uuid::Uuid;

/// The end of each note's name. Another form of the name needs another end.
const END: &str = "note";

/// Stands for an ID that Codex did not give.
const NONE: &str = "-";

/// The byte order mark of UTF-8, which some programs on Windows put in front of a text. JSON has no place for it.
const MARK: &[u8] = b"\xEF\xBB\xBF";

/// What Codex was about to do.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    /// Codex is about to ask for permission. Its automatic reviewer may be the one who answers.
    Asks,
    /// A person's message starts a turn, or came during one.
    Turn,
    /// A subagent starts its first turn. No later turn of it runs a hook.
    Subagent,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Asks, Self::Turn, Self::Subagent];

    /// Codex's own name of the event.
    #[must_use]
    pub const fn event(self) -> &'static str {
        match self {
            Self::Asks => "PermissionRequest",
            Self::Turn => "UserPromptSubmit",
            Self::Subagent => "SubagentStart",
        }
    }

    /// The word in the name of a note.
    const fn word(self) -> &'static str {
        match self {
            Self::Asks => "asks",
            Self::Turn => "turn",
            Self::Subagent => "subagent",
        }
    }
}

/// What one run of the hook tells.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Note {
    /// When our program had heard Codex and was about to leave the note, to the millisecond. Codex calls its reviewer or the person only after
    /// the hook has ended, which is some milliseconds later, also when a slow computer took long to hear.
    pub at: Timestamp,
    /// What Codex was about to do.
    pub kind: Kind,
    /// The thread at the top, which is the chat that a person has open.
    pub chat: Uuid,
    /// The subagent that it is about. `None` when it is about the chat itself.
    pub subagent: Option<Uuid>,
    /// The turn of [`Self::thread`]. `None` when Codex gave none.
    pub turn: Option<Uuid>,
    /// The process that wrote the note. It only keeps apart two notes of the same millisecond.
    pub process: u32,
}

/// The parts of Codex's input that a note needs. Everything else is passed over while reading, and never kept.
#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    session_id: String,
    agent_id: Option<String>,
    turn_id: Option<String>,
}

impl Note {
    /// The thread that the note is about: the subagent, or else the chat.
    #[must_use]
    pub fn thread(&self) -> Uuid {
        self.subagent.unwrap_or(self.chat)
    }

    /// Makes a note of what Codex gives to a hook. `None` when it is not JSON, is about another event, or names no chat.
    ///
    /// An ID MUST be a UUID, as all of Codex's are. A turn or a subagent whose ID is something else is left out, and the note stays: a
    /// call that names the chat alone is better than none.
    ///
    /// It stops at the end of the JSON value, so it does not matter whether Codex closes the pipe. Only then it asks what time it is: readers
    /// take what happens long enough after the note for a sign that the prompt is over, so the time of hearing MUST NOT be in that.
    #[must_use]
    pub fn hear(
        input: impl io::Read,
        now: impl FnOnce() -> Timestamp,
        process: u32,
    ) -> Option<Self> {
        let mut input = BufReader::new(input);
        if input.fill_buf().ok()?.starts_with(MARK) {
            input.consume(MARK.len());
        }
        let mut json = serde_json::Deserializer::from_reader(input);
        let input = Input::deserialize(&mut json).ok()?;
        let id = |text: Option<String>| Uuid::try_parse(&text?).ok();
        Some(Self {
            // A name has no more than milliseconds, and a note MUST be the same after it was read.
            at: Timestamp::from_millisecond(now().as_millisecond()).ok()?,
            kind: Kind::ALL
                .into_iter()
                .find(|kind| kind.event() == input.hook_event_name)?,
            chat: id(Some(input.session_id))?,
            subagent: id(input.agent_id),
            turn: id(input.turn_id),
            process,
        })
    }

    /// Reads the name of a file. `None` when it is no note.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let parts: Vec<_> = name.split('.').collect();
        let [at, kind, chat, subagent, turn, process, END] = *parts.as_slice() else {
            return None;
        };
        let id = |text: &str| match text {
            NONE => Some(None),
            text => Uuid::try_parse(text).ok().map(Some),
        };
        let note = Self {
            at: Timestamp::from_millisecond(i64::from_str(at).ok()?).ok()?,
            kind: Kind::ALL.into_iter().find(|one| one.word() == kind)?,
            chat: id(chat)??,
            subagent: id(subagent)?,
            turn: id(turn)?,
            process: u32::from_str(process).ok()?,
        };
        // An ID can be written in several ways. Only our own counts, so that a note has exactly one name.
        (note.to_string() == name).then_some(note)
    }
}

/// The name of the note's file.
impl fmt::Display for Note {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = |id: Option<Uuid>| id.map_or_else(|| NONE.to_owned(), |id| id.to_string());
        write!(
            to,
            "{}.{}.{}.{}.{}.{}.{END}",
            self.at.as_millisecond(),
            self.kind.word(),
            self.chat,
            id(self.subagent),
            id(self.turn),
            self.process,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "01a2c77d-362f-7753-84a8-9b2d60a051b5";
    const SUBAGENT: &str = "01a2c77d-45f5-79c2-bdac-8d7f7fdcd887";
    const TURN: &str = "01a2c77d-4621-7212-9526-c739001cb9ea";

    fn hear(input: &str) -> Option<Note> {
        let at = Timestamp::from_nanosecond(1_798_643_165_414_999_999).unwrap();
        Note::hear(input.as_bytes(), || at, 7)
    }

    #[test]
    fn a_subagent_that_asks_is_named_with_its_chat() {
        let note = hear(&format!(
            r#"{{"session_id":"{CHAT}","turn_id":"{TURN}","agent_id":"{SUBAGENT}","hook_event_name":"PermissionRequest"}}"#
        ))
        .unwrap();
        assert_eq!(
            note.to_string(),
            format!("1798643165414.asks.{CHAT}.{SUBAGENT}.{TURN}.7.note")
        );
        assert_eq!(note.thread().to_string(), SUBAGENT);
        assert_eq!(Note::from_name(&note.to_string()), Some(note));
    }

    #[test]
    fn every_kind_is_read_as_it_was_written() {
        for kind in Kind::ALL {
            let note = hear(&format!(
                r#"{{"session_id":"{CHAT}","hook_event_name":"{}"}}"#,
                kind.event()
            ))
            .unwrap();
            assert_eq!((note.kind, note.subagent, note.turn), (kind, None, None));
            assert_eq!(note.thread().to_string(), CHAT);
            assert_eq!(Note::from_name(&note.to_string()), Some(note));
        }
    }

    #[test]
    fn a_byte_order_mark_is_passed_over() {
        let input = format!(r#"{{"session_id":"{CHAT}","hook_event_name":"PermissionRequest"}}"#);
        let note = hear(&input);
        assert!(note.is_some());
        assert_eq!(hear(&format!("\u{feff}{input}")), note);
    }

    #[test]
    fn only_an_id_gets_into_a_note() {
        let whole = |chat: &str, other: &str| {
            format!(
                r#"{{"session_id":"{chat}","turn_id":"{other}","agent_id":"{other}","hook_event_name":"PermissionRequest"}}"#
            )
        };
        for text in ["../../somewhere", "touch a file", "", "-"] {
            assert_eq!(hear(&whole(text, TURN)), None, "{text}");
            let note = hear(&whole(CHAT, text)).unwrap();
            assert_eq!((note.subagent, note.turn), (None, None), "{text}");
        }
    }

    #[test]
    fn what_makes_no_note() {
        for input in [
            String::new(),
            "no JSON".to_owned(),
            "[]".to_owned(),
            r#"{"hook_event_name":"PermissionRequest"}"#.to_owned(),
            format!(r#"{{"session_id":"{CHAT}"}}"#),
            format!(r#"{{"session_id":"{CHAT}","hook_event_name":"Stop"}}"#),
            // Cut off in the middle.
            format!(r#"{{"session_id":"{CHAT}","hook_event_name":"PermissionRequest","#),
        ] {
            assert_eq!(hear(&input), None, "{input}");
        }
    }

    #[test]
    fn a_file_of_another_kind_is_no_note() {
        let good = format!("1798643165414.asks.{CHAT}.-.-.7.note");
        assert!(Note::from_name(&good).is_some());
        for name in [
            String::new(),
            "desktop.ini".to_owned(),
            good.replace("note", "tmp"),
            good.replace("asks", "stop"),
            good.replace(CHAT, "-"),
            good.replace(CHAT, &CHAT.to_uppercase()),
            good.replace(CHAT, &CHAT.replace('-', "")),
            good.replace(".7.", ".07."),
            good.replace("1798643165414", "99999999999999999"),
            format!("{good}.note"),
        ] {
            assert_eq!(Note::from_name(&name), None, "{name}");
        }
    }
}
