//! Why the folder cannot be watched, without its path: an error goes into the log as it is.

use std::io;

/// Why this source cannot watch now.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{what}: {reason}")]
pub(crate) struct CannotWatch {
    what: &'static str,
    /// What the system says.
    reason: String,
}

impl CannotWatch {
    /// There is nothing to watch yet, or not anymore.
    pub(crate) fn no_folder() -> Self {
        Self {
            what: "Claude Code has no folder with sessions",
            reason: "It is waited for".to_owned(),
        }
    }

    fn new(what: &'static str, why: &io::Error) -> Self {
        Self {
            what,
            // Only what the system itself says is sure to hold no path.
            reason: why
                .raw_os_error()
                .map_or_else(|| why.kind().to_string(), |_| why.to_string()),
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_the_system_says_and_no_path() {
        let system = io::Error::from_raw_os_error(5);
        let expected = system.to_string();
        let why = CannotWatch::from(notify::Error::io(system).add_path("/home/somebody".into()));
        assert!(why.to_string().ends_with(&expected), "{why}");
        for private in [
            notify::Error::generic("/home/somebody").add_path("/home/somebody".into()),
            notify::Error::io(io::Error::other("/home/somebody")),
            notify::Error::path_not_found().add_path("/home/somebody".into()),
        ] {
            let why = CannotWatch::from(private);
            assert!(!format!("{why} {why:?}").contains("somebody"), "{why}");
        }
    }
}
