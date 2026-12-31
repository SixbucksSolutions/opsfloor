//! What lines mean that no recording has. They are made up, in the form that Codex 0.180.0 writes.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise, its helpers too"
)]
#![expect(
    clippy::needless_pass_by_value,
    reason = "Each value is made for the line that it goes into"
)]

use std::{fs::OpenOptions, io::Write as _, path::PathBuf};

use jiff::Timestamp;
use opsfloor_codex::{
    read::{self, Prompt, Reader},
    thread::{Asks, Failure, Sort, Thread, asks_a_person_since},
};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The first line of a chat that a person began.
fn chat() -> Value {
    json!({ "id": "lead", "session_id": "lead", "source": "vscode", "cwd": "/work" })
}

/// A thread whose file is written line by line.
struct Written {
    _folder: TempDir,
    file: PathBuf,
    reader: Box<dyn Reader>,
    lines: u64,
}

impl Written {
    fn new(about: Value) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("rollout.jsonl");
        let mut written = Self {
            reader: read::open(&file),
            _folder: folder,
            file,
            lines: 0,
        };
        written.add(0, "session_meta", about);
        written
    }

    /// Writes one line, so many milliseconds after the first one, and says how the thread is then.
    fn add(&mut self, ms: i64, kind: &str, payload: Value) -> Thread {
        let line = json!({
            "timestamp": at(ms).to_string(),
            "ordinal": self.lines,
            "type": kind,
            "payload": payload,
        });
        self.lines += 1;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
            .unwrap();
        writeln!(file, "{line}").unwrap();
        self.reader.read().unwrap().unwrap()
    }

    fn begin(&mut self, ms: i64, turn: &str) -> Thread {
        let turn = json!({ "type": "task_started", "turn_id": turn });
        self.add(ms, "event_msg", turn)
    }

    fn end(&mut self, ms: i64, turn: &str) -> Thread {
        let turn = json!({ "type": "task_complete", "turn_id": turn });
        self.add(ms, "event_msg", turn)
    }

    /// Something in the turn `t1` is finished.
    fn item(&mut self, ms: i64, item: Value) -> Thread {
        let item = json!({ "type": "item_completed", "turn_id": "t1", "item": item });
        self.add(ms, "event_msg", item)
    }

    fn person_writes(&mut self, ms: i64, text: &str) -> Thread {
        let content = json!([{ "type": "text", "text": text }]);
        self.item(ms, json!({ "type": "UserMessage", "content": content }))
    }

    /// The model runs a script.
    fn exec(&mut self, ms: i64, call: &str) {
        let call = json!({ "type": "custom_tool_call", "name": "exec", "call_id": call });
        self.add(ms, "response_item", call);
    }

    /// The model calls another tool.
    fn call(&mut self, ms: i64, name: &str, call: &str) {
        let call = json!({ "type": "function_call", "name": name, "call_id": call });
        self.add(ms, "response_item", call);
    }

    fn output(&mut self, ms: i64, call: &str) {
        let output = json!({ "type": "custom_tool_call_output", "call_id": call });
        self.add(ms, "response_item", output);
    }

    /// Whether a prompt of the turn `t1` is over. A note without its turn has to come to the same.
    fn is_over(&self, asked_at: i64) -> bool {
        let [with, without] = [Some("t1"), None].map(|turn| {
            self.reader.is_over(&Prompt {
                turn_id: turn.map(str::to_owned),
                asked_at: at(asked_at),
            })
        });
        assert_eq!(with, without);
        with
    }
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(1_800_000_000_000 + ms).unwrap()
}

/// A chat in its turn `t1`, which a person began.
fn at_work() -> Written {
    let mut chat = Written::new(chat());
    chat.begin(10, "t1");
    chat.person_writes(20, "Mend the lamp");
    chat
}

#[test]
fn a_prompt_is_over_with_the_output_of_its_call() {
    let mut chat = at_work();
    assert!(!chat.is_over(1050));
    chat.exec(1000, "a");
    assert!(!chat.is_over(1050));
    chat.output(9000, "a");
    assert!(chat.is_over(1050));
    // One that came later is another one
    assert!(!chat.is_over(9100));
}

#[test]
fn an_output_that_was_on_its_way_ends_no_prompt() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.exec(1001, "b");
    // One of the two asked, at 2000. The other one had ended by then, and its line came a moment later.
    chat.output(2400, "a");
    assert!(!chat.is_over(2000));
    chat.output(9000, "b");
    assert!(chat.is_over(2000));
}

