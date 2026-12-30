//! What can happen to a thread's file while OpsFloor reads it, and what the log may say about its lines.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]

use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use opsfloor_codex::{
    read::{self, Reader},
    thread::Thread,
};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use tempfile::TempDir;

const FIRST: &str = r#"{"type":"session_meta","payload":{"id":"lead","source":"vscode"}}"#;
const LATER: &str = r#"{"type":"token_usage_record","payload":{}}"#;

fn begin(turn: &str) -> String {
    format!(r#"{{"type":"event_msg","payload":{{"type":"task_started","turn_id":"{turn}"}}}}"#)
}

fn end(turn: &str) -> String {
    format!(r#"{{"type":"event_msg","payload":{{"type":"task_complete","turn_id":"{turn}"}}}}"#)
}

/// So many lines that say nothing.
fn later(lines: usize) -> String {
    vec![LATER; lines].join("\n")
}

/// Whole lines.
fn text(lines: &[&str]) -> String {
    [&lines.join("\n"), "\n"].concat()
}

/// A thread's file in a folder of its own.
struct Place {
    _folder: TempDir,
    plain: PathBuf,
    packed: PathBuf,
}

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self {
            plain: folder.path().join("rollout.jsonl"),
            packed: folder.path().join("rollout.jsonl.zst"),
            _folder: folder,
        }
    }

    fn with(text: &str) -> Self {
        let place = Self::new();
        place.append(text);
        place
    }

    fn append(&self, text: &str) {
        let mut options = OpenOptions::new();
        let mut file = options.create(true).append(true).open(&self.plain).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    /// Puts the compressed form in the place of the plain one.
    fn pack(&self) {
        pack(&fs::read_to_string(&self.plain).unwrap(), &self.packed);
        fs::remove_file(&self.plain).unwrap();
    }
}

fn pack(text: &str, to: &Path) {
    let packed = compress_to_vec(text.as_bytes(), CompressionLevel::Fastest);
    assert!(packed.len() < text.len());
    fs::write(to, packed).unwrap();
}

fn turns(reader: &mut dyn Reader) -> Vec<String> {
    let thread: Thread = reader.read().unwrap().unwrap();
    thread.turns.into_iter().map(|turn| turn.id).collect()
}

fn error(reader: &mut dyn Reader) -> ErrorKind {
    reader.read().unwrap_err().0
}

#[test]
fn a_line_counts_when_it_has_its_end() {
    let place = Place::with("");
    let mut reader = read::open(&place.plain);
    assert_eq!(reader.read(), Ok(None));
    // One byte after the other, and a look after each
    let all = text(&[FIRST, &begin("t1"), &end("t1"), &begin("t2")]);
    let mut whole = 0;
    for letter in all.split_inclusive(|_| true) {
        place.append(letter);
        whole += usize::from(letter == "\n");
        let now = reader.read().unwrap();
        let expected = match whole {
            0 => None,
            1 => Some(0),
            2 | 3 => Some(1),
            _ => Some(2),
        };
        assert_eq!(now.as_ref().map(|now| now.turns.len()), expected);
        assert_eq!(
            now.is_some_and(|now| now.open_turn().is_some()),
            [2, 4].contains(&whole)
        );
    }
}

#[test]
fn a_file_goes_on_through_being_compressed_and_coming_back() {
    let start = text(&[FIRST, &begin("t1"), &end("t1"), &later(200)]);
    let place = Place::with(&start);
    let mut reader = read::open(&place.plain);
    assert_eq!(turns(&mut *reader), ["t1"]);
    place.pack();
    assert_eq!(turns(&mut *reader), ["t1"]);
    // Again without a change, and then with one more turn
    assert_eq!(turns(&mut *reader), ["t1"]);
    let more = [start, text(&[&begin("t2"), &end("t2")])].concat();
    pack(&more, &place.packed);
    assert_eq!(turns(&mut *reader), ["t1", "t2"]);
    // One that never saw the plain file finds it by either name
    for name in [&place.plain, &place.packed] {
        assert_eq!(turns(&mut *read::open(name)), ["t1", "t2"]);
    }

    // For a moment both are there. The plain one counts, as for Codex.
    place.append(&more);
    place.append(&text(&[&begin("t3")]));
    assert_eq!(turns(&mut *reader), ["t1", "t2", "t3"]);
    fs::remove_file(&place.packed).unwrap();
    place.append(&text(&[&end("t3"), &begin("t4")]));
    assert_eq!(turns(&mut *reader), ["t1", "t2", "t3", "t4"]);
}

#[test]
fn a_compressed_file_that_is_another_one_is_read_from_its_beginning() {
    let place = Place::with(&text(&[FIRST, &begin("t1"), &later(200)]));
    let mut reader = read::open(&place.plain);
    place.pack();
    assert_eq!(turns(&mut *reader), ["t1"]);
    for lines in [100, 300] {
        let other = text(&[FIRST, &begin("other"), &later(lines)]);
        pack(&other, &place.packed);
        assert_eq!(turns(&mut *reader), ["other"]);
    }
}

#[test]
fn a_compressed_file_that_is_broken_is_no_reason_to_forget_the_thread() {
    let place = Place::with(&text(&[FIRST, &begin("t1"), &later(200)]));
    let mut reader = read::open(&place.plain);
    assert_eq!(turns(&mut *reader), ["t1"]);
    place.pack();
    let whole = fs::read(&place.packed).unwrap();
    for broken in [b"no zstd at all", whole.split_at(whole.len() / 2).0, b""] {
        fs::write(&place.packed, broken).unwrap();
        reader.read().unwrap_err();
    }
    fs::write(&place.packed, whole).unwrap();
    assert_eq!(turns(&mut *reader), ["t1"]);
}

#[test]
fn a_file_that_got_shorter_or_is_another_one_is_read_from_its_beginning() {
    let place = Place::with(&text(&[FIRST, &begin("t1"), &end("t1"), &begin("t2")]));
    let mut reader = read::open(&place.plain);
    assert_eq!(turns(&mut *reader), ["t1", "t2"]);
    fs::write(&place.plain, text(&[FIRST, &begin("t1")])).unwrap();
    assert_eq!(turns(&mut *reader), ["t1"]);
    // Longer than before
    let other = text(&[FIRST, &begin("other"), &end("other"), &begin("last")]);
    fs::write(&place.plain, other).unwrap();
    assert_eq!(turns(&mut *reader), ["other", "last"]);
    // Nothing in it
    fs::write(&place.plain, "").unwrap();
    assert_eq!(reader.read(), Ok(None));
}

#[test]
fn a_file_that_is_gone_says_so_until_it_is_back() {
    let place = Place::new();
    let mut reader = read::open(&place.plain);
    assert_eq!(error(&mut *reader), ErrorKind::NotFound);
    place.append(&text(&[FIRST, &begin("t1")]));
    assert_eq!(turns(&mut *reader), ["t1"]);
    let away = place.plain.with_extension("away");
    fs::rename(&place.plain, &away).unwrap();
    assert_eq!(error(&mut *reader), ErrorKind::NotFound);
    fs::rename(&away, &place.plain).unwrap();
    place.append(&text(&[&end("t1"), &begin("t2")]));
    assert_eq!(turns(&mut *reader), ["t1", "t2"]);
}

#[test]
fn a_file_whose_first_line_names_no_thread_is_not_understood() {
    for first in [
        "Private",
        r#"{"type":"event_msg","payload":{"id":"Private"}}"#,
        r#"{"type":"session_meta","payload":{"cwd":"Private"}}"#,
        "[]",
    ] {
        let place = Place::with(&text(&[first, &begin("t1")]));
        let mut reader = read::open(&place.plain);
        for _ in 0..2 {
            let why = reader.read().unwrap_err();
            assert_eq!(why.0, ErrorKind::InvalidData);
            assert!(!format!("{why} {why:?}").contains("Private"));
        }
        fs::write(&place.plain, text(&[FIRST, &begin("t1")])).unwrap();
        assert_eq!(turns(&mut *reader), ["t1"]);
    }
}

#[test]
fn a_line_can_be_longer_than_all_that_is_held() {
    let long = "x".repeat(5 * 1024 * 1024);
    let turn = |id: &str| {
        // The big field stands before the one that matters
        format!(
            r#"{{"payload":{{"a":["{long}"],"type":"task_started","turn_id":"{id}"}},"type":"event_msg"}}"#
        )
    };
    let place = Place::with(&text(&[FIRST, &turn("t1"), &end("t1"), &long, &turn("t2")]));
    let mut reader = read::open(&place.plain);
    assert_eq!(turns(&mut *reader), ["t1", "t2"]);

    // It is cut off, more than once, and nothing of it counts before its end
    let next = text(&[&end("t2"), &turn("t3"), &end("t3")]);
    let mut rest = next.as_str();
    for cut in [2_000_000, 2_000_000, 1_000_000] {
        let part;
        (part, rest) = rest.split_at(cut);
        place.append(part);
        assert_eq!(turns(&mut *reader).len(), 2);
    }
    place.append(rest);
    assert_eq!(turns(&mut *reader).len(), 3);
    place.append(&text(&[&begin("t4")]));
    assert_eq!(turns(&mut *reader), ["t1", "t2", "t3", "t4"]);
}

/// Takes what the log says.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        let mut log = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        log.extend_from_slice(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What the log says while this file is read, once whole and once more from its beginning.
fn logged(lines: &[&str]) -> String {
    let (_, shorter) = lines.split_last().unwrap();
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        let place = Place::with(&text(lines));
        let mut reader = read::open(&place.plain);
        assert_eq!(turns(&mut *reader), ["t1"]);
        fs::write(&place.plain, text(shorter)).unwrap();
        assert_eq!(turns(&mut *reader), ["t1"]);
    });
    let log = log.0.lock().unwrap_or_else(PoisonError::into_inner);
    String::from_utf8(log.clone()).unwrap()
}

