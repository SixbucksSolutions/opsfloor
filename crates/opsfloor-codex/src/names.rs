//! The names that threads were given.
//!
//! A name is not in the thread's own file. It is in `session_index.jsonl`, right in Codex's folder, which gets a line at each new name (tried on
//! 2026-12-30 with Codex 0.180.0 on Linux: a thread that `thread/name/set` renamed). Codex names what it runs for itself there too.

use std::collections::BTreeMap;

use serde_json::Value;

/// The name of each thread in the text of `session_index.jsonl`, by the thread's ID.
///
/// The last line about a thread counts. A line that is not whole yet, or that is of another kind, is passed over, and so is an empty name.
#[must_use]
pub fn names(index: &str) -> BTreeMap<String, String> {
    index.lines().filter_map(name_in).collect()
}

fn name_in(line: &str) -> Option<(String, String)> {
    let line: Value = serde_json::from_str(line).ok()?;
    let id = line.get("id")?.as_str()?;
    let name = line.get("thread_name")?.as_str()?.trim();
    (!name.is_empty()).then(|| (id.to_owned(), name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_name_of_a_thread_counts() {
        let index = concat!(
            r#"{"id":"lamp","thread_name":"First","updated_at":"2026-01-01T12:00:00Z"}"#,
            "\n",
            r#"{"id":"harbor","thread_name":"Rope","updated_at":"2026-01-01T12:00:01Z"}"#,
            "\n",
            r#"{"id":"lamp","thread_name":"Turn the lamp","updated_at":"2026-01-01T12:00:02Z"}"#,
            "\n",
        );
        let names = names(index);
        assert_eq!(names.len(), 2);
        assert_eq!(names["lamp"], "Turn the lamp");
        assert_eq!(names["harbor"], "Rope");
    }

    #[test]
    fn what_is_no_name_is_passed_over() {
        let index = concat!(
            "\n",
            r#"{"id":"lamp"}"#,
            "\n",
            r#"{"id":"lamp","thread_name":" "}"#,
            "\n",
            r#"{"id":"harbor","thread_name":"Rope"}"#,
            "\r\n",
            r#"{"id":"lamp","thread_na"#,
        );
        assert_eq!(names(index).into_keys().collect::<Vec<_>>(), ["harbor"]);
    }
}
