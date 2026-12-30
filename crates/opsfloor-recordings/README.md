# opsfloor-recordings

RFC 2119 keywords; the capitals are load-bearing.

What Claude Code and Codex write while a chat runs, recorded so that it can be tested against with neither of them at hand. [Codex](#codex) has the second half
of this file.

## Claude Code

What it writes under `~/.claude`. Five throwaway
chats, each once on Windows and once on Linux, and a few lines of real ones. All of it was **tried** on 2026-12-29 with Claude Code 2.1.358, unless a line
says otherwise. The files are not documented, so a new version can change them.

### In short

- **Who runs, and what it does right now:** `sessions/<pid>.json`, one small file for each running session.
- **Model, effort and shell commands:** only in the chat's own file, a line at a time.
- **Subagents:** a small file for each one, beside the chat. It is there 0.35 to 1.7 s **before** the chat's own file says anything.
- **Who started a chat:** in the chat's own file, usually in its first or second line.
- **A killed chat cleans up nothing.** Its status stays `busy`, its subagents never finish, and its commands run on.

### The fields

Files are named from `~/.claude`. "The chat's file" is `projects/<folder>/<session>.jsonl`, and "the subagent's note" is
`projects/<folder>/<session>/subagents/agent-<id>.meta.json`. In `<folder>`, each character of the path but letters and digits is a `-`.

| Field | Where | When it appears | Does it change? | Shown by |
|---|---|---|---|---|
| **Session** | `sessions/<pid>.json`: `sessionId`, `pid` | 0.1 s after the start on Linux, 0.3 to 0.5 s on Windows | No. The file goes when the chat is closed | All |
| **Status** | Same file: `status`, `waitingFor` | With the file, or 0.02 s later | At once: `idle`, `busy`, `waiting` | `alone` |
| **Project** | **Not recorded.** Only the folder is | | | All |
| **Folder** | `cwd` in the status file, and on each line of the chat's file | With the file | Not in these chats. None moved | All |
| **Title** | `name` in the status file. `nameSource` says whose: `derived` from the folder, `auto` by a model, `user` by a person | With the file, as `derived` | Yes, at once | `alone` |
| **Title, a second place** | The chat's file, lines `ai-title` and `custom-title`. The `custom-title` won over the older `ai-title` | When it is made. A `derived` one is never there | Yes | `alone` |
| **Model** | The chat's file, lines `assistant`: `message.model` | With the first answer, 1.8 to 3.9 s after the start here | Yes, and it shows **only with the next answer** | `alone` |
| **Effort** | Same lines: `effort` | Same | Same | `alone` |
| **Speed** | Same lines: `message.usage.speed` | Same | Same, and only `standard` was seen. See below | **None.** They were made before the cleaner knew it |
| **Subagent** | The subagent's note. Its ID is in the file's name, and its title is `description` | At its start | `finished: true` is added at its end | `subagents` |
| **Its parent** | The folder `<session>` is the session. `parentAgentId` in the note is there only when a subagent started it, with `spawnDepth` 2 or more | With the note | No | `subagents` |
| **Its model** | The note's `model`, as it was asked for: `haiku`. The full name is in the lines of `agent-<id>.jsonl` | The note at once, the lines 0.8 to 1.9 s later | Not in these chats | `subagents` |
| **Its effort** | `effort` in the lines of `agent-<id>.jsonl` | 0.8 to 1.9 s after its start | Not in these chats | `subagents` |
| **Count of shell commands** | **No number is recorded.** It has to be counted, see below | | | `subagents`, `ended` |

### The speed of an answer

- **`message.usage.speed` was `standard` in all 9934 lines of real answers** in the chats of our development host, sessions and subagents alike (looked up on 2026-12-30).
- **One answer stands in up to nine lines,** each with one block of it. All lines of an answer named the same speed.
- **An answer that Claude Code writes itself** has the model `<synthetic>`, and `null` for its speed. We saw one.
- **The result of a subagent holds a `usage` too,** as `toolUseResult.usage` in a line `user`. That speed is the subagent's, and not the session's.
- **Fast mode is not tried.** The API's documentation says that `usage.speed` is `"fast"` or `"standard"`, by the speed at which the request ran (read on 2026-12-30). Claude Code's says that a session in fast mode
  can go on at standard speed, at a rate limit for example. So the setting says less than the answer.
- **To try it** takes one chat with `--model claude-opus-5-5 --settings '{"fastMode": true}'`, which sets it for that program alone. On the Anthropic API, subscription plans included, Opus 5.6 has no fast mode, and no page that we read names Haiku for it. **It is paid from the user's usage
  credits,** so it MUST NOT be run without the user's yes.

### Who started a chat

**Corrected on 2026-12-30:** until then, this file said that no file names the session that started another one. That was wrong. The chat's file has a line
`derived-from`. The first four recordings have none, since a chat that a person or a program outside of Claude Code starts gets no such line. Tried on 2026-12-30 with Claude Code 2.1.358 for `#0056`.

```json
{"type":"derived-from","v":1,"sessionId":"<child>","sessions":[
  {"type":"claude_code_session","id":"<starter>","via":"launch","started":"<child>"},
  {"type":"unknown","id":null,"via":"launch","started":"<child>"}]}
```

| Entry | Means |
|---|---|
| `via: launch`, with `started` | The Claude app started the session `started`, for the session `id`. **The first one is the direct starter.** After it come the starter's earlier selves, and those above it |
| `via: subprocess`, with `started` | The same for a `claude` that an agent ran as a shell command. `id` is the ID that the agent's session had at that moment, also after a `/clear` |
| `type: unknown`, `id: null` | No session of this machine started it: a person, or an agent on another machine |
| `via: clear` | What this chat was before `/clear` |
| `via: compact` | The chat itself, after its memory was made smaller |
| `via: fork` | The chat that this one was copied from with `--fork-session`. **What stands before it was copied from there too,** also a `clear`. `started` tells whose entry it is |

- **The last such line counts.** It comes again when a chat is opened again or made smaller, with the same list or a longer one.
- **When it is there:** it is among the first lines, and comes with the file.
  - In the app on Linux, the file came 0.08 to 0.19 s after the start for the five dev leads of sprint 02, and 0.34 s for a session that was cleared.
  - With `claude -p`, the file comes with the first question, 0.01 s after it. A chat without a question has none.
  - After `/clear` in a running program, it comes with the new file, within 0.02 s of the moment when the status file names the new session. On Linux it came with
    that or just after, and on Windows also before.
  - On Windows, a chat that an agent started with `claude -p` had it 1.1 and 2.8 s after the command was allowed. That is with the start of the shell and of the
    program. For the app on Windows, the time is not measured.
- **After `/clear` in the app,** the new list still says who started the session. It names every earlier self with `launch`, and the last one with `clear` too.
- **After `/clear` outside of the app,** the new list has the last self alone. Who started it is only in the file of the first self.
- **Opened again by another session,** with `--resume`: that one stands in the list too, after the first starter.
- **A chat that a person starts in a terminal has no such line,** until it is cleared.

**Not tried:** a child of the app that is cleared itself, a copy of a chat that the app makes, and `/resume` within a terminal.

### Counting shell commands

A command is a block `tool_use` in a line `assistant`, with the name `Bash` or, on Windows, also `PowerShell`. Commands of a subagent are in the
subagent's own `.jsonl`.

| Kind of command | Runs from | Until |
|---|---|---|
| **In the foreground** | Its `tool_use` | The `tool_result` with the same ID |
| **In the background** (`run_in_background`) | A `tool_result` comes at once, and its line has `toolUseResult.backgroundTaskId` | A line `user` with a `<task-notification>` that names that ID. The time is when Claude is told |

- **A `tool_use` can stand there before the command runs:** in `alone` it is written while Claude waits for permission. `call-started` comes when it runs, but
  only for some commands: not for the `Bash` commands in `ended`, which needed no permission. So its absence says nothing.
- **A subagent looks alike:** its `<task-notification>` names the ID of the subagent.

### What is easy to get wrong

- **`idle` does not mean that nothing runs.** In `subagents`, the session is `idle` for 11.3 s on Windows and 12.2 s on Linux while its command in the background
  still runs. While a subagent runs in the background, it is `busy`.
- **After a kill, the status file stays as it was,** so a reader MUST check that the process still runs. `procStart` tells a process from a later one with
  the same number. Seen by hand, and in no recording: both systems kept the file for 15 seconds with nobody asking.
- **On Windows, `claude agents --json` then removes that file,** as `killed` shows. On Linux it only leaves the chat out of its list. Seen by hand: the file
  was still there a minute later.
  It removes only a file whose process number nobody uses. When another program has the number, the file stays, and only `procStart` gives it away
  (tried on Windows on 2026-12-29, `#0006`).
- **A killed chat's commands run on.** Seen by hand, and in no recording: `sleep` was still there 16 seconds after the kill, on both systems.
- **A status file can be unreadable for a moment,** since it is not documented how it is written. The recorder notes such a moment as `unreadable`. In these
  eight recordings the first version of the recorder passed over one without a word, so they do not show whether there was any.
- **On Windows, the first write of the status file has no `status`.** It comes about 0.02 s later. On Linux it can be missing too: the recordings all
  have it, and in a later run two new chats got theirs 0.57 s after the file (`#0006`, tried on 2026-12-29).
- **The chat's file is late.** Its lines come in bursts: the line that starts a subagent came 0.35 to 1.7 s after the subagent's
  note. For a subagent of a subagent it was 0.1 s on Linux and 0.5 s on Windows, in the file of the one that started it.
- **The subagent's note seems to be replaced, and not written into.** A second file, `.meta.json.tmp.` and eight characters, is there for some milliseconds. The
  recorder looks every 5 ms and saw it more often on Windows.
- **On closing, the status file goes 0.2 to 0.8 s before the program does.**

### Where Windows and Linux differ

| | Windows | Linux |
|---|---|---|
| `procStart` | A moment, in 100 ns since the year 1601 | Clock ticks since the machine started: field 22 of `/proc/<pid>/stat`. Seen by hand, for 3 of 3 sessions |
| `pidDomain` | `win32:` and the computer's name | `linux:` and the computer's name |
| Name of the project's folder | `C--work-alone` | `-work-alone` |
| Tools for commands | `Bash` and `PowerShell` | `Bash` |
| Status file after a kill | Goes with the next `claude agents --json` | Stays |

All else was alike: the files, their fields and the order of the statuses.

### The recordings

| Recording | What happens in it |
|---|---|
| `alone` | Waits for permission, then answers. New model, effort and title. Waits for an answer, then ends |
| `subagents` | One in the foreground, one in the background with a third one under it, and a command in the background |
| `ended` | Two commands one after the other, then a normal end |
| `killed` | Killed while a command and a subagent run |
| `cleared` | Starts another chat with a shell command, and is cleared twice while that one runs on. Then it starts one more. Made on 2026-12-30 |
| `launched` | **No recording of a program,** but the lines `derived-from` of real sessions of the Claude app, in the order of their files. `ms` only counts the lines. Taken on 2026-12-30 |

`cleared` and `launched` of Windows were made on a laptop, and those of Linux on our development host.

**In `launched` on Linux,** chat 1 is OpsFloor's architect, 2 to 4 are the dev leads that it started, 5 and 6 are what it became with each `/clear`, and 7 to 11
are the dev leads that it started after that. **On Windows,** chat 1 is the keeper, 2 is what it became, and 3 and 4 are the dev leads that it started then.

A recording is one event on each line, in the order in which they came. `ms` counts from the start of the program.

| Event | Means |
|---|---|
| `write`, `append`, `remove` | A file was written whole (`json`), got one more line (`line`), or is gone |
| `unreadable` | A file was there, and could not be read or held no whole JSON. A replay writes a broken one |
| `start`, `exit` | The program came and went. `how` is `closed` or `killed` |
| `step` | What the one who drives the chat did, such as `prompt`, `allow` or `kill` |
| `list` | What `claude agents --json` said about this chat |

**What the order means:** the recorder looks at all files about every 5 ms. What it finds in one look has nearly the same `ms`, and its order across files
is the recorder's, not Claude Code's. Within one file the order is real.

`load("linux", "alone")` reads one, and `Event::apply` repeats a change in a folder of your own. The process of a recording does not run, so a test has to
say by itself which one is alive: from `start` until `exit`.

**A replay does not prove that a watcher handles a real rename.** When Claude Code writes a subagent's note, a second file goes at the moment when the note comes, which fits
a rename. A replay writes the second file, removes it, and writes the note anew. So that MUST be tried with a real chat, or with a rename in the test itself.

### Private data

**A recording MUST be cleaned before its first commit, and only by the program.**

- **A closed list says what may stay,** in `src/schema.rs`. Each field that is not in it is dropped, so a real line has more fields than ours. That takes out the
  user's instructions and memories, the system prompt, the account and the organization, which are all in a chat's file.
- **Of the `usage` of an answer, only the speed stays,** and only as `standard`, `fast` or `null`. Any other value stops the cleaner.
- **Titles, IDs, folders and computer names are made up,** and the same one each time within a recording. Texts and commands are `Text removed`.
- **The check knows the same list, and a second layer looks for patterns** such as email addresses, tokens and home folders. It says where it found something, and
  never what. It runs with the tests.
- **Nothing else may lie in this crate.** The check fails on a file, or a folder of recordings, that it does not know. The recorder refuses a folder inside a Git
  repository.
- **What stays real:** the times, the process numbers, the version and the models. Each number has a range. One of up to seven digits can still stand as a
  process number.

To record again, with a folder outside the repository, since the raw recordings are private:

```sh
cargo run --bin record -- alone <raw folder>
cargo run --bin clean -- linux <raw folder>
```

A name behind it cleans that chat alone. The raw file of `launched` is made by hand: a first line `{"folder":"<any>"}`, and then for each line `derived-from`
an event `append` with the file's name.

The recorder reads the files of its own chat alone. The chats load no settings of the user.

**Seen by hand on Linux by the reviewer, and in no recording:**

- A session that the Claude app started has `hostSessionId` in its status file.
- A subagent's note can hold `effort`. When it appears was not seen. When nobody named a model, it holds the full name of the model, and `modelNotNamed: true`.

The cleaner keeps all three fields, for whoever records such a chat.

**Not tried:** a chat in a terminal or in the Claude app, one that is resumed or that moves to another folder, a subagent that is stopped, and macOS. These chats were driven by a program, as the app drives its own, and their `entrypoint` is `sdk-cli`.

## Codex

What Codex writes under `~/.codex` while a chat runs: twenty-five throwaway chats, recorded on Linux. All of it was **tried** on 2026-12-30 with Codex 0.180.0,
unless a line says otherwise. The files are not documented, so a new version can change them. `tests/codex.rs` shows most of what is said here on the recordings.

### In short, for Codex

- **There is no status file.** What a thread does has to be read from its own file, `sessions/<year>/<month>/<day>/rollout-<time>-<thread>.jsonl`.
- **Whether a program has the thread open** is in a lock: `thread-writer-locks/<thread>.lock`.
- **A turn runs from `task_started` to `task_complete` or `turn_aborted`** with the same `turn_id`. A killed turn has neither, ever.
- **No line says that a prompt waits for a person.** What the file has is a call without an output, and two fields that name who answers
  prompts, and that can be out of date.
- **A subagent is a thread with its own file,** and that file can begin with a copy of its parent's history.
- **The name of a thread is in `session_index.jsonl` alone.**

### The fields of Codex

"Kind" is the `type` of a line, and behind the slash the `type` in its `payload`. A finished item has a third one, that of the `item`.

| Field | Where | When it appears | Shown by |
|---|---|---|---|
| **Thread** | `session_meta`: `id`. It is in the file's name too, and in that of the lock | The lock with the start of the thread, the file with the first prompt | All |
| **Folder** | `session_meta`, `turn_context` and `thread_settings_applied`: `cwd` | With the file | All |
| **Name** | `session_index.jsonl`: `thread_name`. The last line with the `id` counts | At once. A thread without a name has no line. **The reviewer's thread gets one too:** `Guardian review` in the raw files, and `Title 1` or `Title 2` in ours | `renamed`, `reviewed` |
| **Model, effort** | `turn_context`: `model`, `effort`. `thread_settings_applied`: `model`, `reasoning_effort` | 1.0 to 3.3 s after the first `task_started`. When they are changed, the settings come at once, and `turn_context` with the next turn | `renamed` |
| **Speed** | `thread_settings_applied`: `service_tier`, `priority` for Fast and `default` for standard | Same | `fast`, `standard`, `renamed` |
| **Who answers a prompt** | `turn_context` and `thread_settings_applied`: `approval_policy` and `approvals_reviewer` | Same | See below |
| **Parent** | `session_meta`: `parent_thread_id`. `thread_source` says what the thread is: `subagent` or `guardian_review` | With the file, which is there within 0.05 s of the start | `subagents`, `reviewed` |
| **A command's end** | `item_completed/CommandExecution`: `status`, `exit_code`, `duration` | When it ends | `allowed` |
| **Who made the chat** | `session_meta`: `source`, `originator` | With the file. Ours say `vscode` and `opsfloor_recorder`, and `exec` and `codex_exec` for `codex exec` | `exec` |

**`ordinal` is the number of a line in its file,** from 0 and without a gap, in all recordings. A test holds that, and that the times run forward.

### Is a prompt waiting for a person?

| `approval_policy` | `approvals_reviewer` | Who answers | Shown by |
|---|---|---|---|
| `untrusted` | `user` | The person | `allowed`, `denied` |
| `untrusted` | `auto_review` | **The person all the same** | `asks-anyway`, `subagent-asks-anyway` |
| `on-request` | `auto_review` | The automatic reviewer. The person is never asked, also when it refuses | `reviewed`, `refused`, `subagent-reviewed` |
| `on-request` | `user` | The person: tried twice by hand, and in no recording. With `codex exec` nobody is there, and the prompt is refused at once | `exec` |
| `never` | `user` | Nobody is asked | `subagents` |

**These two fields are no proof.** In these chats nobody switched the reviewer. Another session of OpsFloor tried that on 2026-12-30, and after a switch
`approvals_reviewer` was wrong in both directions ([what was found](../../docs/existing-tools.md)). The better sign is the reviewer's own thread: in `reviewed`, `refused` and `subagent-reviewed` a
turn of it begins within 0.04 s of the call, and in the chats where the person is asked there is no such thread, also not in `asks-anyway`.

**While a prompt waits, nothing is written** but one `token_count` right after the call. So the file looks the same while a command that needs no permission runs.

**What says that the wait is over** depends on how long it was:

| The person | The first line after it | Shown by |
|---|---|---|
| **Allows it after 70 s** | The call's output, 0.02 s later, **while the command still runs.** Its end comes 20 s later | `allowed` |
| **Allows it after 3 s** | The end of the command, 20 s later. **Until then nothing says that the prompt was answered** | `allowed-soon` |
| **Denies it** | The end of the command with `status: declined`, 0.01 s later, and then the output | `denied` |

We think that the limit is the time after which a call gives back what it has so far. That was 30 s for a call here (read in the raw recording). It is not
measured where between 3 and 70 s it lies.

**What the reviewer does:**

- **It is a thread of its own,** with `thread_source: guardian_review`, and its parent is the thread that waits: the chat, or the subagent in `subagent-reviewed`. Its file and its turn begin within 0.04 s of the call.
- **It keeps that thread** for later reviews of the same chat, with a new turn for each. Its lock is there since the start of the thread that it reviews, before it has a file, and also when it never gets one.
- **The chat's file says when it has decided:** `raw_response_completed` with a field `guardian`. It does not say what was decided.
- **When it allows,** the end of the command and the output follow. **When it refuses, only the output does:** there is no `CommandExecution` at all.
- **A refusal is no prompt to the person.** The agent asks in plain words, and the turn ends as any other.
- **A review that fails does end in a prompt to the person,** when its input gets too large. That was tried twice later on 2026-12-30, and is not among the recordings. The reviewer's `task_complete` then has an `error` that is not null.
- **It can refuse again after the person's yes,** as in `refused`. In one more run, which is not kept, it then allowed the same command.

### Is a question to the person open?

With the newer models, a question does not hold up the turn. The turn ends, the thread is idle, and the question is still open.

- **It can be told without its text:** a call with the name `request_user_input_async`, and right behind it an `AgentMessage` with `delivery: async`, the list
  `questions`, and the `call_id` of that call as its `id`.
- **The output of the call is no answer.** It comes within 0.1 s, and says only that the question was shown.
- **No line that ends a question names it,** and one end leaves no line at all:

| What the person does | What is on file | Shown by |
|---|---|---|
| **Answers** | An item `UserMessage`, with a new turn around it | `question` |
| **Writes about something else** | Exactly the same | `question-ignored` |
| **Answers while the turn still runs** | An item `UserMessage` in the same turn. **No `task_started`** | `question-steered` |
| **Stops the turn that asked** | `turn_aborted`, with the `turn_id` of that turn | `question-stopped` |
| **Closes the program** | **Nothing.** The lock is free. When the chat is opened again, there is still no line | `question-closed` |

The messages were sent through Codex's server, which has no request for an answer to such a question. How the app and the terminal send one is not tried.

**Only a person's message is a `UserMessage`.** What an agent writes to another one is a `response_item` with the type `agent_message`, right behind an
`inter_agent_communication_metadata`: the task of a subagent, a message to it while it works (`subagent-message`), its next task (`subagents`) and its answer. In
none of the recordings does the file of a subagent or of the reviewer have a `UserMessage`.

**A subagent cannot ask the person anything.** We tried to record it with `gpt-6-luna`: the subagent has no `request_user_input_async`, and the older tool answered
that it "can only be used by the root thread". It wrote to its parent instead. In all five copied histories, calls are copied and finished items are
not. So a copy should hold the **call** of a question that its parent has open (concluded, and in no recording), and a reader MUST go by the `AgentMessage` and not
by the call.

**An older model asks with a call that waits inside the turn** (`question-waits`). After the answer comes `retained_context/verified_answer`, and **it does not name that
call:** its `call_id` begins with `exec-`, is that of an inner call, and is on no other line. What links them is the same `turn_id`, and the output of the call, which
comes right after it.

**That such a question is open is a known gap.** From line 26 to line 30 of `question-waits`, the file has a call `exec` without an output, as while any command runs.
Only the call's `input` names the tool, and the cleaner leaves that out, as was decided on 2026-12-30. So no test can tell it from a command by the lines of the file.

### The recordings of Codex, line by line

A number is that of the line in the recording, from 1. Only lines that matter are named. "The server says" means what `codex app-server` told the recorder: it is
in no file, and is there so that a test can know what a person would see.

**How every chat begins and ends:** the lock is taken, then `session_meta` and `task_started` come with the first prompt, then `turn_context` and `thread_settings_applied`.
On closing, the lock's file goes, and then the program.

| Recording | What each line shows | What a person would say is true after it |
|---|---|---|
| `fast` | 5 `session_meta`. 6 the turn begins. 14 the speed is `priority`. 19 the answer. 23 the turn ends. 26 the lock goes | It has answered, in Fast |
| `standard` | As `fast`, with `default` in 14 | It has answered, in standard speed |
| `allowed` | 21 the call. 23, 24 the server says that it waits. 25 allowed, 70 s later. **27 the output, while the command runs.** 29 the agent waits for the command. 31 the command's end. 39 the turn ends | From 21 to 25 it needs me. From 25 to 31 a command runs. After 39 it is done |
| `allowed-soon` | 21 the call. 23, 24 it waits. 25 allowed, 3 s later. **27 the command's end, 20 s later.** 28 the output. 35 the turn ends | It needs me for 3 s only. After 25 it works, though no file says so before 27 |
| `denied` | 21 the call. 23, 24 it waits. 25 denied. 27 the end, `declined`. 28 the output. 34 the turn ends | I said no, no command ran, and it is done |
| `asks-anyway` | 13, 14 the reviewer is set, with `untrusted`. 19 the call. 21, 22 it waits. 23 allowed. 25 the end. 33 the turn ends | It needed me, though a reviewer is set |
| `reviewed` | 4 the reviewer's lock. 20 the call. 21, 22 the reviewer's thread and turn. 23 its name in `session_index.jsonl`. 36 it has decided. 37 its turn ends. 38 the command's end. 45 the chat's turn ends | It never needed me. The second thread is no work of its own |
| `refused` | 22 the call. 24, 25 the reviewer's thread and turn. 26 its name. 36 decided. **42 the output, and no end of a command.** 48 the turn ends. 50 the person says yes. 58 the second call. 61 the same reviewer's second turn. 68 refused again. 73 the output. 80 the turn ends | After 48 it has asked me something in plain words, and no field says so. No command ran |
| `question` | 21 the call `request_user_input_async`. **22 an answer with `delivery: async` and `questions`.** 24 the output, at once. 30 the turn ends. 32 the person answers with a prompt. 44 the turn ends | From 22 to 32 a question is open, though the thread is idle. After 44 all is done |
| `question-ignored` | 19 the call `request_user_input_async`. 20 the question. 22 the output. 28 the turn ends. 30 the person writes about something else. 37 that message. 43 the turn ends | From 20 to 30 a question is open. After that it was passed over, and nothing says so |
| `question-closed` | 23 the call. 24 the question. 26 the output. 32 the turn ends. 34 closed. 37, 38 a new program resumes the chat. 39 the lock. **No line of the thread's file after 32** | From 24 a question is open, to the end. It was never answered |
| `question-stopped` | 23 the call. 24 the question. 28 the agent starts a command. 30 interrupted. 35 `turn_aborted`. 38 the command's end, when the program closes | I stopped it, and its question with it |
| `question-steered` | 19 the call. 20 the question. 24 the agent starts a command. 26 the person answers. 27 the output of the command so far. **30 the message, in the same turn.** 33 the command's end. 41 the turn ends | From 20 to 26 a question is open while it works. After 41 it is done |
| `question-waits` | 12 an older model, `gpt-5.6-luna`, in the mode `plan`. 26 the call, an `exec` like any other. 27, 28 the server says that it waits for an answer. 30 answered. 32 `retained_context/verified_answer`, with an ID of its own. 33 the output of the call in 26. 39 the turn ends | From 26 to 30 it needs me. On file it looks like a command that runs |
| `interrupted` | 19 the call. 21 interrupted. 22 the output. 26 `turn_aborted`. 27 the next prompt. 40 its turn ends. **43 the end of the first command, when the program closes** | After 26 it is idle. Its command ran on until 42 |
| `killed` | 5 the turn. 19 the call that starts a subagent. 21, 22 its lock and file. 44 its command's call. 46 killed. 48, 49 both locks are free, and **their files stay.** 50, 51 a new program resumes the chat. 52 the lock is taken. 53 the subagent's lock goes. 56 a new turn. 69 it ends | After 46 nothing runs, and the turn 5 never ended. After 69 it is done, and the subagent is dead |
| `resumed` | 23 the first turn ends. 26, 27 closed. 28, 29 a new program resumes it. 30 the lock. **34 the next turn, in the same file and with no new `session_meta`.** 46 it ends | It is one chat all the way, and is done |
| `renamed` | 22 named. 26 the name in `session_index.jsonl`. 27 new model, effort and speed. 28 the new settings, at once. 35 `turn_context`, with the next turn. 40 named again. 46 the second name | It has the second name, `gpt-6.1-terra`, medium and standard speed |
| `subagents` | 19 the call. 21, 22 a subagent, as a copy of the chat until 36. 42 its own first turn. 56, 57 one under it, as a copy until 81. 91 its own first turn. 97, 101 both run a command. 103, 108 these end. 120 the inner one's turn ends, 128 the outer one's, 140 the chat's. 141 a second prompt. 150, 151 **the outer one works again, in the same thread.** 165, 178 both turns end. 180 the inner one's lock is free | Three threads, one below the other, and all are done |
| `subagent-asks` | 20, 21 a subagent, as a copy until 35. 41 its own first turn. 57 its call. **59, 60 the server says that the subagent waits,** and not the chat. 61 allowed. 63 the command's end. 71 the subagent's turn ends, 82 the chat's | From 57 to 61 the subagent needs me |
| `subagent-asks-anyway` | 13, 14 the reviewer is set, with `untrusted`. 21, 26 a subagent, with no copy. 46 its call. 48, 49 the server says that the subagent waits. 50 allowed. 52 the command's end. 66 the subagent's turn ends, 71 the chat's | From 46 to 50 the subagent needs me, though a reviewer is set |
| `subagent-message` | 21 the call. 22, 23 a subagent, as a copy until 40. 46 its own turn. 55 its task. 56 the chat calls `send_message`. **67, 68 the message, in the subagent's running turn, 1.6 s later.** 69 its command's call. 75 the command's end. 95 its turn ends, 100 the chat's | The chat wrote to its subagent, and nobody needs me |
| `subagent-reviewed` | 4 the lock of the chat's reviewer, which never gets a file. 22 a command of the chat that needs no permission. 30, 31 a subagent, as a copy until 51. 58 the lock of its own reviewer. 74 its call. **75, 76 the reviewer's thread and turn, with the subagent as parent.** 86 its name. 90 decided. 96 the command's end. 104 the subagent's turn ends, 115 the chat's | It never needed me. Of the four threads, two are agents of mine |
| `exec` | 1 `codex exec` starts. 4 its `source` is `exec`. 18 the call. 20 the command has `failed` within 0.04 s, with no exit code. 27 the turn ends. 28 the lock goes | It could not ask me, did not run the command, and is done |
| `compressed` | 24 the turn ends. 29 the file is made 30 days old. 30 another program starts. **31 the thread's `.jsonl` is replaced by a `.jsonl.zst`.** 34, 35 a third one resumes the chat. 37 the `.jsonl` is back | It is an old chat that is done, all the way |

### What is easy to get wrong with Codex

- **The first `session_meta` is the thread's own, and a second one is not.** A copied history starts with the parent's `session_meta`, has its open turn, and closes
  it with a `turn_aborted` that nobody asked for. `subagent_history_start_ordinal` in the first line is the `ordinal` of the first line that is not copied.
  Without that field, as in `killed`, nothing is copied.
- **A thread that is idle can have an open question,** as said above. `gpt-6.2-sol` and `gpt-6.3-astra` did the same by hand.
- **`updated_at` in `session_index.jsonl` has up to nine digits behind the second,** and leaves out zeros at the end. One of five had eight.
- **A turn without an end is only alive while its lock is held.** After a kill, the lock's file stays, and only the lock itself is gone.
- **A lock that is held says that the thread is open, not that it works.** An idle thread has it too.
- **`/proc/locks` can leave out a lock that is held.** That happened in 47 of 1.3 million looks, while `/proc/<pid>/fdinfo` had it each time. So a reader
  MUST NOT take one look at `/proc/locks` as proof that a lock is free.
- **A reader MUST NOT try a lock by taking it,** since Codex could then find it taken. That is our reasoning, and is not tried.
- **After an interrupt, the command can run on.** Its end came only when the program closed, 3.9 s after the interrupt.
- **The subagent's file and its first turn come before the parent's file says that it has started,** by up to 0.02 s.
- **Compression is off by default.** Codex did it only with `features.local_thread_store_compression` on, for a file that was 30 days old, 0.15 s after a program started.
  Reading a compressed thread through the server leaves it as it is, and resuming it puts the `.jsonl` back.
- **After a normal end, a lock's file can stay for a while.** In `subagents` one was there a second after the end, with nobody holding it, and was gone later.

### The events of a recording of Codex

| Event | Means |
|---|---|
| `append`, `remove` | A file got one more line (`line`), or is gone. Files are named from `~/.codex` |
| `lock` | The file of a lock is there, and `held` says whether Codex holds the lock |
| `compress`, `expand` | The thread's file was replaced by a compressed one, or the other way round |
| `start`, `exit`, `step` | As above. `pid` is the program that `codex` starts |
| `status`, `asked` | **What Codex's server said, and in no file:** how a thread is, with the `flags` that it waits, and that it asked the person something |

`codex::load("allowed")` reads one, and `codex::Event::apply` repeats a change in a folder of your own.

- **A replay makes the file of a lock, and takes no lock.** A test that needs one has to take it by itself, from `held: true` until `held: false` or `remove`.
- **A replayed `.zst` is a real one,** which `zstd` opens (tried). But its blocks are stored as they are, so it does not test how well a reader unpacks a small one.
- **What Codex wrote in one go comes within some milliseconds,** and its order across files is the recorder's. So is that between a file and the server.

### Private data in a recording of Codex

The rules above hold. The closed list is in `src/codex/kinds.rs`, and has the kinds of lines as well: **the cleaner stops at a kind, a word or an ID that it does not know.**

- **Dropped or `Text removed`:** all texts, commands and outputs, Codex's instructions, the tools and skills, everything `encrypted`, and what the account has left.
- **`arguments`, `input` and `output` are no JSON any more,** and a reader has to bear that. So the name of the question tool in `question-waits` is not in the
  recording: in the raw one, the `input` of line 26 names `message_user__request_user_input`.
- **What stays real:** the times, the process numbers, the version, the models, and the paths of the subagents, whose names are ours.

To record again, on Linux, with a folder outside the repository:

```sh
cargo run --bin record-codex -- allowed <raw folder>
cargo run --bin clean -- codex <raw folder> allowed
```

The recorder needs a Codex that is signed in, and never opens `auth.json`. It reads the threads of its own program alone, and Codex keeps those as any other chat.
Whether a model does as it is asked is up to the model: the recorder stops with a message when a prompt, a question, a command or a refusal does not come. It cannot see
everything, so whoever records again MUST compare the lines with the table above.

**Not tried:** Windows and macOS, the Codex app and a terminal, a person who types while a turn runs without an open question, memory that is made smaller, a copy
of a chat (`fork`), an archived chat, `apply_patch`, a search in the web, tools of an MCP server, and two open questions at once. Lines of a
kind that only those write are not in the closed list. A real reader MUST pass over a kind that it does not know, and MUST NOT stop at it.
