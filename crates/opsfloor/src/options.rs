//! What the program is told on the command line.

use std::ffi::OsString;

/// The port of the page's address.
const PORT: u16 = 8822;

pub(crate) const HELP: &str = "\
Shows every coding agent on this computer, on a page of its own.

Usage: opsfloor [--no-browser] [--port <number>]

  --no-browser      Does not open the page in the browser
  --port <number>   Listens on another port than 8822. Each port has a secret of its own
  --help            Shows this";

/// What somebody wants from the program.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Asked {
    Start(Options),
    Help,
}

/// How to start.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Options {
    pub(crate) port: u16,
    pub(crate) opens_browser: bool,
}

/// What on the command line makes no sense.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum Unclear {
    #[error("OpsFloor has no option {0}")]
    Unknown(String),
    #[error("After --port comes a number from 1 to 65535")]
    Port,
}

pub(crate) fn read(words: impl IntoIterator<Item = OsString>) -> Result<Asked, Unclear> {
    let mut options = Options {
        port: PORT,
        opens_browser: true,
    };
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        match word.to_str() {
            Some("--help" | "-h") => return Ok(Asked::Help),
            Some("--no-browser") => options.opens_browser = false,
            Some("--port") => {
                options.port = words
                    .next()
                    .and_then(|port| port.to_str()?.parse().ok())
                    // The system would choose one by itself, and another one for each address.
                    .filter(|port| *port != 0)
                    .ok_or(Unclear::Port)?;
            }
            _ => return Err(Unclear::Unknown(word.to_string_lossy().into_owned())),
        }
    }
    Ok(Asked::Start(options))
}

#[cfg(test)]
mod tests {
    use super::{Asked, Options, Unclear, read};

    fn asked(words: &[&str]) -> Result<Asked, Unclear> {
        read(words.iter().map(Into::into))
    }

    #[test]
    fn with_no_word_it_opens_the_browser_at_the_usual_port() {
        let usual = Options {
            port: 8822,
            opens_browser: true,
        };
        assert_eq!(asked(&[]), Ok(Asked::Start(usual)));
    }

    #[test]
    fn each_option_is_understood() {
        let other = Options {
            port: 9000,
            opens_browser: false,
        };
        assert_eq!(
            asked(&["--no-browser", "--port", "9000"]),
            Ok(Asked::Start(other))
        );
        assert_eq!(asked(&["--help"]), Ok(Asked::Help));
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for port in [&["--port"][..], &["--port", "0"], &["--port", "70000"]] {
            assert_eq!(asked(port), Err(Unclear::Port));
        }
        assert_eq!(asked(&["page"]), Err(Unclear::Unknown("page".to_owned())));
    }
}
