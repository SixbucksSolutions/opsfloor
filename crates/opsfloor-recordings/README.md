# opsfloor-recordings

RFC 2119 keywords; the capitals are load-bearing.

What Claude Code writes under `~/.claude` while a chat runs, recorded so that it can be tested against with no Claude at hand. Four throwaway
chats, each once on Windows and once on Linux. All of it was **tried** on 2026-12-29 with Claude Code 2.1.358, unless a line says otherwise. The files
are not documented, so a new version can change them.

## In short

- **Who runs, and what it does right now:** `sessions/<pid>.json`, one small file for each running session.
- **Model, effort and shell commands:** only in the chat's own file, a line at a time.
- **Subagents:** a small file for each one, beside the chat. It is there 0.35 to 1.7 s **before** the chat's own file says anything.
- **A killed chat cleans up nothing.** Its status stays `busy`, its subagents never finish, and its commands run on.

## The fields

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
| **Subagent** | The subagent's note. Its ID is in the file's name, and its title is `description` | At its start | `finished: true` is added at its end | `subagents` |
| **Its parent** | The folder `<session>` is the session. `parentAgentId` in the note is there only when a subagent started it, with `spawnDepth` 2 or more | With the note | No | `subagents` |
| **Its model** | The note's `model`, as it was asked for: `haiku`. The full name is in the lines of `agent-<id>.jsonl` | The note at once, the lines 0.8 to 1.9 s later | Not in these chats | `subagents` |
| **Its effort** | `effort` in the lines of `agent-<id>.jsonl` | 0.8 to 1.9 s after its start | Not in these chats | `subagents` |
| **Count of shell commands** | **No number is recorded.** It has to be counted, see below | | | `subagents`, `ended` |

**Not in any of these files:** which session started another session. We did not look for it in the Claude app's own folder, and no chat here was
started by another one.

## Counting shell commands

A command is a block `tool_use` in a line `assistant`, with the name `Bash` or, on Windows, also `PowerShell`. Commands of a subagent are in the
subagent's own `.jsonl`.

| Kind of command | Runs from | Until |
|---|---|---|
| **In the foreground** | Its `tool_use` | The `tool_result` with the same ID |
| **In the background** (`run_in_background`) | A `tool_result` comes at once, and its line has `toolUseResult.backgroundTaskId` | A line `user` with a `<task-notification>` that names that ID. The time is when Claude is told |

- **A `tool_use` can stand there before the command runs:** in `alone` it is written while Claude waits for permission. `call-started` comes when it runs, but
  only for some commands: not for the `Bash` commands in `ended`, which needed no permission. So its absence says nothing.
- **A subagent looks alike:** its `<task-notification>` names the ID of the subagent.

## What is easy to get wrong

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

## Where Windows and Linux differ

| | Windows | Linux |
|---|---|---|
| `procStart` | A moment, in 100 ns since the year 1601 | Clock ticks since the machine started: field 22 of `/proc/<pid>/stat`. Seen by hand, for 3 of 3 sessions |
| `pidDomain` | `win32:` and the computer's name | `linux:` and the computer's name |
| Name of the project's folder | `C--work-alone` | `-work-alone` |
| Tools for commands | `Bash` and `PowerShell` | `Bash` |
| Status file after a kill | Goes with the next `claude agents --json` | Stays |

All else was alike: the files, their fields and the order of the statuses.

## The recordings

| Recording | What happens in it |
|---|---|
| `alone` | Waits for permission, then answers. New model, effort and title. Waits for an answer, then ends |
| `subagents` | One in the foreground, one in the background with a third one under it, and a command in the background |
| `ended` | Two commands one after the other, then a normal end |
| `killed` | Killed while a command and a subagent run |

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

## Private data

**A recording MUST be cleaned before its first commit, and only by the program.**

- **A closed list says what may stay,** in `src/schema.rs`. Each field that is not in it is dropped, so a real line has more fields than ours. That takes out the
  user's instructions and memories, the system prompt, the account and the organization, which are all in a chat's file.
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

The recorder reads the files of its own chat alone. The chats load no settings of the user.

**Seen by hand on Linux by the reviewer, and in no recording:**

- A session that the Claude app started has `hostSessionId` in its status file.
- A subagent's note can hold `effort`. When it appears was not seen. When nobody named a model, it holds the full name of the model, and `modelNotNamed: true`.

The cleaner keeps all three fields, for whoever records such a chat.

**Not tried:** a chat in a terminal or in the Claude app, one that is resumed or that moves to another folder, a subagent that is stopped, and macOS. These chats were driven by a program, as the app drives its own, and their `entrypoint` is `sdk-cli`.
