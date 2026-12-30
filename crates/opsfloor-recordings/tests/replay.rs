//! What the README says about the order in time, shown on the recordings themselves.

use opsfloor_recordings::{Change, Event, load, schema};
use serde_json::Value;
use std::fs;

const SYSTEMS: [&str; 2] = ["windows", "linux"];

/// The statuses of the chat, without repeats.
fn statuses(events: &[Event]) -> Vec<String> {
    let mut all: Vec<String> = events
        .iter()
        .filter_map(|event| match &event.change {
            Change::Write { json, .. } => json["status"].as_str().map(str::to_owned),
            _ => None,
        })
        .collect();
    all.dedup();
    all
}

#[test]
fn alone_goes_through_every_status() {
    for system in SYSTEMS {
        let events = load(system, "alone").unwrap();
        assert_eq!(
            statuses(&events),
            [
                "idle", "busy", "waiting", "busy", "idle", "busy", "waiting", "busy", "idle"
            ],
            "{system}"
        );
        assert!(events.is_sorted_by_key(|event| event.ms), "{system}");
    }
}

#[test]
fn a_subagent_names_its_parent_only_when_that_is_a_subagent() {
    for system in SYSTEMS {
        let mut parents = 0;
        for event in load(system, "subagents").unwrap() {
            if let Change::Write { json, .. } = &event.change
                && let Some(depth) = json["spawnDepth"].as_u64()
            {
                assert_eq!(json["parentAgentId"].is_string(), depth > 1, "{system}");
                parents += usize::from(depth > 1);
            }
        }
        assert!(parents > 0, "{system}");
    }
}

#[test]
fn a_killed_chat_finishes_nothing() {
    for system in SYSTEMS {
        let events = load(system, "killed").unwrap();
        assert_eq!(statuses(&events).last().unwrap(), "busy", "{system}");
        let finished = |event: &Event| matches!(&event.change, Change::Write { json, .. } if json["finished"] == true);
        assert!(!events.iter().any(finished), "{system}");
        // Windows drops the file when somebody asks for the list, and Linux keeps it
        let removed = |event: &Event| matches!(&event.change, Change::Remove { file } if file.starts_with("sessions/"));
        assert_eq!(events.iter().any(removed), system == "windows", "{system}");
    }
}

#[test]
fn a_chat_that_an_agent_starts_names_the_session_that_ran_the_command() {
    for system in SYSTEMS {
        if system == "windows" {
            continue;
        }
        // Who ran a `claude` in the background, and whom each new chat names, both in the order of time
        let (mut ran, mut named, mut cleared) = (Vec::new(), Vec::new(), Vec::new());
        for event in load(system, "cleared").unwrap() {
            let Change::Append { line, .. } = &event.change else {
                continue;
            };
            let blocks = line["message"]["content"].as_array();
            if blocks
                .into_iter()
                .flatten()
                .any(|block| block["input"]["run_in_background"] == true)
            {
                ran.push(line["sessionId"].clone());
            }
            if line["type"] == "derived-from" {
                let [entry] = line["sessions"].as_array().unwrap().as_slice() else {
                    panic!("Each chat here names one other: {system}");
                };
                if entry["via"] == "clear" {
                    cleared.push(entry["id"].clone());
                } else {
                    assert_eq!(entry["via"], "subprocess", "{system}");
                    assert_eq!(entry["started"], line["sessionId"], "{system}");
                    named.push(entry["id"].clone());
                }
            }
        }
        assert_eq!(named, ran, "{system}");
        // The first one was cleared after it, and the second one had been cleared twice before
        let [first, second] = named.as_slice() else {
            panic!("Two chats were started: {system}");
        };
        assert_eq!(cleared.len(), 2, "{system}");
        assert_eq!(cleared.first(), Some(first), "{system}");
        assert!(!cleared.contains(second), "{system}");
    }
}

#[test]
fn a_replay_ends_with_the_files_that_claude_left() {
    for system in SYSTEMS {
        for name in schema::all_names() {
            if system == "windows" && name == "cleared" {
                continue;
            }
            let root = std::env::temp_dir().join(format!(
                "opsfloor-replay-{system}-{name}-{}",
                std::process::id()
            ));
            let events = load(system, name).unwrap();
            let mut lines = 0;
            for event in &events {
                event.apply(&root).unwrap();
                lines += usize::from(matches!(event.change, Change::Append { .. }));
            }
            let mut found = 0;
            let mut folders = vec![root.clone()];
            while let Some(folder) = folders.pop() {
                for path in fs::read_dir(folder)
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                {
                    if path.is_dir() {
                        folders.push(path);
                    } else if path.extension().is_some_and(|end| end == "jsonl") {
                        let text = fs::read_to_string(path).unwrap();
                        for line in text.lines() {
                            serde_json::from_str::<Value>(line).unwrap();
                            found += 1;
                        }
                    }
                }
            }
            assert_eq!(found, lines, "{system}/{name}");
            fs::remove_dir_all(root).unwrap();
        }
    }
}
