# opsfloor-codex-hook

RFC 2119 keywords; the capitals are load-bearing.

While a Codex chat waits for permission, nothing about that is on disk. Codex runs a hook just before it asks. This crate is that hook, a small program, and the library that reads what it leaves.
How Terry sets it up is in [`docs/codex-hook.md`](../../docs/codex-hook.md).

"Tried" below means on 2026-12-30 with Codex 0.180.0 on Linux for ARM, in throwaway chats, each case once. "Read" means in Codex's public source at that version.

## A note

Each run leaves one empty file in `~/.opsfloor/codex-hook`, and its name says everything:

```text
1798643165414.asks.<chat>.<subagent, or ->.<turn, or ->.<process>.note
```

- **The first part is the moment when our program had heard Codex,** in milliseconds since 1970, and the note is there right after it. Readers count from that moment until the prompt can be on the screen, so
  it MUST NOT be the program's start: a slow computer can take long to hear.
- **The second is the kind:** `asks` for `PermissionRequest`, `turn` for `UserPromptSubmit`, `subagent` for `SubagentStart`.
- **No text can get into it.** Everything but the moment, the kind and the process has to be a UUID, or it is left out. A test compares the whole name, and gives the program an input with a mark in every text.
- **An empty file is there at once or not at all,** so nobody reads half a note, and a watch on the folder tells of each note once.

## What Codex can count on

- **The program always ends with success and prints nothing,** so Codex goes on as if it were not there.
- **It gives itself 3 seconds at the most,** also when Codex never closes the pipe. A test holds it below five seconds there, which is when Codex would stop it by our entry in `hooks.json`, and PowerShell's start
  is in those five. The limit covers the disk too, and no test shows that.
- **At the limit there is no note,** and OpsFloor stays calm while a person is asked. So the limit is far above what a run needs, and only an input or a disk that hangs SHOULD ever get there.
- **A very long command costs time, and busy cores multiply it.** Nearly all of it is reading the JSON, byte by byte. A release build takes about 13 ms for 4 MB, on Linux as on GitHub's Windows, and a debug build 165 and 225 ms. With four
  busy programs on each core, the debug build always came to the half second that was the limit before, and no note was there. The release build lost none (measured on 2026-12-30).
- **When it is missing, Codex notes a failed hook and asks as always,** tried.

How long it takes, from its start until Codex would go on. Measured on 2026-12-30 with 20 runs in each way: the middle one, and the longest in brackets. Linux is the development host with 32 cores, and the test
host a Windows Server with 16. A build had just ended on the laptop, so its times may be somewhat high.

| How it is started | Linux | Windows, test host | Windows, laptop |
|---|---|---|---|
| **Directly** | 0.6 ms (0.7) | 6.5 ms (49) | 12.5 ms (120.5) |
| **In `sh`** | 1.0 ms (1.0) | | |
| **In PowerShell 7.7.1** | | 218 ms (319) | 658 ms (1200) |
| **In Windows PowerShell 5.1** | | 144 ms (165) | 526 ms (786) |
| **In `cmd`** | | 16 ms (27) | 56 ms (112) |
| **Directly, at the start of a turn, beside 1000 notes** | 1.1 ms (1.2) | 9.0 ms (15) | |

Without any input it ended after 3100 ms on the laptop, which is its limit.

**On Windows, nearly all of it is PowerShell's own start.** Codex runs each hook in it, and nothing in our program can change that. It takes the PowerShell that the Codex app names, then PowerShell 7,
and Windows PowerShell 5.1 only when it finds neither (read in its source, 0.180.0). The app's own was not measured. Codex itself measured 1 to 15 ms in real chats on Linux. No real chat has run
this program on Windows yet.

```text
cargo run --release -p opsfloor-codex-hook --example as-codex -- <path of the built program>
```

## Reading notes

`Notes::of_this_user()` knows the folder, `folder()` is what to watch, and `read()` gives every note, the oldest first. A folder that is not there means that the hook has never run for this user.

**A reader MUST NOT delete a note.** The program does that itself when a turn starts:

