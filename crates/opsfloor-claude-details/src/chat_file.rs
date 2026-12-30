//! A chat's file, which only grows while the chat runs. Each time only what is new at its end is read.

use std::{
    fs::File,
    io::{self, BufRead as _, BufReader, Read, Seek as _, SeekFrom},
    path::Path,
};

use jiff::Timestamp;

use crate::lines::{Broken, Said};

/// How much is read at once.
const PART: usize = 256 * 1024;

/// A longer line can hold a picture. Its memory is given back.
const LONG: usize = 1024 * 1024;

/// How far a file is read, and what it said.
#[derive(Debug, Default)]
pub(crate) struct ChatFile {
    pub(crate) said: Said,
    /// When it was last written.
    pub(crate) written: Option<Timestamp>,
    /// How many bytes were read.
    read: u64,
    /// The beginning of a line whose end was not written yet.
    half: Vec<u8>,
}

impl ChatFile {
    /// Reads what is new.
    ///
    /// # Errors
    ///
    /// When the file cannot be read. What it said before stays, and the next try begins at the same place or at the start.
    pub(crate) fn read(&mut self, path: &Path) -> io::Result<()> {
        let mut file = File::open(path)?;
        let about = file.metadata()?;
        if about.len() < self.read {
            // It was written anew
            *self = Self::default();
        }
        let began = self.read;
        if about.len() > began {
            file.seek(SeekFrom::Start(began))?;
            if self.read_lines(file)?.is_err() && began > 0 {
                // It may have been written anew and be longer than before. So the whole file decides, once.
                *self = Self::default();
                return self.read(path);
            }
        }
        self.written = about
            .modified()
            .ok()
            .and_then(|when| Timestamp::try_from(when).ok());
        Ok(())
    }

    /// Reads to the end, and says whether every line could be understood.
    fn read_lines(&mut self, file: impl Read) -> io::Result<Result<(), Broken>> {
        let mut file = BufReader::with_capacity(PART, file);
        let mut all = Ok(());
        loop {
            let before = self.half.len();
            if let Err(why) = file.read_until(b'\n', &mut self.half) {
                self.half.truncate(before);
                return Err(why);
            }
            self.read += u64::try_from(self.half.len() - before).unwrap_or_default();
            if self.half.last() != Some(&b'\n') {
                return Ok(all);
            }
            if self.said.take(&self.half) == Err(Broken) {
                self.said.lose();
                all = Err(Broken);
            }
            self.half.clear();
            self.half.shrink_to(LONG);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn line(model: &str) -> String {
        format!("{{\"type\":\"assistant\",\"message\":{{\"model\":\"{model}\"}}}}\n")
    }

    /// Fails when it comes to its end, as a disk can.
    struct Failing<'text>(&'text [u8]);

    impl Read for Failing<'_> {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::Error::other("Made by hand"));
            }
            self.0.read(into)
        }
    }

    #[test]
    fn after_a_failed_read_it_goes_on_at_the_same_place() {
        let (first, second) = (line("one"), line("two"));
        let (start, end) = second.split_at(20);
        let mut chat = ChatFile::default();
        // One line and the start of another are read well, and then the next part of it fails
        assert_eq!(
            chat.read_lines(format!("{first}{start}").as_bytes())
                .unwrap(),
            Ok(())
        );
        let (more, rest) = end.split_at(5);
        chat.read_lines(Failing(more.as_bytes())).unwrap_err();
        assert_eq!(chat.half, start.as_bytes());
        assert_eq!(usize::try_from(chat.read).unwrap(), first.len() + 20);
        assert_eq!(chat.said.model.as_deref(), Some("one"));
        chat.read_lines(format!("{more}{rest}").as_bytes())
            .unwrap()
            .unwrap();
        assert_eq!(chat.said.model.as_deref(), Some("two"));
    }

    #[test]
    fn a_file_that_a_longer_one_replaces_is_read_from_its_start() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("chat.jsonl");
        fs::write(&path, line("one")).unwrap();
        let mut chat = ChatFile::default();
        chat.read(&path).unwrap();
        let queue =
            r#"{"type":"queue-operation","operation":"enqueue","timestamp":"2026-01-01T12:00:00Z",
            "content":"<task-notification><task-id>b1</task-id><status>completed</status></task-notification>"}"#
                .replace('\n', "");
        fs::write(&path, format!("{queue}\n{}", line("two"))).unwrap();
        chat.read(&path).unwrap();
        let mut fresh = ChatFile::default();
        fresh.read(&path).unwrap();
        // Also what stands before the place where the old file ended
        assert!(fresh.said.ended("b1").is_some());
        assert_eq!(chat.said, fresh.said);
    }
}