#[test]
fn the_output_of_the_call_that_asked_ends_nothing_when_it_comes_too_soon() {
    // Nobody answers so fast. It stays open until the next output says that nothing waits.
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(2400, "a");
    assert!(!chat.is_over(2000));
    chat.exec(2600, "b");
    assert!(!chat.is_over(2000));
    chat.output(3000, "b");
    assert!(chat.is_over(2000));
}

#[test]
fn an_output_that_waited_for_the_end_of_the_answer_ends_no_prompt() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.exec(4000, "b");
    // `a` was done long ago, and its output could be written only now
    chat.add(4900, "token_usage_record", json!({}));
    chat.output(4950, "a");
    assert!(!chat.is_over(2000));
    chat.output(9000, "b");
    assert!(chat.is_over(2000));
}

#[test]
fn two_prompts_side_by_side_are_over_together() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    let command = json!({ "type": "CommandExecution", "id": "x", "status": "completed" });
    chat.item(5000, command);
    assert!(!chat.is_over(1050));
    assert!(!chat.is_over(1200));
    chat.output(5100, "a");
    assert!(chat.is_over(1050));
    assert!(chat.is_over(1200));
}

#[test]
fn a_script_in_the_background_asks_while_no_call_is_open() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(2000, "a");
    // It asks at 5000
    assert!(!chat.is_over(5000));
    chat.exec(6000, "b");
    assert!(!chat.is_over(5000));
    // This one is held back until the answer
    chat.output(20_000, "b");
    assert!(chat.is_over(5000));
}

#[test]
fn a_call_whose_output_is_not_held_back_says_nothing_about_a_script() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(2000, "a");
    chat.call(4000, "apply_patch", "b");
    chat.output(6000, "b");
    assert!(!chat.is_over(5000));
    chat.call(7000, "wait", "c");
    chat.output(20_000, "c");
    assert!(chat.is_over(5000));
}

#[test]
fn a_call_of_an_older_model_ends_its_own_prompt() {
    let mut chat = at_work();
    chat.call(1000, "shell", "a");
    assert!(!chat.is_over(1050));
    chat.output(1300, "a");
    assert!(chat.is_over(1050));
}

#[test]
fn the_calls_that_never_ask_do_not_matter() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    let wait = json!({
        "type": "function_call", "namespace": "collaboration", "name": "wait", "call_id": "b",
    });
    chat.add(1001, "response_item", wait);
    chat.call(1002, "request_user_input_async", "c");
    chat.output(3000, "b");
    chat.output(3001, "c");
    assert!(!chat.is_over(1050));
    chat.output(9000, "a");
    assert!(chat.is_over(1050));
}

#[test]
fn an_output_in_the_file_of_a_subagent_ends_no_prompt_of_its_parent() {
    let mut lead = at_work();
    lead.exec(1000, "a");
    let mut subagent = Written::new(json!({
        "id": "lamp", "session_id": "lead", "thread_source": "subagent",
        "source": { "subagent": { "thread_spawn": { "parent_thread_id": "lead" } } },
    }));
    subagent.begin(1100, "t1");
    subagent.exec(1200, "b");
    subagent.output(9000, "b");
    assert!(!lead.is_over(1050));
}

#[test]
fn a_prompt_ends_with_its_turn() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.end(3000, "t1");
    assert!(chat.is_over(1050));
    chat.begin(4000, "t2");
    assert!(chat.is_over(1050));
    chat.exec(5000, "b");
    let later = Prompt {
        turn_id: Some("t2".to_owned()),
        asked_at: at(5050),
    };
    assert!(!chat.reader.is_over(&later));
}

#[test]
fn a_prompt_of_a_turn_that_is_not_on_file_yet_is_open() {
    let mut chat = at_work();
    chat.end(3000, "t1");
    for turn_id in [Some("t2".to_owned()), None] {
        let asked_at = at(4000);
        assert!(!chat.reader.is_over(&Prompt { turn_id, asked_at }));
    }
    let nothing_read = read::open(&chat.file);
    let asked_at = at(1050);
    let prompt = Prompt {
        turn_id: None,
        asked_at,
    };
    assert!(!nothing_read.is_over(&prompt));
}

/// Codex's reviewer of the thread `lead`.
fn reviewer() -> Written {
    Written::new(json!({
        "id": "judge", "thread_source": "guardian_review", "parent_thread_id": "lead",
        "source": { "subagent": { "other": "guardian" } },
    }))
}

