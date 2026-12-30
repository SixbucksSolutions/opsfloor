//! Why the folder cannot be watched, without its path: an error goes into the log as it is.

use std::io;

/// Why this source cannot watch, now or for good.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{what}: {reason}")]
pub struct CannotWatch {
    what: &'static str,
    /// What the system says.
    reason: String,
    is_lack: bool,
}

impl CannotWatch {
    /// Whether the system has only run out of something, such as file watches. That passes when another program ends.
    pub(crate) const fn is_lack(&self) -> bool {
        self.is_lack
    }

    fn new(what: &'static str, why: &io::Error) -> Self {
        let code = why.raw_os_error();
        Self {
            what,
            // Only what the system itself says is sure to hold no path.
            reason: code.map_or_else(|| why.kind().to_string(), |_| why.to_string()),
            is_lack: code.is_some_and(|code| LACKS.contains(&code)),
        }
    }
}

/// The folder is there, and cannot be read.
impl From<io::Error> for CannotWatch {
    fn from(why: io::Error) -> Self {
        Self::new(
            "The folder with Claude Code's sessions cannot be read",
            &why,
        )
    }
}

/// The system does not report changes. The text of such an error can name the folder, so it is not taken over.
impl From<notify::Error> for CannotWatch {
    fn from(why: notify::Error) -> Self {
        let what = "The system does not report changes of the folder with Claude Code's sessions";
        let (reason, is_lack) = match why.kind {
            notify::ErrorKind::Io(why) => return Self::new(what, &why),
            notify::ErrorKind::MaxFilesWatch => ("It has no file watch left", true),
            notify::ErrorKind::PathNotFound => ("The folder is not there", false),
            _ => ("It does not say why", false),
        };
        Self {
            what,
            reason: reason.to_owned(),
            is_lack,
        }
    }
}

/// Windows: no more open files, not enough memory, and not enough system resources.
#[cfg(windows)]
const LACKS: [i32; 4] = [4, 8, 14, 1450];

/// `EAGAIN` for a thread, `ENOMEM`, `ENFILE`, `EMFILE` and `ENOSPC`. The last two are also what a user gets who has no watch left.
#[cfg(not(windows))]
const LACKS: [i32; 5] = [11, 12, 23, 24, 28];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_the_system_says_and_no_path() {
        let code = LACKS[0];
        let system = io::Error::from_raw_os_error(code);
        let expected = system.to_string();
        let why = CannotWatch::from(notify::Error::io(system).add_path("/home/somebody".into()));
        assert!(why.is_lack());
        assert!(why.to_string().ends_with(&expected), "{why}");
        for private in [
            notify::Error::generic("/home/somebody").add_path("/home/somebody".into()),
            notify::Error::io(io::Error::other("/home/somebody")),
            notify::Error::path_not_found().add_path("/home/somebody".into()),
        ] {
            let why = CannotWatch::from(private);
            assert!(!why.is_lack());
            assert!(!format!("{why} {why:?}").contains("somebody"), "{why}");
        }
    }

    #[test]
    fn no_watch_left_is_a_lack() {
        let why = notify::Error::new(notify::ErrorKind::MaxFilesWatch);
        assert!(CannotWatch::from(why).is_lack());
    }
}
