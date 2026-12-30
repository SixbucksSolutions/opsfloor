//! Reads the file of one thread: [`open`], which `#0007` uses through [`Open`].
//!
//! | Part | Does |
//! |---|---|
//! | `lines` | Takes the file apart into lines, without holding more than one of them |
//! | `line` | Says which fields of a line matter, and drops everything else |
//! | `script` | Says which tools a script uses that ask a person |
//! | `scripts` | Follows such a script while it runs, also when its call is over |
//! | `said` | Knows what each line means, and keeps what all of them say together |
//! | `calls` | Says whether a prompt was answered |
//! | `before` | Finds the older file of a chat in which somebody went back to an earlier message |
//! | `kinds` | Knows which kinds of lines there are, so that the log can say when there is a new one |

mod before;
mod calls;
mod kinds;
mod line;
mod lines;
mod said;
mod script;
mod scripts;

use std::{
    fs::File,
    io::{self, BufReader, Read, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

use jiff::Timestamp;
use opsfloor_core::project;
use ruzstd::decoding::StreamingDecoder;

use self::{
    before::Base,
    lines::{Lines, Place},
    said::{NoThread, Said},
};
use crate::thread::Thread;

/// What Codex puts behind the name of a thread's file when it has compressed it.
const PACKED: &str = "zst";

/// A prompt for permission, as OpsFloor's hook noted it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prompt {
    /// The turn that Codex named when it asked, `None` when the note does not say it. A script in the background can ask in a later one than that.
    pub turn_id: Option<String>,
    /// Since when a person is asked, by [`asks_a_person_since`](crate::thread::asks_a_person_since): when the hook ran, or when a review failed.
    pub asked_at: Timestamp,
}

/// A thread's file cannot be read. It holds no text of the file, since it goes into the log.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("The file of a Codex thread cannot be read: {0}")]
pub struct Unreadable(pub io::ErrorKind);

/// Reads one thread's file from its first line on, and remembers how far it came.
///
/// Its functions wait for the disk. Whoever has other work MUST call them where waiting is allowed, such as in Tokio's `spawn_blocking`.
pub trait Reader: Send {
    /// Reads what was written since the last time, and gives what all lines together say. The last value of each counts.
    ///
    /// It is `None` as long as the first line is not whole, since nobody knows then what sort of thread it is. A line that is not whole yet
    /// waits for the next time, and a kind of line that it does not know is passed over. What a subagent's file has copied from its parent does
    /// not count.
    ///
    /// # Errors
    ///
    /// [`Unreadable`] when the file cannot be read. It MAY be asked again, and then goes on where it was.
    fn read(&mut self) -> Result<Option<Thread>, Unreadable>;

    /// Whether this prompt is over, by the lines read so far: it was answered, or its turn has ended.
    ///
    /// It knows the lines alone. That a thread was opened again is not among them: ask [`Thread::can_wait_for`] first.
    ///
    /// While nothing says so, it is `false`. An answer shows with the output of the call in which Codex asked, which can come some time after it, and
    /// for two prompts side by side only when both are answered. So a prompt can look open for longer than it was, and MUST NOT look answered
    /// while it waits: the output of another call that ran beside it, or the end of another command, does not end it. It says nothing about who
    /// answers: [`asks_a_person_since`](crate::thread::asks_a_person_since) does, and MUST be asked first, since it gives the moment that belongs into
    /// the prompt.
    fn is_over(&self, prompt: &Prompt) -> bool;
}

/// What opens the file of a thread: [`open`], or in a test something that is made up.
pub type Open = Box<dyn Fn(&Path) -> Box<dyn Reader> + Send + Sync>;

/// A reader of the thread in this file. It reads nothing before it is asked, so a file that is gone shows at the first [`Reader::read`].
///
/// The name is that of the thread's file, `.jsonl`, or that of its compressed form with `.zst` behind it. The reader finds either one, also when Codex
/// puts one in the place of the other.
#[must_use]
pub fn open(file: &Path) -> Box<dyn Reader> {
    Box::new(thread_file(file))
}

fn thread_file(file: &Path) -> ThreadFile {
    let plain = if file.extension().is_some_and(|end| end == PACKED) {
        file.with_extension("")
    } else {
        file.to_owned()
    };
    let mut packed = plain.clone().into_os_string();
    packed.push(".");
    packed.push(PACKED);
    ThreadFile {
        plain,
        packed: packed.into(),
        place: Place::default(),
        said: Said::default(),
        title_until: None,
        packed_until: None,
        project_of: None,
        told: Told::default(),
    }
}

/// How a compressed file looked when it was read to its end: its length, and when it was written.
type Look = (u64, Option<SystemTime>);

/// The file of a thread, and what it said so far.
struct ThreadFile {
    plain: PathBuf,
    packed: PathBuf,
    /// How far it was read, counted in the bytes of the plain file.
    place: Place,
    said: Said,
    /// The file is read for its title alone, and only up to this line.
    title_until: Option<u64>,
    /// The compressed file has nothing new for as long as it looks like this.
    packed_until: Option<Look>,
    /// The folder whose project is known.
    project_of: Option<String>,
    told: Told,
}

/// What the log has already.
#[derive(Clone, Copy, Default)]
struct Told {
    unknown: bool,
    broken: bool,
}

impl Reader for ThreadFile {
    fn read(&mut self) -> Result<Option<Thread>, Unreadable> {
        self.read_file().map_err(|why| Unreadable(why.kind()))?;
        let known = &mut self.project_of;
        Ok(self.said.thread_mut().map(|thread| {
            if thread.project.is_none() || *known != thread.folder {
                thread.project = thread
                    .folder
                    .as_deref()
                    .and_then(|folder| project::of_folder(Path::new(folder)));
                known.clone_from(&thread.folder);
            }
            thread.clone()
        }))
    }

    fn is_over(&self, prompt: &Prompt) -> bool {
        self.said.is_over(prompt)
    }
}

impl ThreadFile {
    fn read_file(&mut self) -> io::Result<()> {
        // Codex can put one form in the place of the other between two looks. The plain one counts when both are there, as for Codex.
        for _ in 0..3 {
            match File::open(&self.plain) {
                Err(why) if why.kind() == io::ErrorKind::NotFound => {}
                file => return self.read_plain(file?),
            }
            match File::open(&self.packed) {
                Err(why) if why.kind() == io::ErrorKind::NotFound => {}
                file => return self.read_packed(&file?),
            }
        }
        Err(io::ErrorKind::NotFound.into())
    }

    fn read_plain(&mut self, mut file: File) -> io::Result<()> {
        self.packed_until = None;
        let mark = self.mark_at();
        // A file that got shorter has nothing at that place
        file.seek(SeekFrom::Start(mark))?;
        if !self.goes_on(&mut file)? {
            self.forget();
            file.rewind()?;
        }
        self.read_lines(file)
    }

    fn read_packed(&mut self, mut file: &File) -> io::Result<()> {
        let about = file.metadata()?;
        let look = (about.len(), about.modified().ok());
        if self.packed_until == Some(look) {
            return Ok(());
        }
        self.packed_until = None;
        let mut plain = unpack(file)?;
        io::copy(&mut plain.by_ref().take(self.mark_at()), &mut io::sink())?;
        if !self.goes_on(&mut plain)? {
            self.forget();
            file.rewind()?;
            plain = unpack(file)?;
        }
        self.read_lines(plain)?;
        self.packed_until = Some(look);
        Ok(())
    }

    /// Where the bytes begin that say whether this is still the file that was read.
    fn mark_at(&self) -> u64 {
        let mark = u64::try_from(self.place.mark.len()).unwrap_or(u64::MAX);
        self.place.bytes.saturating_sub(mark)
    }

    /// Whether the file goes on from where it was read to. It does not when it got shorter, or when another one took its place.
    fn goes_on(&self, from_mark: &mut impl Read) -> io::Result<bool> {
        let mut mark = vec![0; self.place.mark.len()];
        match from_mark.read_exact(&mut mark) {
            Ok(()) => Ok(mark == self.place.mark),
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
            Err(why) => Err(why),
        }
    }

    /// Begins anew.
    fn forget(&mut self) {
        self.place = Place::default();
        self.said = Said::default();
    }

    fn read_lines(&mut self, file: impl Read) -> io::Result<()> {
        let mut lines = Lines::new(file, std::mem::take(&mut self.place));
        loop {
            let line = match lines.next() {
                Ok(Some(Ok(Some(line)))) => Some(line),
                Ok(Some(Err(_broken))) => None,
                Ok(Some(Ok(None))) => continue,
                end => {
                    self.place = lines.place().clone();
                    return end.map(|_| ());
                }
            };
            if self.has_title_for_later(line.as_ref()) {
                return Ok(());
            }
            if self.take(line).is_err() {
                self.forget();
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }

    /// Whether nothing more is wanted of a file that is read for its title alone.
    fn has_title_for_later(&self, next: Option<&line::Line>) -> bool {
        self.title_until.is_some_and(|end| {
            next.and_then(|line| line.ordinal)
                .is_some_and(|at| at >= end)
                || self
                    .said
                    .thread()
                    .is_some_and(|thread| thread.title.is_some())
        })
    }

    /// The title from before somebody went back to an earlier message: the first message is in an older file then. A chat that was made from
    /// another one has a title of its own.
    fn earlier_title(&self) -> Option<String> {
        let thread = self.said.thread().filter(|thread| thread.title.is_none())?;
        let mut title = None;
        let mut base = self.said.base().cloned();
        let mut later = self.plain.clone();
        // Somebody can go back many times, and then each file goes on from an older one
        while let Some(older) = base.and_then(|base| older(&later, &base)) {
            let Some(earlier) = older
                .said
                .thread()
                .filter(|earlier| earlier.id == thread.id)
            else {
                break;
            };
            title = earlier.title.clone().or(title);
            base = older.said.base().cloned();
            later = older.plain;
        }
        title
    }

    /// Takes in one line, or passes over one that is no JSON.
    fn take(&mut self, line: Option<line::Line>) -> Result<(), NoThread> {
        let number = self.said.next_line();
        let id = self.said.thread().map(|thread| thread.id.as_str());
        let Some(line) = line else {
            if let Some(id) = id
                && !std::mem::replace(&mut self.told.broken, true)
            {
                tracing::warn!(
                    thread = id,
                    line = number,
                    "A line of a Codex thread cannot be understood. It is passed over, and so is every later one like it"
                );
            }
            return self.said.skip();
        };
        if let Some(id) = id
            && !self.said.is_copied(&line)
            && !kinds::is_known(&line)
            && !std::mem::replace(&mut self.told.unknown, true)
        {
            tracing::warn!(
                thread = id,
                line = number,
                "A line of a Codex thread is of a kind that OpsFloor does not know. It is passed over, and so is every later one like it"
            );
        }
        // One that is read for its title alone does not look further back. Who asked for it does.
        let is_first = id.is_none() && self.title_until.is_none();
        self.said.take(line)?;
        if is_first {
            let earlier = self.earlier_title();
            if let Some(thread) = self.said.thread_mut() {
                thread.title = thread.title.take().or(earlier);
            }
        }
        Ok(())
    }
}

/// The file that this one goes on from, read as far as its title. `None` when it is not there.
fn older(later: &Path, base: &Base) -> Option<ThreadFile> {
    let mut file = thread_file(&before::file_of(later, base)?);
    file.title_until = Some(base.end);
    file.read_file().ok()?;
    Some(file)
}

/// What a compressed file holds.
fn unpack(file: &File) -> io::Result<impl Read> {
    // Its error can name what is in the file, so only its kind goes on
    StreamingDecoder::new(BufReader::new(file)).map_err(|_why| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, thread};

    use opsfloor_core::{
        agent::{AgentId, WaitingFor},
        fake::laptop,
        floor::{Floor, Now},
        light::LightState,
        source::{Facts, Report, SourceInfo, SourceReport, State},
    };

    use super::*;
    use crate::{agent, thread::Sort};

    /// Gives the threads that a test names, one at each time, and knows of no answer.
    struct MadeUp(VecDeque<Thread>);

    impl Reader for MadeUp {
        fn read(&mut self) -> Result<Option<Thread>, Unreadable> {
            Ok(self.0.pop_front())
        }

        fn is_over(&self, _prompt: &Prompt) -> bool {
            false
        }
    }

    /// What `opsfloor-codex-threads` does with a reader, in short: a subagent of a made-up chat asks, and the light says who and where.
    #[test]
    fn a_source_needs_nothing_but_a_reader_that_is_made_up() {
        let open: Open = Box::new(|file| {
            let id = file.file_stem().unwrap().to_str().unwrap();
            let sort = if id == "lead" {
                Sort::Chat
            } else {
                Sort::Subagent {
                    session: "lead".to_owned(),
                    parent: "lead".to_owned(),
                }
            };
            let mut thread = Thread::new(id.to_owned(), sort);
            thread.begin_turn("turn".to_owned(), Timestamp::UNIX_EPOCH, true);
            Box::new(MadeUp([thread].into()))
        });
        let prompt = Prompt {
            turn_id: Some("turn".to_owned()),
            asked_at: Timestamp::UNIX_EPOCH,
        };
        let facts_of = |file: &str| {
            let mut reader = open(Path::new(file));
            // Where waiting for the disk is allowed.
            let (reader, thread) = thread::spawn(move || {
                let thread = reader.read();
                (reader, thread)
            })
            .join()
            .unwrap();
            assert!(!reader.is_over(&prompt));
            thread.unwrap().unwrap().facts(None).unwrap()
        };
        let lead = Facts {
            prompts_unseen: true,
            ..facts_of("lead.jsonl")
        };
        let reader = Facts {
            state: Some(State::Waiting(Some(WaitingFor::Permission))),
            ..facts_of("reader.jsonl")
        };

        let mut floor = Floor::new();
        let info = SourceInfo::new("codex-threads", laptop());
        let source = info.id.clone();
        floor.add_source(info, Now::read());
        let report = Report::Snapshot(vec![lead, reader]);
        let report = SourceReport { source, report };
        floor.take(report, Now::read()).unwrap();
        let light = floor.light();
        assert_eq!(light.state, LightState::On);
        assert_eq!(light.calls[0].agent, Some(AgentId::of(&agent("reader"))));
        assert_eq!(
            light.calls[0].answer_url.as_deref(),
            Some("codex://threads/lead")
        );
        assert_eq!(light.prompts_unseen, [AgentId::of(&agent("lead"))]);
    }
}