/// A turn's end with an error of this kind.
fn failed(turn: &str, kind: Value) -> Value {
    let error = json!({ "message": "Private", "codex_error_info": kind });
    json!({ "type": "task_complete", "turn_id": turn, "error": error })
}

/// Since when a person has to answer what `lead` asked, in milliseconds.
fn since(reviewer: &Thread, asked_at: i64) -> Option<i64> {
    asks_a_person_since("lead", at(asked_at), [reviewer])
        .map(|since| since.duration_since(at(0)).as_millis().try_into().unwrap())
}

#[test]
fn a_review_that_failed_leaves_the_prompt_to_the_person() {
    let mut reviewer = reviewer();
    assert_eq!(since(&reviewer.begin(1040, "r1"), 1000), None);
    let large = failed("r1", json!("context_window_exceeded"));
    let large = reviewer.add(4000, "event_msg", large);
    assert_eq!(since(&large, 1000), Some(4000));

    // One without an error did its work
    reviewer.begin(9040, "r2");
    let done = json!({ "type": "task_complete", "turn_id": "r2", "error": null });
    let done = reviewer.add(9500, "event_msg", done);
    assert_eq!(since(&done, 9000), None);
}

#[test]
fn only_the_errors_that_codex_tries_again_leave_the_prompt_to_the_reviewer() {
    let status = |kind: &str, status: Value| json!({ kind: { "http_status_code": status } });
    let again = [
        json!("flex_unavailable"),
        json!("internal_server_error"),
        json!("policy_capacity_unavailable"),
        json!("rate_limit_exceeded"),
        json!("server_overloaded"),
        status("http_connection_failed", json!(null)),
        status("http_connection_failed", json!(503)),
        status("response_stream_connection_failed", json!(429)),
        status("response_stream_disconnected", json!(408)),
        status("response_too_many_failed_attempts", json!(599)),
    ];
    let for_good = [
        json!("context_window_exceeded"),
        json!("usage_limit_exceeded"),
        json!("unauthorized"),
        json!("other"),
        json!("a_new_one"),
        json!(null),
        json!(5),
        json!([]),
        json!({}),
        json!("http_connection_failed"),
        status("http_connection_failed", json!(401)),
        status("response_stream_disconnected", json!(600)),
        status("a_new_one", json!(503)),
        json!({ "server_overloaded": null }),
    ];
    let how = |kind: Value| {
        let mut reviewer = reviewer();
        reviewer.begin(1040, "r1");
        let end = reviewer.add(4000, "event_msg", failed("r1", kind));
        end.turns[0].failed.unwrap()
    };
    for kind in again {
        assert_eq!(how(kind.clone()), Failure::TriedAgain, "{kind}");
    }
    for kind in for_good {
        assert_eq!(how(kind.clone()), Failure::ForGood, "{kind}");
    }
    // An error without its kind, and one that is only a text
    for error in [json!({}), json!("Private"), json!(1), json!([])] {
        let mut reviewer = reviewer();
        reviewer.begin(1040, "r1");
        let end = json!({ "type": "task_complete", "turn_id": "r1", "error": error });
        let end = reviewer.add(4000, "event_msg", end);
        assert_eq!(end.turns[0].failed, Some(Failure::ForGood));
    }
}

/// Codex holds no output back while its reviewer looks at the prompt, only while a person is asked.
#[test]
fn an_output_from_during_a_review_that_failed_ends_no_prompt() {
    let large = |began: i64, ended: i64| {
        let mut reviewer = reviewer();
        reviewer.begin(began, "r1");
        reviewer.add(
            ended,
            "event_msg",
            failed("r1", json!("context_window_exceeded")),
        )
    };
    // A script in the background asks at 38 s, and a `wait` gives back at 43.1 s
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(31_000, "a");
    chat.call(33_100, "wait", "b");
    chat.output(43_100, "b");
    let asked_at = since(&large(38_040, 46_000), 38_000).unwrap();
    assert_eq!(asked_at, 46_000);
    assert!(!chat.is_over(asked_at));
    chat.call(45_000, "wait", "c");
    assert!(!chat.is_over(asked_at));
    chat.output(60_000, "c");
    assert!(chat.is_over(asked_at));

    // The call that asked gives back by itself after 5 s
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(6000, "a");
    let asked_at = since(&large(1090, 8000), 1050).unwrap();
    assert!(!chat.is_over(asked_at));
    chat.call(9000, "wait", "b");
    assert!(!chat.is_over(asked_at));
    chat.output(20_000, "b");
    assert!(chat.is_over(asked_at));
}

