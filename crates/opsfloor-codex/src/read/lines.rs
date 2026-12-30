//! Takes a stream of bytes apart into lines, and understands each without keeping it.
//!
//! A line can be as long as somebody's pictures. One that fits into [`LONG`] is read in one piece, and a longer one goes by in parts, so that no
//! line takes more memory than that.

use std::io::{self, BufRead as _, Read};

use serde::Deserialize as _;

use super::line::Line;

/// How much is asked of the disk at once.
const PART: u64 = 256 * 1024;

/// The longest line that is held in one piece.
const LONG: usize = 1024 * 1024;

/// How much of what stands before a place is kept, to see later whether it is still the same file. A line begins with its time, so two files are
/// not alike there by accident.
const MARK: usize = 4096;

/// A line that is no JSON.
#[derive(Clone, Copy, Debug)]
pub(super) struct Broken;

/// How far a file was read. It is always behind a whole line.
#[derive(Clone, Default)]
pub(super) struct Place {
    /// How many bytes stand before it.
    pub(super) bytes: u64,
    /// The last of those bytes.
    pub(super) mark: Vec<u8>,
}

impl Place {
    fn pass(&mut self, bytes: &[u8]) {
        self.bytes += len(bytes);
        let kept = MARK.saturating_sub(bytes.len()).min(self.mark.len());
        self.mark.drain(..self.mark.len() - kept);
        let new = bytes.len().saturating_sub(MARK);
        self.mark
            .extend_from_slice(bytes.get(new..).unwrap_or_default());
    }
}

/// The lines of a file from a place on.
pub(super) struct Lines<R> {
    source: R,
    /// What was read and is not used yet: from `used` on.
    held: Vec<u8>,
    used: usize,
    place: Place,
}

impl<R: Read> Lines<R> {
    pub(super) const fn new(source: R, place: Place) -> Self {
        Self {
            source,
            held: Vec::new(),
            used: 0,
            place,
        }
    }

    /// Behind the last line that was given.
    pub(super) const fn place(&self) -> &Place {
        &self.place
    }

    /// The next whole line. `None` when there is no more, or when the last one has no end yet. That one is read again the next time.
    pub(super) fn next(&mut self) -> io::Result<Option<Result<Option<Line>, Broken>>> {
        let mut looked_at = 0;
        loop {
            let rest = self.held.get(self.used..).unwrap_or_default();
            if let Some(length) = line_length(rest.get(looked_at..).unwrap_or_default()) {
                let line = rest.get(..looked_at + length).unwrap_or_default();
                let said = understand(line);
                self.place.pass(line);
                self.used += line.len();
                return Ok(Some(said));
            }
            looked_at = rest.len();
            if looked_at >= LONG {
                return self.next_long();
            }
            if self.fill()? == 0 {
                return Ok(None);
            }
        }
    }

    /// A line whose beginning alone fills the memory that a line may take.
    fn next_long(&mut self) -> io::Result<Option<Result<Option<Line>, Broken>>> {
        let mut long = Long {
            place: self.place.clone(),
            lines: self,
            left: 0,
            ended: false,
            failed: None,
        };
        let mut json = serde_json::Deserializer::from_reader(io::BufReader::new(&mut long));
        let said = Line::deserialize(&mut json).and_then(|line| json.end().map(|()| line));
        drop(json);
        // What is no JSON was left in the middle
        io::copy(&mut long, &mut io::sink())?;
        let Long {
            place,
            ended,
            failed,
            ..
        } = long;
        if let Some(why) = failed {
            return Err(why);
        }
        if !ended {
            return Ok(None);
        }
        self.place = place;
        Ok(Some(said.map(Some).map_err(|_text| Broken)))
    }

    /// Reads one more part behind what is held, and says how long it was.
    fn fill(&mut self) -> io::Result<usize> {
        self.held.drain(..self.used);
        self.used = 0;
        self.source.by_ref().take(PART).read_to_end(&mut self.held)
    }
}

/// The bytes of one long line, up to its end.
struct Long<'lines, R> {
    lines: &'lines mut Lines<R>,
    /// Where the line ends, once that was seen.
    place: Place,
    /// How much of what is held is known to be of this line.
    left: usize,
    ended: bool,
    /// The reader of JSON turns an error of the disk into one of its own, so it is kept here.
    failed: Option<io::Error>,
}

impl<R: Read> Read for Long<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            if self.ended || self.failed.is_some() {
                return Ok(0);
            }
            if self.lines.used == self.lines.held.len() {
                match self.lines.fill() {
                    Ok(0) => return Ok(0),
                    Ok(_) => {}
                    Err(why) => {
                        self.failed = Some(why);
                        return Ok(0);
                    }
                }
            }
            let held = self.lines.held.get(self.lines.used..).unwrap_or_default();
            let length = line_length(held);
            self.ended = length.is_some();
            self.left = length.unwrap_or(held.len());
            self.place.pass(held.get(..self.left).unwrap_or_default());
        }
        let count = self.left.min(into.len());
        let from = self.lines.used;
        let held = self.lines.held.get(from..from + count).unwrap_or_default();
        if let Some(into) = into.get_mut(..count) {
            into.copy_from_slice(held);
        }
        self.lines.used += count;
        self.left -= count;
        Ok(count)
    }
}

/// How long the first line is, with its end. `None` when it has no end here.
fn line_length(bytes: &[u8]) -> Option<usize> {
    let mut rest = bytes;
    // It reads from memory, so it cannot fail. It stops behind the end of the line, or at the last byte.
    let length = rest.skip_until(b'\n').ok()?;
    bytes.get(..length)?.ends_with(b"\n").then_some(length)
}

/// `None` for a line with nothing in it.
fn understand(line: &[u8]) -> Result<Option<Line>, Broken> {
    let line = line.trim_ascii();
    if line.is_empty() {
        return Ok(None);
    }
    serde_json::from_slice(line)
        .map(Some)
        .map_err(|_text| Broken)
}

fn len(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}
