//! Why the folder cannot be watched, without its path: an error goes into the log as it is.

use std::io;

/// Why this source cannot watch now.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{what}: {reason}")]
pub struct CannotWatch {
    what: &'static str,
    /// What the system says.
    reason: String,
    is_refused: bool,
}

impl CannotWatch {
    /// Whether this program may not read the folder. Everything else can pass by itself: a lack of file watches or of memory, or a
    /// drive that is away.
    pub(crate) const fn is_refused(&self) -> bool {
        self.is_refused
    }

    /// There is nothing to watch yet, or not anymore.
    pub(crate) fn no_folder() -> Self {
        Self {
            what: "Claude Code has no folder with sessions",
            reason: "It is waited for".to_owned(),
            is_refused: false,
        }
    }

    fn new(what: &'static str, why: &io::Error) -> Self {
        Self {
            what,
            // Only what the system itself says is sure to hold no path.
            reason: why
                .raw_os_error()
                .map_or_else(|| why.kind().to_string(), |_| why.to_string()),
            is_refused: why.kind() == io::ErrorKind::PermissionDenied,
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
        let reason = match why.kind {
            notify::ErrorKind::Io(why) => return Self::new(what, &why),
            notify::ErrorKind::MaxFilesWatch => "It has no file watch left",
            notify::ErrorKind::PathNotFound => "The folder is not there",
            _ => "It does not say why",
        };
        Self {
            what,
            reason: reason.to_owned(),
            is_refused: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_the_system_says_and_no_path() {
        // `EACCES`, and `ERROR_ACCESS_DENIED` of Windows.
        let system = io::Error::from_raw_os_error(if cfg!(windows) { 5 } else { 13 });
        let expected = system.to_string();
        let why = CannotWatch::from(notify::Error::io(system).add_path("/home/somebody".into()));
        assert!(why.is_refused());
        assert!(why.to_string().ends_with(&expected), "{why}");
        for private in [
            notify::Error::generic("/home/somebody").add_path("/home/somebody".into()),
            notify::Error::io(io::Error::other("/home/somebody")),
            notify::Error::path_not_found().add_path("/home/somebody".into()),
        ] {
            let why = CannotWatch::from(private);
            assert!(!why.is_refused());
            assert!(!format!("{why} {why:?}").contains("somebody"), "{why}");
        }
    }

    #[test]
    fn nothing_else_is_a_refusal() {
        // On Linux and on Windows: no open file left, not enough memory, no such path, and a drive that is not ready.
        for code in [2, 3, 4, 8, 11, 12, 14, 21, 23, 24, 28, 1450, 1455, 1816] {
            let why = CannotWatch::from(io::Error::from_raw_os_error(code));
            assert!(!why.is_refused(), "{why}");
        }
        let why = notify::Error::new(notify::ErrorKind::MaxFilesWatch);
        assert!(!CannotWatch::from(why).is_refused());
        assert!(!CannotWatch::no_folder().is_refused());
    }
}