/// Seen by the reviewer of this code on 2026-12-30: Codex named the first turn all the time.
#[test]
fn a_script_that_asks_in_a_later_turn_names_the_turn_in_which_it_began() {
    let mut chat = at_work();
    chat.exec(1000, "a");
    chat.output(2000, "a");
    chat.end(3000, "t1");
    // `is_over` names `t1`. Its second turn is not on file yet.
    assert!(!chat.is_over(20_000));
    chat.begin(19_000, "t2");
    assert!(!chat.is_over(20_000));
    chat.exec(21_000, "b");
    assert!(!chat.is_over(20_000));
    chat.output(35_000, "b");
    assert!(chat.is_over(20_000));
    // Another one, which ends with that second turn
    assert!(!chat.is_over(40_000));
    chat.end(50_000, "t2");
    assert!(chat.is_over(40_000));
    chat.begin(60_000, "t3");
    assert!(chat.is_over(40_000));
}

#[test]
fn a_message_that_wants_no_answer_is_no_question() {
    let mut chat = at_work();
    let message = |questions: Value| json!({ "type": "AgentMessage", "id": "q", "delivery": "async", "questions": questions });
    for nothing in [json!(null), json!([])] {
        assert!(chat.item(1000, message(nothing)).questions.is_empty());
    }
    let one = json!([{ "title": "Which lamp?" }]);
    assert_eq!(chat.item(2000, message(one)).questions[0].id, "q");
}

#[test]
fn a_stopped_turn_takes_only_its_own_questions_with_it() {
    let mut chat = at_work();
    let question =
        json!({ "type": "AgentMessage", "id": "q", "delivery": "async", "questions": [{}] });
    chat.item(1000, question);
    chat.end(2000, "t1");
    // Another turn begins by itself, such as with the answer of a subagent, and is stopped
    let now = chat.begin(3000, "t2");
    assert_eq!(now.questions.len(), 1);
    let stop = |turn: &str| json!({ "type": "turn_aborted", "turn_id": turn });
    let now = chat.add(4000, "event_msg", stop("t2"));
    assert!(now.open_turn().is_none());
    assert_eq!(now.questions.len(), 1);
    let now = chat.person_writes(5000, "The left one");
    assert!(now.questions.is_empty());
}