#[test]
fn a_line_that_nobody_knows_is_passed_over_and_logged_once() {
    let begin = begin("t1");
    for unknown in [
        r#"{"type":"Private","payload":{"type":"Private"}}"#,
        r#"{"type":"event_msg","payload":{"type":"Private","text":"Private"}}"#,
        r#"{"type":"response_item","payload":{"type":"Private"}}"#,
        r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"Private"}}}"#,
        r#"{"Private":1}"#,
        "Private",
        r#"{"type":"event_msg","payload":{"type":"Private"#,
    ] {
        let log = logged(&[FIRST, unknown, unknown, "", &begin, unknown]);
        assert_eq!(log.lines().count(), 1, "{log}");
        assert!(log.contains("thread=\"lead\" line=2"), "{log}");
        assert!(!log.contains("Private"), "{log}");
    }
}

#[test]
fn a_known_line_is_not_logged() {
    let message = r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"Private"}]}}}"#;
    assert_eq!(logged(&[FIRST, &begin("t1"), message, LATER, LATER]), "");
}

/// The first line of a thread's file, whose lines begin with this number, and go on from another file up to that line.
fn first_line(thread: &str, number: u64, base: Option<(&str, u64)>) -> String {
    let base = base.map_or_else(String::new, |(file, end)| {
        format!(r#","history_base":{{"thread_id":"{file}","end_ordinal_exclusive":{end},"end_byte_offset":7}}"#)
    });
    format!(
        r#"{{"ordinal":{number},"type":"session_meta","payload":{{"id":"{thread}","source":"vscode"{base}}}}}"#
    )
}

fn message(number: u64, words: &str) -> String {
    format!(
        r#"{{"ordinal":{number},"type":"event_msg","payload":{{"type":"item_completed","item":{{"type":"UserMessage","content":[{{"type":"text","text":"{words}"}}]}}}}}}"#
    )
}

/// All from 2026-12-30, 18:56 in UTC, and each made after the one before it.
const CHAT: &str = "01a2c84f-4b23-7c71-8eec-64ef32411d0c";
const SECOND: &str = "01a2c84f-61c4-7311-ba89-40f61a5a15b7";
const THIRD: &str = "01a2c84f-7000-7311-ba89-40f61a5a15b7";

/// Writes a thread's file where Codex would, on this day of December.
fn put(home: &TempDir, day: u8, name: &str, lines: &[String]) -> PathBuf {
    let folder = home.path().join(format!("sessions/2026/12/{day}"));
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("rollout-2026-12-{day}T13-56-09-{name}.jsonl"));
    fs::write(&file, [&lines.join("\n"), "\n"].concat()).unwrap();
    file
}

