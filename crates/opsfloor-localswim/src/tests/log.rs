//! What is written into the log, from us and from the libraries, down to the smallest detail.
//!
//! A log is one for all tests of a program. Each test has a thread of its own, and so has its log here.

use std::{cell::RefCell, io, mem, sync::Once};

thread_local! {
    static SAID: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

struct OfThisThread;

impl io::Write for OfThisThread {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        SAID.with_borrow_mut(|said| said.extend_from_slice(text));
        Ok(text.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Keeps the log from now on.
pub(super) fn keep() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(|| OfThisThread)
            .init();
    });
}

/// What this test has written since the last time.
pub(super) fn said() -> String {
    String::from_utf8(SAID.with_borrow_mut(mem::take)).unwrap()
}