- **A prompt's note goes when a note of an earlier turn of its thread came after it.** Codex waits for a message's hook inside of that message's turn, and stops the hook when the turn is broken off (read). So an
  earlier turn was still running then, and all that was asked before is over. In a chat where every turn is a person's, a prompt is gone two turns later.
- **The turn that the note names MUST NOT decide it.** A script in the background asks in a later turn under the name of the one in which it began, and still waits.
- **A `turn` note goes when a later message of the same turn has one,** or when two later turns have.
- **Every note goes after 30 days,** also one that is unclear. That is the only end for a subagent's prompts as long as no person writes to that subagent, since no hook runs at its later turns.

So a note that is there says little: most of its prompts are over. That does no harm, since the reader goes by the thread's file.

**A reader MUST NOT take an `asks` note for an open prompt just because it is there.** Most of them were answered long ago, and [when a wait is over](#when-a-wait-is-over) says how to know. A note that is gone is over.

### Who answers

**The hook also runs when Codex's automatic reviewer answers,** and then nobody needs Terry. The hook cannot tell, and **the settings in the chat's file MUST NOT be used for it:** they were wrong in both
directions once somebody had switched them in the middle of a turn.

| Tried | `approvals_reviewer` in the chat's file | Who answered | The reviewer's own thread |
|---|---|---|---|
| **Policy `on-request`** | `auto_review` | The reviewer | A turn, 0.02 seconds or less after the note |
| **Policy `untrusted`** | `auto_review` | **The person** | None |
| **Switched to `user` for the running turn** | `auto_review` | **The person** | None |
| **Switched to `user` for the chat, during a turn** | `user` | The reviewer | A turn |
| **The reviewer refuses** | `auto_review` | The reviewer. The person was not asked | A turn |

So this rule holds, and it was right in each of those cases:

> A note of the kind `asks` is no call when a thread of the reviewer has a turn that is open at the note's moment, or that starts within about a second after it. Otherwise it is a call.

- **The reviewer's thread** has `{"subagent": {"other": "guardian"}}` as its `source`, and in `parent_thread_id` the thread that asked. For a subagent's prompt that is the subagent, and not the chat.
- **"Open at that moment" is needed for two prompts at once.** While the reviewer works on one, Codex has the next one reviewed by a copy that leaves no file.
- **The order is Codex's own, and no luck of the timing** (read): it waits until every hook for `PermissionRequest` has ended, and only then calls the reviewer or the person. So the reviewer's turn never starts
  before the note's moment. An entry with `"async": true` would lose that, so ours MUST NOT have it.
- **A slow hook of somebody else can use up the second.** Codex waits for that one too, and until then the prompt looks like a call.
- **No note is matched to one turn of the reviewer.** The hook gets no ID of the command, and the rule needs none.
- **A turn of the reviewer that failed does not count.** When a prompt is too large for the reviewer, it begins its turn, fails between 8 milliseconds and 15 seconds later, and Codex then asks the person. The sign is an `error` that is not `null` in
  the `task_complete` of that turn (tried on 2026-12-30 with 0.180.0 on Linux). So a note that was no call at first can become one then.
- **The end of the reviewer's turn does not end the note.** A command that it allowed ran for 9 seconds after that, and nobody was needed.

### When a wait is over

The hook does not say it. It shows in the thread's own file, with the output of the call in which Codex asked: at once after a denial, and after a yes when the command has ended or the call gives back what it has so far. The end of the turn ends every wait too. The turn that the note names can be an older one, since a script in the background keeps the name of the turn in which it began. [The contract](../../docs/contract.md#a-prompt-for-permission) has the whole rule, and `opsfloor-codex` goes by it.

### Whether a chat's hook runs at all

- **`turn` comes only for a message of a person,** also for one that is sent during a turn. A turn that a subagent's answer starts has none (read).
- **`subagent` comes at the first turn of a subagent alone.** Its second turn had no note, and its prompt in that turn did have one (tried).

So a chat MUST be judged by the last turn that a person started, and a subagent by its chat.

## What it does not see

- **A question that a connected tool asks** (an MCP server) runs no `PermissionRequest` hook, tried. Codex's server said `waitingOnApproval`, and the file had an open call of a tool, as for any that takes long.
- **A chat in the Codex app that was open before the hook was trusted.** None of the trial's hooks ran in one.