/// It is empty when there is none.
fn title(file: &Path) -> String {
    let thread = read::open(file).read().unwrap().unwrap();
    thread.title.unwrap_or_default()
}

#[test]
fn a_chat_keeps_its_title_when_somebody_goes_back_to_an_earlier_message() {
    let home = tempfile::tempdir().unwrap();
    // The computer was in a zone in which it was the next day already
    let old = put(
        &home,
        31,
        CHAT,
        &[
            first_line(CHAT, 0, None),
            message(1, "Make the lamp turn"),
            message(2, "Faster"),
        ],
    );
    let second = put(
        &home,
        30,
        &format!("{CHAT}_{SECOND}"),
        &[first_line(CHAT, 2, Some((CHAT, 2))), message(3, "Slower")],
    );
    assert_eq!(title(&second), "Make the lamp turn");
    // Somebody goes back once more, to a message of the second file
    let third = put(
        &home,
        30,
        &format!("{CHAT}_{THIRD}"),
        &[first_line(CHAT, 4, Some((SECOND, 4))), message(5, "Stop")],
    );
    assert_eq!(title(&third), "Make the lamp turn");
    // Codex compresses what nobody writes anymore
    pack(
        &fs::read_to_string(&old).unwrap().repeat(9),
        &old.with_extension("jsonl.zst"),
    );
    fs::remove_file(&old).unwrap();
    assert_eq!(title(&third), "Make the lamp turn");
    // Without the oldest file, the first message that is left has to do
    fs::remove_file(old.with_extension("jsonl.zst")).unwrap();
    assert_eq!(title(&third), "Slower");
}

