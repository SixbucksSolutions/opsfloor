//! What the program is told on the command line.

use std::ffi::OsString;

use crate::drill::order::Order;

/// The port of the page's address, unless somebody names another one.
pub(crate) const PORT: u16 = 8822;

pub(crate) const HELP: &str = "\
Shows every coding agent on this computer, on a page of its own.

Usage: opsfloor [--no-browser] [--port <number>] [--drill]
       opsfloor (--silence <source> | --speak <source>)... [--port <number>]

  --no-browser        Does not open the page in the browser
  --port <number>     Listens on another port than 8822. Each port has a secret of its own
  --drill             Lets somebody silence a source on purpose, and says so on the page the whole time
  --help              Shows this

While an OpsFloor runs that was started with --drill, from another window:

  --silence <source>  Makes the source silent, as if it hung. OpsFloor names its sources when a drill starts
  --speak <source>    Lets it speak again";

/// What somebody wants from the program.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Asked {
    Start(Options),
    /// To tell the one that runs at this port which sources are to be silent.
    Tell(u16, Vec<Order>),
    Help,
}

/// How to start.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Options {
    pub(crate) port: u16,
    pub(crate) opens_browser: bool,
    /// Whether somebody can silence a source on purpose.
    pub(crate) is_drill: bool,
}

/// What on the command line makes no sense.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum Unclear {
    #[error("OpsFloor has no option {0}")]
    Unknown(String),
    #[error("After --port comes a number from 1 to 65535")]
    Port,
    #[error("After {0} comes the name of a source, such as claude-sessions@laptop")]
    Source(&'static str),
    #[error(
        "--silence and --speak are for an OpsFloor that runs already, so --drill and --no-browser do not go with them"
    )]
    StartAndTell,
}

pub(crate) fn read(words: impl IntoIterator<Item = OsString>) -> Result<Asked, Unclear> {
    let mut options = Options {
        port: PORT,
        opens_browser: true,
        is_drill: false,
    };
    let mut orders = Vec::new();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        match word.to_str() {
            Some("--help" | "-h") => return Ok(Asked::Help),
            Some("--no-browser") => options.opens_browser = false,
            Some("--drill") => options.is_drill = true,
            Some("--silence") => orders.push(order("--silence", true, words.next())?),
            Some("--speak") => orders.push(order("--speak", false, words.next())?),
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
    if orders.is_empty() {
        return Ok(Asked::Start(options));
    }
    if options.is_drill || !options.opens_browser {
        return Err(Unclear::StartAndTell);
    }
    Ok(Asked::Tell(options.port, orders))
}

fn order(option: &'static str, silent: bool, source: Option<OsString>) -> Result<Order, Unclear> {
    let source = source
        .and_then(|source| source.into_string().ok())
        // Somebody forgot the name, and this is the next option.
        .filter(|source| !source.is_empty() && !source.starts_with('-'))
        .ok_or(Unclear::Source(option))?;
    Ok(Order { source, silent })
}

#[cfg(test)]
mod tests {
    use super::{Asked, Options, Order, Unclear, read};

    fn asked(words: &[&str]) -> Result<Asked, Unclear> {
        read(words.iter().map(Into::into))
    }

    #[test]
    fn with_no_word_it_opens_the_browser_at_the_usual_port_and_is_no_drill() {
        let usual = Options {
            port: 8822,
            opens_browser: true,
            is_drill: false,
        };
        assert_eq!(asked(&[]), Ok(Asked::Start(usual)));
    }

    #[test]
    fn each_option_is_understood() {
        let other = Options {
            port: 9000,
            opens_browser: false,
            is_drill: true,
        };
        assert_eq!(
            asked(&["--no-browser", "--drill", "--port", "9000"]),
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

    #[test]
    fn an_order_goes_to_the_one_that_runs() {
        let order = |source: &str, silent| Order {
            source: source.to_owned(),
            silent,
        };
        assert_eq!(
            asked(&["--silence", "one@laptop", "--speak", "two"]),
            Ok(Asked::Tell(
                8822,
                vec![order("one@laptop", true), order("two", false)]
            ))
        );
        assert_eq!(
            asked(&["--port", "9000", "--speak", "two"]),
            Ok(Asked::Tell(9000, vec![order("two", false)]))
        );
        for lacks_a_name in [&["--silence"][..], &["--silence", "--port", "9000"]] {
            assert_eq!(asked(lacks_a_name), Err(Unclear::Source("--silence")));
        }
        // It would look as if it had started one.
        for start in ["--drill", "--no-browser"] {
            assert_eq!(
                asked(&[start, "--silence", "two"]),
                Err(Unclear::StartAndTell)
            );
        }
    }
}
