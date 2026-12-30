//! How often the log says the same thing. Any website can have its requests refused, as often as it likes, and MUST NOT fill the log so.

use std::{
    collections::HashMap,
    hash::Hash,
    time::{Duration, Instant},
};

/// One line for each reason in this time.
const ONE_LINE_IN: Duration = Duration::from_secs(60);

/// When each reason was last written down, and how many were left out since.
#[derive(Debug)]
pub(crate) struct Lines<Reason>(HashMap<Reason, (Instant, u64)>);

impl<Reason> Default for Lines<Reason> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<Reason: Eq + Hash> Lines<Reason> {
    /// Whether to write a line now, and how many of the same reason were left out since the last one.
    pub(crate) fn next(&mut self, reason: Reason, now: Instant) -> Option<u64> {
        if let Some((last, left_out)) = self.0.get_mut(&reason)
            && now.duration_since(*last) < ONE_LINE_IN
        {
            *left_out += 1;
            return None;
        }
        let before = self.0.insert(reason, (now, 0));
        Some(before.map_or(0, |(_, left_out)| left_out))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Lines, ONE_LINE_IN};

    #[test]
    fn a_reason_gets_a_line_at_once_and_then_one_in_a_while_with_the_number_left_out() {
        let mut lines = Lines::default();
        let start = Instant::now();
        let just_before = start + Duration::from_millis(59_999);
        assert_eq!(lines.next("a site", start), Some(0));
        assert_eq!(lines.next("a site", start), None);
        assert_eq!(lines.next("a site", just_before), None);
        // Another reason does not have to wait for it.
        assert_eq!(lines.next("no secret", just_before), Some(0));
        assert_eq!(lines.next("a site", start + ONE_LINE_IN), Some(2));
        assert_eq!(lines.next("a site", start + ONE_LINE_IN * 2), Some(0));
    }
}