/// The stack of a test's thread is as small as that of Tokio's, 2 MB.
#[test]
fn a_chat_in_which_somebody_went_back_a_thousand_times_keeps_its_title() {
    let home = tempfile::tempdir().unwrap();
    let id = |number: u64| format!("01a2c84f-4b23-7c71-8eec-{number:012x}");
    let chat = id(0);
    let lines = [first_line(&chat, 0, None), message(1, "Make the lamp turn")];
    let mut last = put(&home, 30, &chat, &lines);
    for number in 1..=1000 {
        let lines = [
            first_line(&chat, number + 1, Some((&id(number - 1), number + 1))),
            message(number + 2, "Again"),
        ];
        last = put(&home, 30, &format!("{chat}_{}", id(number)), &lines);
    }
    assert_eq!(title(&last), "Make the lamp turn");
}

#[test]
fn an_older_file_gives_a_title_only_from_before_the_place_that_somebody_went_back_to() {
    let home = tempfile::tempdir().unwrap();
    let second = |base: &str| {
        put(
            &home,
            30,
            &format!("{CHAT}_{SECOND}"),
            &[first_line(CHAT, 1, Some((base, 1))), message(2, "Slower")],
        )
    };
    let lines = [first_line(CHAT, 0, None), message(1, "Taken back")];
    put(&home, 30, CHAT, &lines);
    assert_eq!(title(&second(CHAT)), "Slower");
}

#[test]
fn a_chat_that_was_made_from_another_one_has_a_title_of_its_own() {
    let home = tempfile::tempdir().unwrap();
    let lines = [first_line(CHAT, 0, None), message(1, "Make the lamp turn")];
    put(&home, 30, CHAT, &lines);
    let lines = [
        first_line(SECOND, 2, Some((CHAT, 2))),
        message(3, "Now the door"),
    ];
    let copy = put(&home, 30, SECOND, &lines);
    assert_eq!(title(&copy), "Now the door");
}
