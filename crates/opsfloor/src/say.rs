//! What the program says to the person who started it.

use std::{
    error::Error,
    fmt,
    io::{self, Write as _},
    iter,
    panic::PanicHookInfo,
    thread,
};

use jiff::ZonedDateTime;
use tracing_subscriber::fmt::{format::Writer, time::FormatTime};

/// Says something. When nobody can read it anymore, such as after the window is gone, that is no reason to stop.
pub(crate) fn say(text: &str) {
    // In one piece, so that whoever reads it does not get half of it.
    drop(io::stdout().write_all(format!("{text}\n").as_bytes()));
}

/// Says what went wrong.
pub(crate) fn say_wrong(text: &str) {
    drop(writeln!(io::stderr(), "{text}"));
}

/// An error as a sentence, with what led to it.
pub(crate) fn with_causes(error: &(dyn Error + 'static)) -> String {
    iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

/// Where a panic was, and nothing else: its text can quote a chat's title.
pub(crate) fn of_a_panic(panic: &PanicHookInfo<'_>) -> String {
    let thread = thread::current();
    let name = thread.name().unwrap_or("without a name");
    panic.location().map_or_else(
        || format!("OpsFloor made a mistake in the thread {name}. Rust does not say where."),
        |place| format!("OpsFloor made a mistake at {place}, in the thread {name}."),
    )
}

/// The time in the log, as a person reads it: `5:19am`, in the time zone of this computer.
pub(crate) struct Clock;

impl FormatTime for Clock {
    fn format_time(&self, writer: &mut Writer<'_>) -> fmt::Result {
        write!(writer, "{}", ZonedDateTime::now().strftime("%-I:%M%P"))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io,
        panic::{self, catch_unwind},
        sync::{Arc, Mutex},
    };

    use super::{of_a_panic, with_causes};

    #[derive(Debug, thiserror::Error)]
    #[error("The files cannot be kept")]
    struct Files(#[source] io::Error);

    #[test]
    fn an_error_says_what_led_to_it() {
        let error = Files(io::Error::other("The disk is full"));
        assert_eq!(
            with_causes(&error),
            "The files cannot be kept: The disk is full"
        );
    }

    #[test]
    fn a_panic_says_where_and_never_what() {
        let said = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&said);
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            heard.lock().unwrap().push(of_a_panic(panic));
        }));
        let panicked = catch_unwind(|| panic!("The title of a chat"));
        panic::set_hook(before);

        assert!(panicked.is_err());
        let said = said.lock().unwrap().join("\n");
        assert!(said.contains("say.rs:"), "{said}");
        assert!(!said.contains("title"), "{said}");
    }
}
