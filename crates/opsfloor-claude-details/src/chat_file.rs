//! A chat's file, which only grows while the chat runs. Each time only what is new at its end is read.

use std::{
    fs::File,
    io::{self, BufRead as _, BufReader, Seek as _, SeekFrom},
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
    fn read_lines(&mut self, file: File) -> io::Result<Result<(), Broken>> {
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
