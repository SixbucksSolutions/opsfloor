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
| **Does it ask by the name of a call?** | An open call asks for more access, or a question on which the turn waits. The file alone tells that, and no hook runs for it. A `wait` for a script that does so counts too, and when the script does more than ask, only once it is open for longer than its own time. The rest is as for a noted prompt, apart from two things: no reviewer answers a question, and one review that failed is enough for a call, since a script can ask several times |
| **Was it opened again?** | Turns from before that are over: by the closing and opening that we saw, and by the start of the program that has it open. A thread that was made while we watched and never closed keeps all of its turns, however late the news of its opening comes |
| **Would a prompt be missed?** | Its hook has not spoken 5 seconds after the last turn that a person started. Or the hook's notes cannot be read |

- **A review is asked for anew each time.** One that fails for good makes the prompt a call at that moment, between 8 ms and 15 seconds after it began in the trials. When the turn that asked is over by then, Codex asks in the one that runs.
- **After a review that failed, only what the file says after its end is an answer.** While the reviewer decides, Codex also writes down what other commands say, and that looks like one. So a prompt that was over by its note's time can become a call.
- **The file of a closed reviewer still counts** while the thread that it answers is open, since a command that it allowed can run on.
- **A call that was made stays when another thread is opened,** although nobody has read that one yet.
- **A subagent whose chat nobody has open** comes with a chat that is idle, 2 seconds later. Otherwise nobody would see its call. When somebody opens that chat, the idle one stays until the chat's file is read.
- **When a thread has two files, the newer one counts.** Codex begins another one when somebody goes back to an earlier message, and writes into that one alone from then on (tried on 2026-12-30 with 0.180.0 on Linux).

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
- **On Windows it also reads the files of the open threads each second,** since that system does not say that a file grows while its writer has it open.
- **It looks at everything again every 10 seconds,** in case some news was lost.
- **Whatever waits for the disk runs elsewhere:** one look at the folders at a time, and up to 8 reads. The loop itself never waits, so a disk that hangs costs that one agent.
- **It looks for a thread's file by the ID,** which holds the day on which it was made. For a thread that is more than a minute old when it is opened, it reads the names in every folder too, once: somebody may have gone back to an earlier message on a later day, and then the file that counts is in that day's folder. It does so again after a look that failed, and for a file that is gone.

**It MUST NOT open `auth.json`, nor the file of a thread that nobody has open, and MUST NOT write anything.** `it_opens_only_what_it_needs_and_writes_nothing` holds that on Linux: the system tells the test every file that was opened.

## What it costs

Measured on 2026-12-30 with a made-up Codex that writes and locks as the real one does, 20 times each, with 1000 old threads. The middle one of the 20, in milliseconds:

| News | Linux | Windows |
|---|---|---|
| **A new chat with its first turn** | 113 | 121 |
| **A prompt for a person** | 1000, the second that a reviewer has | 1001 |
| **Its answer** | 6 | 868, and 1001 at most |
| **A new name** | 12 | 23 |
| **A subagent** | 120 | 121 |
| **The end of a turn** | 6 | 850, and 923 at most |
| **A chat is closed** | 12 | 7 |

**The times on Windows are from GitHub's runner,** Windows Server 2025 on a shared machine with few cores. No laptop was tried.

**Windows does not say that a file grows while its writer has it open,** and Codex keeps it open. So an answer and the end of a turn are found by the read of each second. A prompt that the hook notes is not, since the note is a new file. A call that asks by its name is found by that read too, so it can take a little longer there.

The 0.1 seconds of a new thread are those for which `opsfloor-codex-live` waits, since Codex also takes a lock for a moment.

| On Linux | No old thread | 1000 old threads | 20,000 old threads |
|---|---|---|---|
| **The first report** | Under 1 ms | 116 ms, with an old thread open | 141 ms |
| **Memory of the whole program, with two threads for Tokio** | 18 MB | 21 MB | 51 MB |
| **Cores at rest, with one chat open** | Under 0.001 | 0.001 | Not measured |

On that Windows, the first report with 1000 old threads came after 108 ms. The program needed 10 MB, and at rest 0.004 of a core.

