# The source of Codex's agents

RFC 2119 keywords; the capitals are load-bearing. For whoever changes this crate, or puts it into the program (`#0089`).

It says which Codex agents run on this machine and what each does. The rules are in [`docs/contract.md`](../../docs/contract.md), "The agents of Codex", and most of them are code in `opsfloor-codex`. This crate brings the news together, in time.

```rust
let source = CodexThreads::new(site, codex_home, Notes::of_this_user(), Box::new(read::open));
```

`codex_home` is `$CODEX_HOME`, or else `~/.codex`. It need not be there.

## How it decides

**The order in which news comes does not matter.** A note can come before the line that it belongs to, a file before its lock, and a review late. So nothing is decided when news comes: after each piece, `Chats::agents` decides everything anew
from all that is known.

| Question | Answer |
|---|---|
| **Is there an agent?** | Its thread is open, and its file's first line is whole. A subagent has to be in a turn too, or to ask something |
| **Does it call for permission?** | The hook noted a prompt, the thread's turn is still open, the file says no answer, and no turn of Codex's reviewer answers it, one that failed not counted. Then, one second after the note, the files are read once more. If nobody has taken the prompt by then, it is a call |
| **Was it opened again?** | Turns from before that are over: by the closing and opening that we saw, and by the start of the program that has it open. A thread that was made while we watched and never closed keeps all of its turns, however late the news of its opening comes |
| **Would a prompt be missed?** | Its hook has not spoken 5 seconds after the last turn that a person started. Or the hook's notes cannot be read |

- **A review is asked for anew each time.** One that fails 6 to 10 seconds later makes the prompt a call at that moment.
- **The file of a closed reviewer still counts** while the thread that it answers is open, since a command that it allowed can run on.
- **A subagent whose chat nobody has open** comes with a chat that is idle, 2 seconds later. Otherwise nobody would see its call.
- **When a thread has two files, the one with the later ID counts.** Codex begins another one when somebody goes back to an earlier message.

## What each lack means

| Lack | What is reported |
|---|---|
| **No home of Codex, or no lock in it** | No agent, and heartbeats. That is no silence |
| **Codex's locks cannot be read,** or nothing is heard of them for 25 seconds | Nothing at all, so the light gets stale. Later a new `Snapshot` |
| **The folders with the threads cannot be read or watched** | The same, while a thread is open. It is tried again every 5 seconds |
| **One file cannot be read for 3 seconds** | That agent is `unknown`. All others go on |
| **A file is gone** | After 1 second its thread is one that nobody has written into |
| **The hook's folder is not there** | The hook has never run, and each agent at work gets `prompts_unseen` |
| **The hook's folder cannot be read or watched** | The same. Calls that are known stay |
| **The names cannot be read** | Those from before stay |

The log says each of them once, and once when it is over. It holds no path and nothing that a chat says.

## How it hears the news

- **The system reports each write.** On Linux it watches the folders that matter alone: Codex's home, today's folder, those of the open threads, and the hook's. On Windows it watches `sessions` with all below it.
- **On Windows it also reads the files of the open threads each second.** That system can keep to itself that a file grows while its writer has it open.
- **It looks at everything again every 10 seconds,** in case some news was lost.
- **Whatever waits for the disk runs elsewhere:** one look at the folders at a time, and up to 8 reads. The loop itself never waits, so a disk that hangs costs that one agent.
- **It looks for a thread's file by the ID,** which holds the day on which it was made. Only for a thread that is older than its opening, and whose file is not there, does it read the names in every folder, and once.

**It MUST NOT open `auth.json`, nor the file of a thread that nobody has open, and MUST NOT write anything.** `it_opens_only_what_it_needs_and_writes_nothing` holds that on Linux: the system tells the test every file that was opened.

## What it costs

Measured on 2026-12-30 with a made-up Codex that writes and locks as the real one does, 20 times each, with 1000 old threads. The middle one of the 20, in milliseconds:

| News | Linux | Windows |
|---|---|---|
| **A new chat with its first turn** | 113 | Not measured yet |
| **A prompt for a person** | 1000, the second that a reviewer has | |
| **Its answer** | 6 | |
| **A new name** | 12 | |
| **A subagent** | 120 | |
| **The end of a turn** | 6 | |
| **A chat is closed** | 12 | |

The 0.1 seconds of a new thread are those for which `opsfloor-codex-live` waits, since Codex also takes a lock for a moment.

| On Linux | No old thread | 1000 old threads | 20,000 old threads |
|---|---|---|---|
| **The first report** | Under 1 ms | 116 ms, with an old thread open | 141 ms |
| **Memory of the whole program, with two threads for Tokio** | 18 MB | 21 MB | 51 MB |
| **Cores at rest, with one chat open** | Under 0.001 | 0.001 | Not measured |

`cargo run --release -p opsfloor-codex-threads --example measure-codex -- 1000 60` measures it again. `--example watch-codex` prints what the source says of this machine.

**Whoever runs it SHOULD give Tokio few threads.** On the development host with its 32 cores, Tokio starts 32 threads, and each takes 2 MB for itself before anything has run: 70 MB for a program that does nothing. With two threads the same program needs 7 MB.

## What it cannot see

- **The command that a closed reviewer allowed, when OpsFloor starts while it still runs.** Nobody has the reviewer's thread open then, so nobody looks for its file, and the chat calls until the command ends. That is a light that is yellow for nothing, for that long.
- **On Windows, a kill from before OpsFloor started.** The system does not say who has a thread open, so a turn that was broken off looks open until the next message.
- **A turn that began less than 2 seconds before its thread was closed and opened again, on Windows.** It looks open too.
- **A thread that Codex keeps without a lock,** as an older Codex does.