#[test]
fn a_turn_that_an_agent_began_is_not_one_of_a_person() {
    let mut chat = at_work();
    chat.end(1000, "t1");
    chat.begin(2000, "t2");
    chat.add(2010, "response_item", json!({ "type": "agent_message" }));
    // A person steers it afterwards
    let now = chat.person_writes(3000, "And the bulb");
    assert_eq!(
        now.turns
            .iter()
            .map(|turn| turn.started_by_a_person)
            .collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn what_is_copied_from_the_parent_does_not_count() {
    let mut about = json!({
        "id": "lamp", "session_id": "lead", "cwd": "/work", "thread_source": "subagent",
        "subagent_history_start_ordinal": 7,
        "source": { "subagent": { "thread_spawn": { "parent_thread_id": "lead" } } },
    });
    about["agent_path"] = json!("/root/lamp");
    let mut subagent = Written::new(about);
    subagent.begin(10, "t1");
    subagent.person_writes(20, "Mend the lamp");
    subagent.exec(30, "a");
    let question =
        json!({ "type": "AgentMessage", "id": "q", "delivery": "async", "questions": [{}] });
    subagent.item(40, question);
    subagent.add(
        50,
        "turn_context",
        json!({ "model": "big", "cwd": "/other" }),
    );
    let copied = subagent.add(60, "response_item", json!({ "type": "message" }));
    assert_eq!(
        copied,
        Thread {
            title: Some("lamp".to_owned()),
            folder: Some("/work".to_owned()),
            ..Thread::new(
                "lamp".to_owned(),
                Sort::Subagent {
                    session: "lead".to_owned(),
                    parent: "lead".to_owned()
                }
            )
        }
    );
    // Its own first line
    assert_eq!(subagent.begin(70, "own").open_turn().unwrap().id, "own");
    subagent.exec(1000, "b");
    let prompt = Prompt {
        turn_id: Some("own".to_owned()),
        asked_at: at(1050),
    };
    assert!(!subagent.reader.is_over(&prompt));
    subagent.output(9000, "b");
    assert!(subagent.reader.is_over(&prompt));
}

#[test]
fn a_chat_of_codex_exec_that_goes_on_in_the_app_can_wait_for_a_person() {
    let mut chat = Written::new(json!({ "id": "lead", "source": "exec" }));
    let begin = |id: &str, by: Value| json!({ "type": "task_started", "turn_id": id, "turn_attribution": { "turn_trigger": by } });
    let now = chat.add(10, "event_msg", begin("t1", json!("exec")));
    assert!(now.answers_itself);
    chat.end(1000, "t1");
    let now = chat.add(2000, "event_msg", begin("t2", json!(null)));
    assert!(!now.answers_itself);
}

#[test]
fn what_sort_of_thread_it_is() {
    let spawn = json!({ "subagent": { "thread_spawn": { "parent_thread_id": "lead" } } });
    let subagent = || Sort::Subagent {
        session: "lead".to_owned(),
        parent: "lead".to_owned(),
    };
    let reviewer = || Sort::Reviewer {
        of: "lead".to_owned(),
    };
    let cases = [
        (json!({ "source": "vscode" }), Sort::Chat),
        (json!({ "source": "cli" }), Sort::Chat),
        (json!({ "source": { "custom": "atlas" } }), Sort::Chat),
        (json!({ "source": null }), Sort::Chat),
        (json!({}), Sort::Chat),
        (json!({ "source": spawn }), subagent()),
        (
            json!({ "source": "vscode", "thread_source": "subagent", "parent_thread_id": "lead" }),
            subagent(),
        ),
        (
            json!({ "source": { "subagent": { "other": "guardian" } }, "parent_thread_id": "lead" }),
            reviewer(),
        ),
        (
            json!({ "source": "vscode", "thread_source": "guardian_review", "parent_thread_id": "lead" }),
            reviewer(),
        ),
        // Without the thread that it reviews, it is still nobody's agent
        (
            json!({ "source": { "subagent": { "other": "guardian" } } }),
            Sort::Internal,
        ),
        (
            json!({ "source": { "subagent": "review" }, "parent_thread_id": "lead" }),
            Sort::Internal,
        ),
        (
            json!({ "source": { "internal": "memory_consolidation" } }),
            Sort::Internal,
        ),
    ];
    for (mut about, expected) in cases {
        about["id"] = json!("one");
        let told = about.to_string();
        let mut thread = Written::new(about);
        assert_eq!(thread.begin(10, "t1").sort, expected, "{told}");
    }
}

#[test]
fn the_title_is_the_first_line_of_what_the_person_wrote() {
    let titled = |text: &str| at_first(text).title;
    assert_eq!(
        titled("\n  Mend the lamp \nIt is dark").unwrap(),
        "Mend the lamp"
    );
    assert_eq!(titled(" \n "), None);
    assert_eq!(titled(&"\u{e9}".repeat(300)).unwrap(), "\u{e9}".repeat(200));
    let with_files = "# Files mentioned by the user:\n\n## My request for Codex:\nMend the lamp\n";
    assert_eq!(titled(with_files).unwrap(), "Mend the lamp");

    let mut chat = Written::new(chat());
    chat.begin(10, "t1");
    // A picture alone has no title
    let picture = json!([{ "type": "image", "image_url": "data:" }]);
    let now = chat.item(20, json!({ "type": "UserMessage", "content": picture }));
    assert_eq!(now.title, None);
    assert!(now.turns[0].started_by_a_person);
    chat.person_writes(30, "Mend this");
    let now = chat.person_writes(40, "And this");
    assert_eq!(now.title.unwrap(), "Mend this");
}

fn at_first(text: &str) -> Thread {
    let mut chat = Written::new(chat());
    chat.begin(10, "t1");
    chat.person_writes(20, text)
}

#[test]
fn a_thread_that_an_older_codex_began_goes_on_in_its_old_form() {
    let mut chat = Written::new(chat());
    chat.add(
        10,
        "event_msg",
        json!({ "type": "turn_started", "turn_id": "t1" }),
    );
    let message = json!({ "type": "user_message", "message": "Mend the lamp" });
    let now = chat.add(20, "event_msg", message);
    assert_eq!(now.title.as_deref(), Some("Mend the lamp"));
    assert!(now.turns[0].started_by_a_person);
    let asks = json!({
        "type": "agent_message", "message": "Which?", "delivery": "async", "questions": [{}],
    });
    assert_eq!(chat.add(30, "event_msg", asks).questions.len(), 1);
    let now = chat.add(
        40,
        "event_msg",
        json!({ "type": "turn_complete", "turn_id": "t1" }),
    );
    assert!(now.open_turn().is_none());
    assert_eq!(now.questions.len(), 1);
    let answer = json!({ "type": "user_message", "message": "The left one" });
    assert!(chat.add(50, "event_msg", answer).questions.is_empty());
}

#[test]
fn a_field_of_another_form_spoils_nothing_else() {
    let mut chat = at_work();
    let odd = json!({ "model": { "name": "x" }, "effort": 3, "cwd": ["/x"], "error": [1, { "a": -2.5 }] });
    let now = chat.add(30, "turn_context", odd);
    assert_eq!(now.folder.as_deref(), Some("/work"));
    assert_eq!((now.model, now.effort), (None, None));
    let odd = json!({ "type": "item_completed", "item": [], "questions": 1, "turn_id": true });
    chat.add(40, "event_msg", odd);
    assert!(chat.end(50, "t1").open_turn().is_none());
}

const ASKS: &str = "text(await tools.permissions__request_permissions({ permissions: {} }))";

impl Written {
    /// The model runs this script.
    fn script(&mut self, ms: i64, call: &str, script: &str) -> Thread {
        let call =
            json!({ "type": "custom_tool_call", "name": "exec", "call_id": call, "input": script });
        self.add(ms, "response_item", call)
    }

    /// The model waits for a script, with these arguments.
    fn wait(&mut self, ms: i64, call: &str, arguments: Value) -> Thread {
        let arguments = arguments.to_string();
        let call = json!({ "type": "function_call", "name": "wait", "call_id": call, "arguments": arguments });
        self.add(ms, "response_item", call)
    }

    /// The output of an `exec` or a `wait`, in the form that Codex writes.
    fn status(&mut self, ms: i64, call: &str, status: &str) -> Thread {
        let output = json!([
            { "type": "input_text", "text": format!("{status}\nWall time 30.0 seconds\nOutput:\n") },
            { "type": "input_text", "text": "Script running with cell ID 99" },
        ]);
        let output =
            json!({ "type": "custom_tool_call_output", "call_id": call, "output": output });
        self.add(ms, "response_item", output)
    }

    fn policy(&mut self, ms: i64, policy: Value) -> Thread {
        let context = json!({ "turn_id": "t1", "approval_policy": policy });
        self.add(ms, "turn_context", context)
    }
}

/// When each open call for more access was made, in milliseconds.
fn access(thread: &Thread) -> Vec<i64> {
    let calls = thread.asking.iter();
    calls
        .filter(|call| call.what == Asks::Access)
        .map(|call| call.asked_at.duration_since(at(0)).as_millis())
        .map(|ms| ms.try_into().unwrap())
        .collect()
}

#[test]
fn a_call_for_more_access_is_open_until_its_first_output() {
    let mut chat = at_work();
    assert_eq!(access(&chat.script(1000, "a", ASKS)), [1000]);
    // Another call beside it says nothing about it
    assert_eq!(access(&chat.script(1001, "b", "text(1)")), [1000]);
    let output = |call: &str| json!({ "type": "custom_tool_call_output", "call_id": call, "output": "Script completed" });
    assert_eq!(
        access(&chat.add(1100, "response_item", output("b"))),
        [1000]
    );
    assert_eq!(access(&chat.script(2000, "c", ASKS)), [1000, 2000]);
    assert_eq!(
        access(&chat.add(9000, "response_item", output("a"))),
        [2000]
    );
    // Only a script asks, and not what another tool was given
    let patch =
        json!({ "type": "custom_tool_call", "name": "apply_patch", "call_id": "d", "input": ASKS });
    assert_eq!(access(&chat.add(9100, "response_item", patch)), [2000]);
}

#[test]
fn a_call_for_more_access_ends_with_its_turn_however_that_ends() {
    let kinds = ["task_complete", "turn_aborted", "task_started"];
    for kind in kinds {
        let mut chat = at_work();
        assert_eq!(access(&chat.script(1000, "a", ASKS)), [1000]);
        let turn = if kind == "task_started" { "t2" } else { "t1" };
        let end = json!({ "type": kind, "turn_id": turn });
        assert!(access(&chat.add(2000, "event_msg", end)).is_empty());
    }
    let mut chat = at_work();
    chat.script(1000, "a", ASKS);
    let end = failed("t1", json!("other"));
    assert!(access(&chat.add(2000, "event_msg", end)).is_empty());
}

#[test]
fn a_model_without_scripts_calls_for_more_access_by_itself() {
    for (namespace, name, asks) in [
        (json!("permissions"), "request_permissions", true),
        (json!("permissions"), "another", false),
        (json!("mcp__theirs"), "request_permissions", false),
        (Value::Null, "request_permissions", false),
    ] {
        let mut chat = at_work();
        let call = json!({ "type": "function_call", "namespace": namespace, "name": name, "call_id": "a", "arguments": "{}" });
        let thread = chat.add(1000, "response_item", call);
        assert_eq!(!access(&thread).is_empty(), asks, "{name}");
        let output = json!({ "type": "function_call_output", "call_id": "a" });
        assert!(access(&chat.add(2000, "response_item", output)).is_empty());
    }
}

#[test]
fn the_policy_of_its_own_turn_says_whether_more_access_is_asked_for() {
    let granular = |asks: Value| json!({ "granular": { "sandbox_approval": false, "request_permissions": asks } });
    for (policy, asks) in [
        (json!("never"), false),
        (granular(json!(false)), false),
        (granular(json!(true)), true),
        (json!("on-request"), true),
        (json!("untrusted"), true),
        // What is not known counts as one that asks
        (json!("tomorrow"), true),
        (json!({ "granular": 1 }), true),
        (Value::Null, true),
    ] {
        let mut chat = at_work();
        chat.policy(30, policy.clone());
        let thread = chat.script(1000, "a", ASKS);
        assert_eq!(!access(&thread).is_empty(), asks, "{policy}");
    }
    // The next turn has its own
    let mut chat = at_work();
    chat.policy(30, json!("never"));
    chat.begin(2000, "t2");
    assert_eq!(access(&chat.script(3000, "b", ASKS)), [3000]);
    chat.policy(3100, json!("never"));
    assert!(access(&chat.begin(4000, "t3")).is_empty());
    chat.policy(4010, json!("on-request"));
    assert_eq!(access(&chat.script(5000, "c", ASKS)), [5000]);
}

#[test]
fn a_call_for_more_access_that_a_subagent_copied_is_not_its_own() {
    let mut subagent = Written::new(json!({
        "id": "lamp", "session_id": "lead", "thread_source": "subagent", "subagent_history_start_ordinal": 3,
        "source": { "subagent": { "thread_spawn": { "parent_thread_id": "lead" } } },
    }));
    subagent.begin(10, "t1");
    assert!(access(&subagent.script(20, "a", ASKS)).is_empty());
    subagent.begin(30, "t2");
    assert_eq!(access(&subagent.script(40, "b", ASKS)), [40]);
}

#[test]
fn a_question_inside_the_turn_is_open_until_its_output() {
    let script = "text(await tools.message_user__request_user_input({ questions: [] }))";
    let asks = |thread: &Thread| -> Vec<Asks> {
        let calls = thread.asking.iter();
        calls.map(|call| call.what).collect()
    };
    let mut chat = at_work();
    // No policy keeps Codex from asking this
    chat.policy(30, json!("never"));
    assert_eq!(asks(&chat.script(1000, "a", script)), [Asks::Question]);
    // What a person writes meanwhile is no answer to it
    let thread = chat.person_writes(1500, "Go on");
    assert_eq!(asks(&thread), [Asks::Question]);
    let output = json!({ "type": "custom_tool_call_output", "call_id": "a" });
    assert!(asks(&chat.add(2000, "response_item", output)).is_empty());

    let mut chat = at_work();
    let call = json!({ "type": "function_call", "namespace": "message_user", "name": "request_user_input", "call_id": "b" });
    let thread = chat.add(1000, "response_item", call);
    assert_eq!(asks(&thread), [Asks::Question]);
    assert!(asks(&chat.end(2000, "t1")).is_empty());

    // One script can ask for both
    let mut chat = at_work();
    let thread = chat.script(1000, "c", &format!("{script}; {ASKS}"));
    assert_eq!(asks(&thread), [Asks::Access, Asks::Question]);
}

const RUNS: &str = "Script running with cell ID 7";

/// How long each open call has to be open before it is sure, in milliseconds.
fn sure_after(thread: &Thread) -> Vec<i128> {
    let calls = thread.asking.iter();
    calls.map(|call| call.sure_after.as_millis()).collect()
}

#[test]
fn a_script_that_goes_on_asks_while_the_model_waits_for_it() {
    let mut chat = at_work();
    let twice = "const p = tools.permissions__request_permissions; await p({}); await p({})";
    assert_eq!(access(&chat.script(1000, "a", twice)), [1000]);
    // The first answer came late, and nobody waits yet
    assert!(access(&chat.status(41_000, "a", RUNS)).is_empty());
    let cell = json!({ "cell_id": "7", "yield_time_ms": 30_000 });
    let thread = chat.wait(43_000, "b", cell.clone());
    assert_eq!(access(&thread), [43_000]);
    // This script can do nothing else than ask or end
    assert_eq!(sure_after(&thread), [0]);
    // It goes on in the same way
    assert!(access(&chat.status(80_000, "b", RUNS)).is_empty());
    assert_eq!(access(&chat.wait(82_000, "c", cell)), [82_000]);
    assert!(access(&chat.status(90_000, "c", "Script completed")).is_empty());
}

#[test]
fn a_script_that_does_more_asks_once_the_wait_outlasts_its_own_time() {
    let ask = "await tools.permissions__request_permissions({})";
    let question = "await tools.message_user__request_user_input({})";
    for (asks, what) in [(ask, Asks::Access), (question, Asks::Question)] {
        for (time, sure) in [
            // From ten seconds up, Codex gives it one more
            (Value::Null, 11_000),
            (json!(10_000), 11_000),
            (json!(30_000), 31_000),
            (json!(9999), 9999),
            (json!(0), 0),
            (json!(u64::MAX), 86_401_000),
            // As Codex, which takes no such call at all
            (json!("soon"), 11_000),
        ] {
            let mut chat = at_work();
            let script = format!("{asks}; await tools.exec_command({{ cmd: 'make' }}); {asks}");
            chat.script(1000, "a", &script);
            chat.status(41_000, "a", RUNS);
            let wait = json!({ "cell_id": "7", "yield_time_ms": time });
            let thread = chat.wait(43_000, "b", wait);
            let [asking] = thread.asking.as_slice() else {
                panic!("{:?}", thread.asking)
            };
            assert_eq!(asking.what, what);
            assert_eq!(asking.asked_at, at(43_000));
            assert_eq!(asking.sure_after.as_millis(), sure, "{time}");
        }
    }
}

#[test]
fn a_wait_for_another_script_asks_nothing() {
    let cell = json!({ "cell_id": "7" });
    let mut chat = at_work();
    // The other script says in its own words what Codex says
    chat.script(1000, "a", ASKS);
    chat.status(2000, "a", "Script completed");
    assert!(access(&chat.wait(3000, "b", json!({ "cell_id": "99" }))).is_empty());
    chat.script(4000, "c", "await tools.exec_command({ cmd: 'make' })");
    chat.status(34_000, "c", RUNS);
    assert!(access(&chat.wait(35_000, "d", cell.clone())).is_empty());

    // Codex counts anew when the chat is opened again
    let mut chat = at_work();
    chat.script(1000, "a", ASKS);
    chat.status(41_000, "a", RUNS);
    chat.script(50_000, "b", "await tools.exec_command({ cmd: 'make' })");
    chat.status(80_000, "b", RUNS);
    assert!(access(&chat.wait(81_000, "c", cell.clone())).is_empty());

    // Codex answers by itself for this one
    let mut chat = at_work();
    chat.policy(30, json!("never"));
    chat.script(1000, "a", ASKS);
    chat.status(41_000, "a", RUNS);
    assert!(access(&chat.wait(42_000, "b", cell.clone())).is_empty());

    // Another tool can have the same name
    let mut chat = at_work();
    chat.script(1000, "a", ASKS);
    chat.status(41_000, "a", RUNS);
    let theirs = json!({ "type": "function_call", "namespace": "mcp__theirs", "name": "wait", "call_id": "b", "arguments": cell.to_string() });
    assert!(access(&chat.add(42_000, "response_item", theirs)).is_empty());
}

#[test]
fn a_script_goes_on_when_its_turn_is_over() {
    let mut chat = at_work();
    chat.script(1000, "a", ASKS);
    chat.status(41_000, "a", RUNS);
    chat.end(42_000, "t1");
    chat.begin(50_000, "t2");
    let thread = chat.wait(51_000, "b", json!({ "cell_id": "7" }));
    assert_eq!(access(&thread), [51_000]);
}