**A long chat has hundreds of prompts that Codex's reviewer answered.** 30 chats on Linux, each in a turn with 200 of them, and each with ten new lines in a second:

| | Before each answered prompt was passed over | Now |
|---|---|---|
| **A prompt for a person, the middle one of 20 and the longest** | 1393 and 2032 ms | 1003 and 1012 ms |
| **Its answer** | 654 and 1281 ms | 6 and 13 ms |
| **Cores, with the made-up Codex** | 1.0 | 0.09 |

Prompts whose review failed are not passed over, and each costs a look at all reviews of its chat.

`cargo run --release -p opsfloor-codex-threads --example measure-codex -- 1000 60` measures the first two tables again, and `-- 0 0 30 200` the last one. `--example watch-codex` prints what the source says of this machine.

**Whoever runs it SHOULD give Tokio few threads.** On the development host with its 32 cores, Tokio starts 32 threads, and each takes 2 MB for itself before anything has run: 70 MB for a program that does nothing. With two threads the same program needs 7 MB.

## With a real Codex

Tried on 2026-12-30 with throwaway chats of Codex 0.180.0 on Linux, each once or a few times. The time runs from Codex's own message to its client, or from what the test did, to the report:

| What happened | What was reported | After |
|---|---|---|
| **A new chat with a first message** | It works | 0.12 seconds |
| **It asks a person for permission** | It calls | 1.0 seconds |
| **The person answers** | It works | 0.02 seconds |
| **It asks for more access, or a question in Plan mode,** both without any hook | It calls | 1.0 seconds after the call is on file |
| **A yes, a no or Esc** | It works, or is idle | 0.02 seconds |
| **A kill while it asks so,** and the chat is opened again | It leaves, and is idle | 0.05 seconds |
| **The reviewer answers a call for more access** | It works, all the time | |
| **A subagent begins, asks, is answered and ends** | The same for the subagent | 0.12, 1.0, 0.02 and 0.01 seconds |
| **Codex's reviewer allows a command that takes 5 seconds** | It works, all the time | |
| **The reviewer fails, 8 ms to 15 seconds after it began,** also while another command writes its output | It calls | 0.01 seconds after Codex asks the person |
| **Four chats at once ask and are answered** | Each calls until its last answer, without a break | |
| **It asks a question** | It waits for an answer, also when its turn is over | Not measured |
| **The chat ends** | It is gone | 0.01 seconds |
| **Its program is killed while a prompt waits** | It is gone | 0.03 seconds |
| **That chat is opened again** | It is idle, also for an OpsFloor that starts only then | 0.11 seconds |
| **Somebody goes back to an earlier message** | It is idle, by the new file | 0.02 seconds |
| **It then asks a person, and OpsFloor starts only now** | It calls. So it does in a copy of these files where the new one is in the folder of a later day | At once |
| **`codex exec`** | It works, and calls for nobody | |

## What it cannot see

- **The command that a closed reviewer allowed, when OpsFloor starts while it still runs.** Nobody has the reviewer's thread open then, so nobody looks for its file, and the chat calls until the command ends. That is a light that is yellow for nothing, for that long.
- **A chat that waits after a review that failed, when OpsFloor starts only then.** The reviewer's thread is closed by that time, so nobody knows of the review. When another command wrote its output while the review ran, that looks like the answer, and the chat works
  until its turn ends. That is a call that nobody sees. The same happens when OpsFloor starts while Codex is still trying a review again: the reviewer of the first attempt is closed by then, so nobody links the later attempts to the prompt. If the last one fails too, the
  chat can stay calm although OpsFloor was running when Codex asked the person.
- **A prompt for a command of around a megabyte, when its review failed right before the next turn began.** The contract says why. Nobody sees that call.
- **On Windows, a kill from before OpsFloor started.** The system does not say who has a thread open, so a turn that was broken off looks open until the next message.
- **A turn that began less than 2 seconds before its thread was closed and opened again.** It looks open too: on Windows always, and on Linux when the same program does both.
- **A thread that Codex keeps without a lock,** as an older Codex does.
