//! Reads the file of one thread. `#0085` fills [`open`], and `#0007` uses it through [`Open`].

use std::{io, path::Path};

use jiff::Timestamp;

use crate::thread::Thread;

/// A prompt for permission, as OpsFloor's hook noted it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prompt {
    /// The turn in which Codex asked. `None` when the note does not say it.
    pub turn_id: Option<String>,
    /// When the hook ran. That is right before Codex asks.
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
    /// While nothing says so, it is `false`. An allowed command may be on file only when it has ended, so a prompt can look open for longer
    /// than it was. It says nothing about who answers: [`Thread::reviewed`] does, for the reviewer's thread. It MUST NOT say `true` because another command has ended that ran beside the one that Codex asks for.
    fn is_over(&self, prompt: &Prompt) -> bool;
}

/// What opens the file of a thread: [`open`], or in a test something that is made up.
pub type Open = Box<dyn Fn(&Path) -> Box<dyn Reader> + Send + Sync>;

/// A reader of the thread in this file. It reads nothing before it is asked, so a file that is gone shows at the first [`Reader::read`].
#[must_use]
pub fn open(file: &Path) -> Box<dyn Reader> {
    // `#0085` puts its own reader here.
    let _ = file;
    Box::new(NotYet)
}

/// Stands here until `#0085`. It says that it cannot read, so that nobody takes its silence for a calm thread.
struct NotYet;

impl Reader for NotYet {
    fn read(&mut self) -> Result<Option<Thread>, Unreadable> {
        Err(Unreadable(io::ErrorKind::Unsupported))
    }

    fn is_over(&self, _prompt: &Prompt) -> bool {
        false
    }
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
    use crate::{
        agent,
        thread::{Sort, Turn},
    };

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
        let turns = vec![Turn {
            id: "turn".to_owned(),
            began_at: Timestamp::UNIX_EPOCH,
            ended_at: None,
            started_by_a_person: true,
        }];
        let open: Open = Box::new(move |file| {
            let id = file.file_stem().unwrap().to_str().unwrap();
            let sort = if id == "lead" {
                Sort::Chat
            } else {
                Sort::Subagent {
                    session: "lead".to_owned(),
                    parent: "lead".to_owned(),
                }
            };
            let thread = Thread {
                turns: turns.clone(),
                ..Thread::new(id.to_owned(), sort)
            };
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

    #[test]
    fn until_it_is_filled_it_says_that_it_cannot_read() {
        let open: Open = Box::new(open);
        let mut reader = open(Path::new("made-up.jsonl"));
        assert_eq!(reader.read(), Err(Unreadable(io::ErrorKind::Unsupported)));
    }
}
