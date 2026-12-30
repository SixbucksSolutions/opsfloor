//! Runs one throwaway chat and writes down each change of its files: `record <chat> <folder for the raw recording>`.
//!
//! The raw recording holds private data, so that folder MUST be outside the repository. The recorder reads the files of its
//! own chat alone. It finds them by the ID that it gives the chat, and by the number of the program that it starts.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "A command talks to the one who runs it"
)]
#![expect(
    clippy::indexing_slicing,
    reason = "A JSON value gives null for a field that is not there, and the one slice ends at a line end that was found"
)]

use opsfloor_recordings::in_repository;
use opsfloor_recordings::schema::project_folder;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead as _, BufReader, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, thread};

type Outcome<T> = Result<T, Box<dyn Error>>;

/// What the recorder does next.
enum Step {
    Wait(u64),
    /// Notes what `claude agents --json` says about this chat.
    List,
    Prompt(&'static str),
    /// Waits until Claude asks for permission, or for an answer.
    UntilAsked,
    /// Says yes, or picks the first answer.
    Reply,
    /// Waits for the end of the answer.
    UntilAnswered,
    /// Waits until no background task runs any more, and for the end of the answer that follows.
    UntilTasksDone,
    /// Waits until this many shell commands and subagents were started.
    UntilTasks(usize),
    Model(&'static str),
    Effort(&'static str),
    Title,
    Rename(&'static str),
    /// Clears the chat. The program goes on with a new one.
    Clear,
    Close,
    Kill,
}

fn steps(chat: &str) -> Option<Vec<Step>> {
    use Step::{
        Clear, Close, Effort, Kill, List, Model, Prompt, Rename, Reply, Title, UntilAnswered,
        UntilAsked, UntilTasks, UntilTasksDone, Wait,
    };
    Some(match chat {
        "alone" => vec![
            Wait(1000),
            List,
            Prompt(
                "Use the Bash tool to run exactly this command: touch made.txt . Then reply Done.",
            ),
            UntilAsked,
            List,
            Wait(1500),
            Reply,
            UntilAnswered,
            Wait(1000),
            List,
            Model("haiku"),
            Effort("high"),
            Title,
            Wait(500),
            Rename("Tea or coffee"),
            Wait(500),
            Prompt(
                "Use the AskUserQuestion tool to ask me whether I like tea or coffee. Then reply Done.",
            ),
            UntilAsked,
            List,
            Wait(1500),
            Reply,
            UntilAnswered,
            Wait(1000),
            Close,
        ],
        "subagents" => vec![
            Wait(500),
            Prompt(
                "Make these three tool calls at once, in one message. \
                 First: the Agent tool, subagent_type general-purpose, model haiku, run_in_background false, with the task: \
                 run the Bash command sleep 5, then reply Done. \
                 Second: the Agent tool, subagent_type general-purpose, model sonnet, run_in_background true, with the task: \
                 use the Agent tool once, with subagent_type general-purpose, model haiku and run_in_background false, and give \
                 it the task to run the Bash command sleep 4 and reply Done. Then reply Done yourself. \
                 Third: the Bash tool with run_in_background true and the command sleep 20. \
                 When the first one is done, reply Done, and do not wait for the others.",
            ),
            UntilAnswered,
            List,
            UntilTasksDone,
            Wait(1000),
            Close,
        ],
        "ended" => vec![
            Wait(500),
            Prompt(if cfg!(windows) {
                "Run the command sleep 3 with the Bash tool. When it is done, run the command Start-Sleep 3 with the PowerShell \
                 tool. Then reply Done."
            } else {
                "Run the command sleep 3 with the Bash tool. When it is done, run it once more with the Bash tool. Then reply Done."
            }),
            UntilAnswered,
            Wait(1500),
            Close,
        ],
        "killed" => vec![
            Wait(500),
            Prompt(
                "Make these two tool calls at once, in one message. \
                 First: the Agent tool, subagent_type general-purpose, model haiku, run_in_background true, with the task: \
                 run the Bash command sleep 40, then reply Done. \
                 Second: the Bash tool with run_in_background false and the command sleep 41.",
            ),
            UntilTasks(3),
            Wait(2000),
            Kill,
            Wait(2000),
            List,
            Wait(1000),
        ],
        "cleared" => vec![
            Wait(500),
            // The other chat works in the same folder, so its file is recorded too. It runs on while this one is cleared
            Prompt(
                "Use the Bash tool with run_in_background true to run exactly this command: \
                 claude -p 'Run the command sleep 20 with the Bash tool, in the foreground. Then reply Done.' \
                 --model haiku --setting-sources project --strict-mcp-config --allowedTools Bash . Then reply Done. \
                 When you are told that it has ended, reply Done too, and use no tool.",
            ),
            UntilAsked,
            Reply,
            UntilAnswered,
            Wait(4000),
            Clear,
            UntilAnswered,
            Wait(500),
            Prompt("Reply with the word Done."),
            UntilAnswered,
            Clear,
            UntilAnswered,
            Wait(500),
            // Now the one that starts another chat was cleared before that
            Prompt(
                "Use the Bash tool with run_in_background true to run exactly this command: \
                 claude -p 'Run the command sleep 5 with the Bash tool, in the foreground. Then reply Done.' \
                 --model haiku --setting-sources project --strict-mcp-config --allowedTools Bash . Then reply Done. \
                 When you are told that it has ended, reply Done too, and use no tool.",
            ),
            UntilAsked,
            Reply,
            UntilAnswered,
            Wait(4000),
            Close,
        ],
        _ => return None,
    })
}

/// Writes events down, in the order in which they come.
#[derive(Clone)]
struct Log {
    began: Instant,
    file: Arc<Mutex<File>>,
}

impl Log {
    fn add(&self, mut event: Value) {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        event["ms"] = json!(u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX));
        if let Err(why) = writeln!(file, "{event}") {
            eprintln!("Cannot write the recording: {why}");
        }
    }
}

/// Looks at the chat's files, and notes what is new.
struct Watcher {
    claude: PathBuf,
    status: PathBuf,
    project: PathBuf,
    seen: BTreeMap<PathBuf, Vec<u8>>,
    log: Log,
}

impl Watcher {
    fn look(&mut self) {
        let mut files = vec![self.status.clone()];
        collect(&self.project, &mut files);
        let gone: Vec<PathBuf> = self
            .seen
            .keys()
            .filter(|file| !file.exists())
            .cloned()
            .collect();
        for file in gone {
            self.seen.remove(&file);
            self.log
                .add(json!({"event": "remove", "file": self.name(&file)}));
        }
        for file in files {
            let is_chat = file.extension().is_some_and(|end| end == "jsonl");
            let now = match fs::read(&file) {
                Ok(now) => now,
                Err(why) if is_chat || why.kind() == ErrorKind::NotFound => continue,
                Err(_locked) => Vec::new(),
            };
            if self.seen.get(&file) == Some(&now) {
                continue;
            }
            let before = self.seen.get(&file).map_or(&[][..], Vec::as_slice);
            let name = self.name(&file);
            if is_chat {
                // Only whole lines count, and the rest is read the next time
                let whole = now
                    .iter()
                    .rposition(|byte| *byte == b'\n')
                    .map_or(0, |at| at + 1);
                let Some(new) = now[..whole].strip_prefix(before) else {
                    eprintln!("A chat's file was written anew, which the recorder cannot show");
                    continue;
                };
                for line in new
                    .split(|byte| *byte == b'\n')
                    .filter(|line| !line.is_empty())
                {
                    match serde_json::from_slice::<Value>(line) {
                        Ok(line) => self
                            .log
                            .add(json!({"event": "append", "file": name, "line": line})),
                        Err(_) => eprintln!("A line of a chat's file is no JSON"),
                    }
                }
                self.seen.insert(file, now[..whole].to_vec());
            } else {
                // A reader of these files meets such a moment too, so the recording has to show it
                self.log.add(match serde_json::from_slice::<Value>(&now) {
                    Ok(json) => json!({"event": "write", "file": name, "json": json}),
                    Err(_broken) => json!({"event": "unreadable", "file": name}),
                });
                self.seen.insert(file, now);
            }
        }
    }

    fn name(&self, file: &Path) -> String {
        let inside = file.strip_prefix(&self.claude).unwrap_or(file);
        inside.to_string_lossy().replace('\\', "/")
    }
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// The program that runs the chat, and what is known about it.
struct Chat {
    id: String,
    child: Child,
    input: Option<ChildStdin>,
    output: Receiver<Value>,
    asked: Option<Value>,
    started: usize,
    running: usize,
    answers: usize,
    requests: usize,
    log: Log,
}

/// A `claude` that does not think that it runs inside the chat that started the recorder, and that loads no settings, no
/// instructions and no servers of the user.
fn claude() -> Command {
    let mut command = Command::new("claude");
    for (name, _) in env::vars_os() {
        let upper = name.to_string_lossy().to_uppercase();
        if upper.starts_with("CLAUDE") || upper.starts_with("ANTHROPIC") {
            command.env_remove(name);
        }
    }
    command
}

impl Chat {
    fn send(&mut self, message: &Value) -> Outcome<()> {
        let input = self.input.as_mut().ok_or("The chat is closed")?;
        writeln!(input, "{message}")?;
        input.flush()?;
        Ok(())
    }

    fn request(&mut self, request: &Value) -> Outcome<()> {
        self.requests += 1;
        let id = format!("request-{}", self.requests);
        self.send(&json!({"type": "control_request", "request_id": id, "request": request}))
    }

    fn note(&self, step: &str) {
        self.log.add(json!({"event": "step", "step": step}));
    }

    /// Reads what the program says until something is true, for at most 90 seconds.
    fn until(&mut self, reached: impl Fn(&Self) -> bool) -> Outcome<()> {
        let end = Instant::now() + Duration::from_secs(90);
        while !reached(self) {
            let left = end.saturating_duration_since(Instant::now());
            let message = self
                .output
                .recv_timeout(left)
                .map_err(|why| format!("Claude did not get to the next step in time: {why}"))?;
            let kind = |key: &str| message.get(key).and_then(Value::as_str).unwrap_or_default();
            match (kind("type"), kind("subtype")) {
                ("control_request", _) => self.asked = Some(message),
                ("result", _) => self.answers += 1,
                ("system", "task_started") => {
                    self.started += 1;
                    self.running += 1;
                }
                ("system", "task_notification") => self.running = self.running.saturating_sub(1),
                _ => {}
            }
        }
        Ok(())
    }

    fn reply(&mut self) -> Outcome<()> {
        let asked = self.asked.take().ok_or("Claude did not ask for anything")?;
        let mut input = asked["request"]["input"].clone();
        let mut step = "allow";
        if let Some(questions) = input["questions"].as_array() {
            step = "answer";
            let answers: serde_json::Map<String, Value> = questions
                .iter()
                .filter_map(|question| {
                    Some((
                        question["question"].as_str()?.to_owned(),
                        question["options"][0]["label"].clone(),
                    ))
                })
                .collect();
            input["answers"] = Value::Object(answers);
        }
        self.note(step);
        self.send(&json!({"type": "control_response", "response": {
            "subtype": "success",
            "request_id": asked["request_id"],
            "response": {"behavior": "allow", "updatedInput": input},
        }}))
    }

    /// Asks in the background, since the answer takes about 0.3 seconds. Other chats are dropped before anything is kept.
    fn list(&self) -> thread::JoinHandle<()> {
        let (id, log) = (self.id.clone(), self.log.clone());
        thread::spawn(move || {
            let printed = claude()
                .args(["agents", "--json"])
                .stdin(Stdio::null())
                .output();
            let Ok(Ok(Value::Array(mut all))) =
                printed.map(|printed| serde_json::from_slice(&printed.stdout))
            else {
                eprintln!("Cannot read the list of agents");
                return;
            };
            all.retain(|one| one["sessionId"] == json!(id));
            log.add(json!({"event": "list", "sessions": all}));
        })
    }

    fn run(&mut self, step: &Step) -> Outcome<Option<thread::JoinHandle<()>>> {
        match step {
            Step::Wait(ms) => thread::sleep(Duration::from_millis(*ms)),
            Step::List => return Ok(Some(self.list())),
            Step::Prompt(text) => {
                self.answers = 0;
                self.note("prompt");
                self.send(
                    &json!({"type": "user", "message": {"role": "user", "content": text},
                    "parent_tool_use_id": null, "session_id": ""}),
                )?;
            }
            Step::UntilAsked => self.until(|chat| chat.asked.is_some())?,
            Step::Reply => self.reply()?,
            Step::UntilAnswered => self.until(|chat| chat.answers > 0)?,
            Step::UntilTasksDone => {
                self.until(|chat| chat.running == 0)?;
                self.answers = 0;
                self.until(|chat| chat.answers > 0)?;
            }
            Step::UntilTasks(count) => self.until(|chat| chat.started >= *count)?,
            Step::Model(model) => {
                self.note("model");
                self.request(&json!({"subtype": "set_model", "model": model}))?;
            }
            Step::Effort(effort) => {
                self.note("effort");
                self.request(
                    &json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": effort}}),
                )?;
            }
            Step::Title => {
                self.note("title");
                self.request(&json!({"subtype": "generate_session_title", "description": "Which drink I like", "persist": true}))?;
            }
            Step::Rename(title) => {
                self.note("rename");
                self.request(&json!({"subtype": "rename_session", "title": title}))?;
            }
            Step::Clear => {
                self.answers = 0;
                self.note("clear");
                self.send(
                    &json!({"type": "user", "message": {"role": "user", "content": "/clear"},
                    "parent_tool_use_id": null, "session_id": ""}),
                )?;
            }
            Step::Close => {
                self.note("close");
                self.input = None;
                self.child.wait()?;
                self.log.add(json!({"event": "exit", "how": "closed"}));
            }
            Step::Kill => {
                self.note("kill");
                // The program that we started, by its handle, and no other
                self.child.kill()?;
                self.child.wait()?;
                self.log.add(json!({"event": "exit", "how": "killed"}));
            }
        }
        Ok(None)
    }
}

/// A random UUID, from the hasher that the standard library seeds at random.
fn new_id() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    let random = || RandomState::new().hash_one(Instant::now());
    let (first, second) = (random(), random());
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        first >> 32,
        (first >> 16) & 0xffff,
        first & 0xfff,
        second >> 52,
        second & 0xffff_ffff_ffff,
    )
}

fn record(name: &str, raw: &Path) -> Outcome<()> {
    let steps = steps(name).ok_or("There is no chat of that name")?;
    let id = new_id();
    let work = env::temp_dir().join(format!("opsfloor-{id}")).join(name);
    fs::create_dir_all(raw)?;
    if in_repository(raw)? {
        return Err(
            "The folder for the raw recording lies in a Git repository, and must not".into(),
        );
    }
    fs::create_dir_all(&work)?;
    let mut file = File::create(raw.join(format!("{name}.jsonl")))?;
    writeln!(file, "{}", json!({"folder": work, "id": id}))?;

    let log = Log {
        began: Instant::now(),
        file: Arc::new(Mutex::new(file)),
    };
    let mut child = claude()
        .args([
            "-p",
            "--verbose",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ])
        .args([
            "--permission-prompt-tool",
            "stdio",
            "--setting-sources",
            "project",
            "--strict-mcp-config",
        ])
        .args(["--model", "sonnet", "--effort", "low", "--session-id", &id])
        .current_dir(&work)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    log.add(json!({"event": "start", "pid": child.id()}));

    let home = env::home_dir().ok_or("There is no home folder")?;
    let claude_folder = home.join(".claude");
    let mut watcher = Watcher {
        status: claude_folder
            .join("sessions")
            .join(format!("{}.json", child.id())),
        project: claude_folder
            .join("projects")
            .join(project_folder(&work.to_string_lossy())),
        claude: claude_folder,
        seen: BTreeMap::new(),
        log: log.clone(),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let watching = thread::spawn(move || {
        while !stopped.load(Ordering::Relaxed) {
            watcher.look();
            thread::sleep(Duration::from_millis(5));
        }
        watcher.look();
    });

    let (send, output) = channel();
    let said = BufReader::new(child.stdout.take().ok_or("Claude has no output")?);
    thread::spawn(move || {
        for message in said
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
        {
            if send.send(message).is_err() {
                break;
            }
        }
    });
    let mut chat = Chat {
        id,
        input: child.stdin.take(),
        child,
        output,
        asked: None,
        started: 0,
        running: 0,
        answers: 0,
        requests: 0,
        log,
    };
    chat.request(&json!({"subtype": "initialize"}))?;
    let mut lists = Vec::new();
    let mut failed = None;
    for step in &steps {
        match chat.run(step) {
            Ok(list) => lists.extend(list),
            Err(why) => {
                failed = Some(why);
                chat.child.kill()?;
                break;
            }
        }
    }
    for list in lists {
        list.join()
            .map_err(|_panic| "The list of agents was not read")?;
    }
    thread::sleep(Duration::from_millis(500));
    stop.store(true, Ordering::Relaxed);
    watching.join().map_err(|_panic| "The watcher stopped")?;
    failed.map_or(Ok(()), Err)
}

fn main() -> Outcome<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [name, raw] = arguments.as_slice() else {
        return Err(
            "Usage: record <alone|subagents|ended|killed|cleared> <folder for the raw recording>"
                .into(),
        );
    };
    record(name, Path::new(raw))?;
    println!("Recorded {name}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_file_that_does_not_parse_is_recorded() {
        let root = env::temp_dir().join(format!("opsfloor-watcher-{}", new_id()));
        fs::create_dir_all(root.join("sessions")).unwrap();
        let status = root.join("sessions").join("12.json");
        let written = root.join("log.jsonl");
        let mut watcher = Watcher {
            claude: root.clone(),
            status: status.clone(),
            project: root.join("projects"),
            seen: BTreeMap::new(),
            log: Log {
                began: Instant::now(),
                file: Arc::new(Mutex::new(File::create(&written).unwrap())),
            },
        };
        // Empty, half written, the same again, whole, and half written once more
        for text in ["", "{\"pid\":", "{\"pid\":", "{\"pid\":12}", "{"] {
            fs::write(&status, text).unwrap();
            watcher.look();
        }
        let events: Vec<Value> = fs::read_to_string(&written)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let kinds: Vec<&str> = events
            .iter()
            .filter_map(|event| event["event"].as_str())
            .collect();
        assert_eq!(kinds, ["unreadable", "unreadable", "write", "unreadable"]);
        fs::remove_dir_all(root).unwrap();
    }
}
