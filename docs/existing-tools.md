# What existing tools can and cannot do

RFC 2119 keywords; the capitals are load-bearing. Checked on 2026-12-29. **Tried** means that we saw it work. **Read** means that a
tool's documentation or repository says so, and nobody has tried it. These tools change every week, so check again before you
build on a line here.

Versions on the laptop that day: Claude Code 2.1.358 as a command, Codex 0.180.0, T3 Code 0.1.18 (installed, never opened). The two
commands were updated during the day. The tests of a shared Codex chat ran on 0.154.0, and those of Claude on 2.1.358.

## In short

| Tool | One tree of all agents, both labs | Subagents in the tree | Chat with both labs |
|---|---|---|---|
| **Claude app** | No, Claude alone | No, in a separate pane | No |
| **T3 Code** | Groups of threads, both labs | No, in the chat and a side panel | Yes |
| **CodexHost** | Yes, across machines | No | Yes, also several agents in one chat |
| **AgentPulse** | Status of both labs' sessions | Not checked | Not checked |

The Claude app's row is from use, and the other three are only read. No app has all three, and that is why OpsFloor has a view of its
own ([ADR 0001](adr/0001-use-what-exists-first.md)).

## The Claude app

**Sidebar, tried:**
- **Sessions that an agent starts nest under it.** Subagents and background commands do not: they are in the Background tasks pane, mixed
  together. We found no setting for it.
- **Sections are the way to an Inactive folder.** A section holds sessions, folds, and takes nested sessions along when their parent
  moves. New sessions stay outside until somebody files them.
- **A folded section still shows a yellow dot** when a session inside waits for Terry.
- **A section cannot hold folders.** It groups by date or status only. So each project in play has a section of its own, with Inactive
  below them.
- **A new section goes below the others,** and an agent cannot reorder them. To get another order, it swaps their names and contents.

**Its yellow dot is not a safe N3T light.** It stayed on for a withdrawn question, and it stayed off for a card in Needs Terry
([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)).

**Requests at Anthropic, read:** [an agent tree](https://github.com/anthropics/claude-code/issues/24537) is open.
[Subagents in the sidebar](https://github.com/anthropics/claude-code/issues/105682) was closed for inactivity.

**Which session started another one, tried on 2026-12-30** with Claude Code 2.1.358, on Linux and Windows: the chat's own file in `~/.claude/projects` has a line `derived-from`.
It is not documented. The last such line of a file counts.
- **The first entry whose `started` is the chat itself names the direct starter.** After it come the starter's earlier selves, and those above it.
- `via: launch` is a start by the Claude app. `via: subprocess` is a `claude` that an agent ran as a shell command. It names the session that ran it, by its ID of that moment, also after a
  `/clear`.
- `type: unknown` stands there when nobody on this machine started it, such as for the architect, whom the keeper started from the laptop.
- **After `/clear`,** the new file names the last self with `via: clear`. In the app it still says who started the session. Outside of the app, only the file of the first self does.
- `via: compact` names the chat itself. After `via: fork`, which was tried on Linux alone, the list also holds what was copied from the other chat.
- **The line is there early:** 0.08 to 0.19 seconds after the start of five sessions of the app on Linux. The app on Windows is not measured.

**An agent knows its own link, tried on 2026-12-30:** its environment has `CLAUDE_CODE_HOST_SESSION_ID`, on the host and on the laptop. That is the ID in the link below.
Seen in two sessions. It stayed the same when the architect's memory was cleared. A chat that an agent starts with `claude -p` inherits it, on both, so that chat's link opens the chat of the
agent that started it.

**Opening a session from outside:**
- The app gives each session a link, `claude://claude.ai/epitaxy/` and its ID, also for sessions on AWS hosts. **Tried on 2026-12-30** for a chat on the laptop: Terry pasted it into Chrome's
  address bar on Windows, and the app jumped from another chat to that one. For a chat on an AWS host it is not settled: that chat was in front already, so
  nothing could be seen. Chrome asked first whether it may start the application. A click on a page is not tried.
- A `claude -p` that was allowed no command but `localswim` was refused a command with `$CLAUDE_CODE_HOST_SESSION_ID` in it, tried on 2026-12-30 on the host. So an agent can be unable to read its own ID.
- `claude --desktop --resume` and an ID does the same, and needs Claude Code 2.1.285 (read).

**Joining a chat, read:** the [Agent SDK](https://code.claude.com/docs/en/agent-sdk/sessions) lists the sessions on a machine, reads
their messages, resumes one by ID and streams the answer.

**Two programs in one chat lose messages, tried** with two `claude -p` programs on one throwaway session:
- Both could write. Nothing stopped or warned either of them, and neither saw what the other one wrote.
- When a third program opened the session later, it knew only one side. The other side's message was missing from the chat.
- Not tried with a chat that the Claude app has open. We expect the same, so a test of it MUST use a throwaway chat.

**`claude agents --json` says who is open and who waits, tried:**
- It lists the open sessions on the machine with their ID, folder, name and status, and the Claude app's sessions are among them.
- A session that was stopped at a permission prompt had the status `waiting`, for `permission prompt`. One that had asked a question waited for
  `input needed`. Both were throwaway sessions. Prompts in the Claude app show up in the same way: see the table below.
- The fields and the status values are [documented](https://code.claude.com/docs/en/agent-view). Subagents are not in the list.
- A chat that was killed leaves its status file behind, and is not in the list, also when its process number belongs to another program by now, a
  second Claude included. Tried on 2026-12-29 on Windows with Claude Code 2.1.358, in a folder of its own with made-up files whose `procStart` was an hour
  off (`#0006`). On Linux only the plain case was tried.
- After `/clear`, the same process goes on with a new session ID. Tried on 2026-12-29 on Linux (`#0006`).

**The same status can be pushed, tried:** Claude Code keeps a small file for each running session in `~/.claude/sessions`. A program that
watched the folder saw the change to `waiting` 0.02 seconds after Claude asked, by the first test. What that counted from is not on record. In `#0002`
it was 0.02 seconds from the moment that Claude Code set the status, and 0.11 to 0.19 from Claude's request. The files are not documented.

**A prompt and a question can be answered from outside, tried:** the program that started the session got both, and its answers were used.

**Whose subscription, read:** [Anthropic's terms](https://code.claude.com/docs/en/legal-and-compliance) tell people who build products
on the SDK to use API keys. They do not say whether a page that one person builds for himself is a product.

**What a session of the app starts on Windows sees another `AppData\Local`, tried on 2026-12-29 (`#0050`).** A new folder right in it really lay in
`AppData\Local\Packages\<the app>\LocalCache\Local`. `AppData\Local\Temp` did not have this. So a program that an agent starts there, and the same one
started by Terry outside of the app, can have different folders. We expect the same of the app's own terminal, and have not tried it.

### Can another program see that a chat in the Claude app waits for Terry?

**Yes, tried on 2026-12-29 (`#0002`).** In all six cases the status file showed `waiting` less than 0.2 seconds after Claude's request. It was one
throwaway chat in the Claude app 20.3155.2 on Windows, with Claude Code 2.1.358 and the permission mode Manual. Terry clicked. A program watched
`~/.claude/sessions`, and asked `claude agents --json` each time that a file had changed, and again 1.5 seconds later.

| What Terry did | The app said | It waits for | Seen after | `waiting` lasted | Next status | Gone after | Both sources agree |
|---|---|---|---|---|---|---|---|
| **Permission, allowed** ("Always allow", which switched the chat to Accept edits) | Not noted | `permission prompt` | 0.13 s | 15.9 s | `busy` | 0.02 s | Yes |
| **Permission, denied** (Deny) | "Denied" | `permission prompt` | 0.19 s | 1.8 s | `idle` | 0.03 s | Yes |
| **Permission, Esc** | "Denied" | `permission prompt` | 0.16 s | 26.0 s | `idle` | 0.02 s | Yes |
| **Permission, interrupted** (stop button) | "Stopped" | `permission prompt` | 0.13 s | 31.5 s | `idle` | 0.02 s | Yes |
| **Question, answered** | Not noted | `input needed` | 0.11 s | 21.4 s | `busy` | 0.01 s | Yes |
| **Question, interrupted** (Esc) | "Stopped" | `input needed` | 0.14 s | 32.2 s | `idle` | 0.03 s | Yes |
| **Question, denied** | Not possible | | | | | | |

- **No hook is needed. That is a conclusion:** a hook that only logged was in the chat's folder during all six cases. It decided nothing. Its
  `PermissionRequest` ran after the status had changed, but its `PreToolUse` ran 0.01 to 0.07 seconds before. Two terminal sessions in a folder
  with no hook showed `waiting` in the same way. A prompt in the app with no hook at all is not tried.
- **"Seen after"** counts from the moment that Claude's request was written into the chat, until the program saw `waiting` in the status file.
  **"Gone after"** counts from the moment that Claude Code set the next status. The program saw each status 0.01 to 0.03 seconds after it was set.
- **How long `waiting` stays on after a click was not measured,** since nothing recorded the moment of the click. We only know how long `waiting`
  lasted as a whole, and that Claude worked on or stopped after it.
- **Both sources agreed in every case.** The command took 0.2 to 0.5 seconds to answer, so its answer comes later than the file, and can be that
  much out of date. The documentation calls it the supported way to read the status from outside (read).
- **A question cannot be denied in the app:** its card has no button for that. So the table has five of the six planned cases, and Esc at a
  permission prompt as one more.
- **What can be told apart from the status:** a permission from a question, and an answer (Claude works on) from an end without one (Claude stops).
- **What the status does not show:** "Denied" or "Stopped", nor what the answer was. The `Interrupt` hook was the same for both too. The chat's own
  file in `~/.claude/projects` does tell them apart: a denial has the field `toolDenialByPerson`, and a stop has `interruptedByCancel`. We do
  not know whether these fields are documented. In none of these places did Deny differ from Esc at a permission prompt.
- **Before `idle` the status was `busy` for 0.01 to 0.02 seconds,** so a program sees two changes.
- **A file that Claude wrote without a prompt did not show `waiting`.** That is one case, in auto mode, before Terry set the chat to Manual.
- **The watch missed no prompt:** the hook logged six, and the program saw six. It also read the whole folder once a second, and found no change that
  the watch had not reported. A change that came and went between two of those readings would not have been noticed.
- **It is the same outside the app, tried the same day:** in a terminal (a question and a permission prompt), and in sessions that a program drives
  through `claude -p` (a question answered, denied and interrupted, a permission denied and interrupted).
- **Each case was seen once.** The numbers show the size of the delay, and are no average.
- **A prompt of a subagent, tried on 2026-12-30** in a chat of the Claude app (`#0029`): the chat that had started it showed `waiting`, for permission. OpsFloor had the
  subagent itself as working, since nothing that we read names it. One case.
- **Archiving a chat in the Claude app ends its program, tried the same day:** it left OpsFloor's page within about a second. One case.
- **Not tried:** the approval of a plan, a chat that runs on another machine over SSH, macOS, and the app right after an
  update. Nor the other things that a session can wait for by the [documentation](https://code.claude.com/docs/en/agent-view) (read):
  `sandbox request`, `worker request`, `dialog open`, and an MCP server's request for input, which counts as `input needed`.

## Codex

- **Two programs can share one live chat, tried:** two clients on one [`codex app-server`](https://learn.chatgpt.com/docs/app-server)
  joined the same thread. A message from one was answered in both, at the same time. The command calls itself experimental.
- **Two servers cannot share one, tried:** while one server has a thread open, a second one can list and read it, and gets "already has an
  active writer" when it tries to join. After the first one closes, it can join.
- **A permission prompt can be answered from outside, tried:** both clients were asked, one said yes, and the command ran. The thread's
  status was `waitingOnApproval` until then, which is an active signal for N3T with no hook.
- **Not tried:** whether the Codex app can share its server with us. If not, a thread that is open there can only be read, and its prompts need [a hook](#what-codex-writes-and-whether-a-waiting-chat-can-be-seen).
- **An old `codex` command loses models, tried:** 0.154.0 was refused every GPT-6 model that we tried, Astra 6.3 included. A newer copy on the same
  laptop and account was offered them. So keep the command up to date, on the AWS hosts too.
- **A thread has a link, [tried](#a-chat-in-the-codex-app):** [`codex://threads/`](https://learn.chatgpt.com/docs/reference/commands) and its ID opens it in the Codex
  app. A thread that `codex exec` made may be missing from the app's sidebar.
- **A Claude architect can drive a Codex dev lead by command, read:** `codex exec` starts it, with a model, a folder and a worktree, and
  `codex exec resume` with the ID sends the next message. It has nobody to ask, so an approval is refused at once, and its permissions
  MUST be settled first. The commands and options are in its own help on the laptop. The hand-off itself is not tried (`#0022`).
- **Terry signs Codex in by hand, once for each new AWS host.**

### What Codex writes, and whether a waiting chat can be seen

**Tried on 2026-12-30** with Codex 0.180.0 on the development host, on Linux for ARM, in throwaway chats that a program of ours drove through `codex app-server` or `codex exec`. Each case was seen once or twice. The keeper
ran one `codex exec` chat with a subagent on the laptop too: Windows writes the same files, lines and locks. **The Codex app was tried the same day:** see [below](#a-chat-in-the-codex-app).

| What we want to know | Where it stands | How fast |
|---|---|---|
| **Which threads are open** | A file for each in `~/.codex/thread-writer-locks`, which a running Codex keeps locked. A subagent has its own | 0.1 seconds after the start |
| **A new chat** | A file in `~/.codex/sessions/<year>/<month>/<day>`, from its first message on, and not before | 0.03 seconds after the message |
| **Who started a subagent** | `parent_thread_id` in the first line of its file, with its task's name and a nickname | At once |
| **Whether it works** | `task_started`, and `task_complete` at the end of each turn, a subagent's too | At once |
| **Model and effort** | `turn_context`. The effort is empty when nobody chose one | With the first message |
| **Fast or Ultrafast** | `service_tier` in `thread_settings_applied`: `priority` is what Codex calls Fast. A subagent had that of its parent. `ultrafast` is read in the list of models | With the first message |
| **That it waits for permission** | **Nowhere on disk.** The file has the tool call, as for any command that takes long. Only [two calls](contract.md#a-call-that-asks-by-its-name) say by their name that they ask | |

- **After a kill the lock's file stays, and nobody holds it.** After an end in order it goes.
- **On Windows, reading the lock's file is refused while Codex holds it,** so it can be told without taking it.
- **A program that takes such a lock, for a moment only, can make Codex refuse the thread.** That is a conclusion from "already has an active writer" above. So a reader MUST NOT take it.
- **A thread with no name has its whole first message as its title** in Codex's database `state_5.sqlite`.
- **Codex's log database** notes that some thread's status changed, and not which one or to what. It is no signal.

**Two ways show a chat that waits for permission:**

- **Listening on its server.** A second client on the same `codex app-server` heard `thread/status/changed` with `waitingOnApproval` for a chat that it had never joined, within 0.01 seconds, and was not asked itself. On the laptop such
  a shared server runs, and the app starts one of its own beside it, over a pipe where nobody else can listen (its command line, seen by the keeper). The shared one said nothing about the app's chats, tried.
- **The `PermissionRequest` hook.** It ran 0.01 seconds before the prompt, and names the subagent when one waits. It was given to one chat alone, with its trust check off for that chat. The Codex app runs it too, once it is trusted there.
- **The hook also runs when Codex's automatic reviewer answers,** and nobody needs Terry then. The server never said `waitingOnApproval` for it. The reviewer has a thread of its own, with `guardian` as its source, which is no agent of Terry's.
- **What tells the two apart is the reviewer's own thread, tried on 2026-12-30 on Linux.** When the reviewer answers, a turn of that thread is open when the hook runs, or starts right after, within 0.02 seconds in all tries. When a person is
  asked, there is none. While the reviewer is busy, it answers a second prompt with no line on file.
- **`approvals_reviewer` in the thread's file does not tell them apart.** After a switch it was wrong in both directions. With `auto_review`, the reviewer answered under the policy `on-request`, and the person was asked under `untrusted`.
- **A reviewer whose input gets too large hands the prompt to the person,** after its turn has begun. Tried several times on 2026-12-30 on Linux: that turn failed after 8 ms to 15 s, its `task_complete` had an `error` that is not
  null, and the server said `waitingOnApproval`.
- **The hook does not say when the prompt is answered.** A denial is in the thread's file at once. A yes shows with the output of the call: when the command has ended, or sooner when the call gives back what it has so far, after 30 seconds for an `exec` and 10 for a `wait` (read at 0.180.0). While a person is asked, Codex holds these outputs back, tried on 2026-12-30 on Linux ([the rule](contract.md#a-prompt-for-permission)).

**More of what was tried on 2026-12-30, on Linux:**

- **Codex's terminal program writes `~/.codex/config.toml` by itself,** if there is none: it noted there that it had looked for a screen reader. `codex exec` did not.
- **A chat in the terminal leaves OpsFloor's page as its program ends,** within 0.03 seconds, by Ctrl+C, a kill or the closed terminal.
- **A question to Terry can outlive its turn.** The GPT-6 models ask with `request_user_input_async`. Its output is there at once, the turn ends and the chat is idle, with the question still open. An older model waits inside the turn.
- **A connected tool that asks a person something runs no hook,** and the file has only an open tool call.
- **A subagent's file can begin with a copy of its parent's history,** with a second `session_meta`. The first one is its own.
- **A review can outlive the turn that asked.** That turn ended, the review failed 7 seconds later, and Codex asked nobody, since no turn ran. When one runs at that moment, it asks in that one.
- **Going back to an earlier message in a chat makes a new file for the same thread,** `rollout-<time>-<thread>_<new id>.jsonl`, within 0.02 seconds. The old file is let go of and not written again. The new one names it in `history_base`
  and lacks the older messages.
- **Windows does not say that a file grows while its writer has it open.** Measured with files of our own on GitHub's Windows Server 2025. A reader there has to look again by itself.
- **`/proc/locks` sometimes leaves out a lock that is held,** in 47 of 1.3 million reads and more often under load. `/proc/<pid>/fdinfo` still had it.
- **Codex ties its trust to a hook's whole entry and to its place in the list.** Another path, another time limit, or a hook put in front of it loses the trust, and that hook no longer runs. A new program at the same path keeps it.
- **On Windows, Codex starts each hook through PowerShell** (read in its source). With that start, our hook took about 0.53 seconds with 5.1 and 0.66 seconds with 7.7 on a laptop, and 0.14 and 0.22 seconds on a test host (the middle of 20 runs each,
  measured on 2026-12-30). A build had just ended on the laptop, so its times may be somewhat high.
- **No `command` entry of `hooks.json` starts without PowerShell there,** unless Codex finds none. `commandWindows` is only another text for the same shell. An entry of the type `mcp_tool` starts nothing: it calls a tool of an MCP server that runs already (read in its source at `rust-v0.180.0` on 2026-12-30,
  not tried).

#### Every way in which Codex waits for a person

**All that we found in Codex's source at `rust-v0.180.0` on 2026-12-30,** by going through every place in its core that sends a prompt to the app or the terminal. A prompt that an app shows by itself is not in there. "The file" is what the thread's file has while it waits: a prompt itself is never written.

| Codex waits because | Our hook runs | The file | OpsFloor sees it | Known by |
|---|---|---|---|---|
| **A command needs a yes** by its policy, or wants out of the sandbox | Yes | An open call | Yes | Tried |
| **A running command wants into the network** | Yes | An open call | Yes, by the hook | Read |
| **The model wants to type into a running command** that has more rights | Yes | An open call | Yes, by the hook | Read |
| **A change to files needs a yes** | Yes | An open call | Yes, by the hook | Read |
| **A call of a connected tool needs a yes** | Yes | An open call | Yes, by the hook | Read |
| **The model asks for more access,** `request_permissions` | No | An open call that names it | Yes, by the file since `#0091` | Tried |
| **The same, by a script that has given back output and runs on,** such as for its second prompt after a late answer | No | An open `wait` for that script | Yes, by the file since `#0091`, once the model waits for it. Late when the script does more than ask | Tried |
| **A question that the chat goes on with,** `request_user_input_async` | No | The question, on a line of its own | Yes, by the file | Tried |
| **A question inside the turn,** `request_user_input`, in Plan mode | No | An open call that names it | Yes, by the file since `#0091` | Tried |
| **A connected tool asks for something itself** (an elicitation) | No | An open call | **No** | Tried |
| **A connected app wants to be signed in to again** | No | An open call | **No** | Read |
| **The model suggests a plugin to install** | No | An open call | **No** | Read |
| **A skill needs an MCP server that is not installed** | No | A turn that has begun, and no call | **No** | Read |
| **The model proposes other settings for the chat.** Switched off as Codex comes | No | An open call | **No** | Read |
| **A tool that an app gave to Codex** has not answered. Whether that app asks a person is its own matter | No | An open call | **No** | Read |

- **`request_permissions` is switched off as Codex comes** (`request_permissions_tool`, "under development"), and the Codex app had it on Windows on 2026-12-30. So what the app does cannot be told from Codex's defaults.
- **In Plan mode a model can ask in both ways.** GPT-6 Luna asked with `request_user_input_async` and then slept until the answer, although it was told to use the other one. GPT-5.6 Luna used `request_user_input` by itself (each tried once on 2026-12-30). Outside of Plan mode Codex refuses that one at once.
- **Most of what OpsFloor does not see could be told by the time.** That is built for one case alone, a `wait` for a script that asks by the name of a tool, where the time only says when to believe it ([the rule](contract.md#a-call-that-asks-by-its-name)). `exec` and `wait` give back what they have after a time that is known: what the call asks for, else 30 seconds and 10 seconds, and 1 second more from 10 seconds on. Codex holds them back beyond that only while a person is asked (read), and
  a review does not. So a call that is open for longer would mean that somebody is asked, whatever for, but only after that time, and by a conclusion and not by a signal ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)). It would catch these, all concluded and none measured:
  - **Caught:** a question of a connected tool, a sign-in, and a plugin.
  - **Not caught:** a skill's missing server, since no call is open, and a proposal of settings, since Codex holds nothing back for it. For a tool of an app it depends on whether that app tells Codex that it asks.
  - **Nor for a model without scripts,** whose calls give nothing back before they are done.

#### A chat in the Codex app

**Tried on 2026-12-30** in the app, which calls itself ChatGPT, 26.1218.102019 on Windows, with a Codex 0.180.0-alpha.5.1 of its own. Terry clicked, in one throwaway project.

- **It writes the same files and locks as the command.** A new chat was there within about a second, and its subagent names it as its parent.
- **Its locks stay held while a chat is idle,** a finished subagent's too, for as long as we watched, which was a few minutes. When the app lets go of them is not known.
- **It finds the hooks in a project's `.codex/hooks.json` by itself,** and lists them under Settings, Coding, Hooks. None ran before "Trust all", which also switched them on. A hook in the user's own `hooks.json` is not tried.
- **`PermissionRequest` ran for both prompts,** while the app showed "Needs approval". As a PowerShell script it came about 2 seconds after the command was on file.
- **After "Deny"** the command's end was on file and no `PostToolUse` came. **After "Allow once"** the end came with that of the command.
- **"Approve for me" is the automatic reviewer,** and says "Only ask for actions detected as potentially unsafe". So it can still ask Terry. What the app does then is not tried.
- **The link `codex://threads/` and the thread's ID works.** Pasted into Chrome's address bar, it asked "Open ChatGPT?" and then went from another chat to that one. A click on "Open" on OpsFloor's page did the same,
  tried by Terry that day. Chrome asks each time, unless its box "Always allow" is ticked, which counts for that one address.
- **Its list of chats shows no dot for a chat that has an open question.** Terry, 2026-12-30: "I am in chatgpt app and they don't give dots in chatgpt or codex mode". That chat's question had outlived its turn by almost a day.
- **A chat that began in Codex's terminal program is in the app's list like any other,** seen in Terry's picture on 2026-12-30, with one chat. Nothing in the list set it apart, though its question was still open.
  `codex://threads/` and its ID, pasted into Chrome, opened it.
- **Who wrote to a chat is not on file, as far as we know.** The app had chats open whose `originator` is `codex-tui` and not `Codex Desktop`, read on Terry's laptop on 2026-12-30. So they began in Codex's terminal program, which a person or another agent can use.
  Both kinds had `vscode` as `source` and `user` as `thread_source`. So OpsFloor calls Terry for a question in each of them, also when it was meant for an agent that drives the chat.

**Claude Code's speed** is `message.usage.speed` with each answer in the chat's file. All 10,100 answers that we saw said `standard`, tried on 2026-12-30. What fast mode writes is not tried. The rest is read in
the documentation of [Claude Code](https://code.claude.com/docs/en/fast-mode) and of [the API](https://platform.claude.com/docs/en/build-with-claude/fast-mode) on 2026-12-30:

- **The API's word for fast mode is `fast`.** That Claude Code writes the same into the chat's file is concluded.
- **On the Anthropic API, subscription plans included, fast mode is for Fable 5.2, Opus 5.5 and Opus 5.** Opus 5.6 "runs at standard speed, even though `/fast` shows ON". So the answer says how fast an agent runs, and the setting does not.
- **With fast mode on, new sessions start on Opus 5.5** where the account would start on Opus 5.6. So the model can change with it.
- **It is always paid from usage credits,** also when the plan has room. An agent MUST NOT turn it on without Terry's yes.

## How much of a subscription's week is used

Looked up on 2026-12-30 for `#0090`. Both labs say how much is used, how long the window is or which one it is, and when it starts anew:

- **Codex writes it into each thread's file:** `rate_limits` in the lines `token_count`, with `used_percent`, `window_minutes` (10080 is a week) and `resets_at`. Seen in throwaway chats with 0.180.0 on Linux. The newest line of any chat of the same account counts.
- **Claude Code gives it to a status line command:** `rate_limits.seven_day` with `used_percentage` and `resets_at`, for claude.ai subscribers and only after a session's first answer (read in [its documentation](https://code.claude.com/docs/en/statusline)). Such a
  command is a setting of the user's, so it is Terry's to set up. No other place was looked for.

## Hooks: how an app can say that it waits

Codex's are read, and Claude Code's were tried on 2026-12-29 where the list below says so. No hook seems to be needed to see a prompt in the Claude app
([the table](#can-another-program-see-that-a-chat-in-the-claude-app-waits-for-terry)). Both labs report a waiting agent with no hook: see
`claude agents --json` and `waitingOnApproval` above.

| | Claude Code | Codex |
|---|---|---|
| **Waits for permission** | `PermissionRequest`, at once, and `Notification` with `permission_prompt`, after about 6 seconds | `PermissionRequest`, just before it asks |
| **Asks a question** | `PreToolUse` and `PermissionRequest` on `AskUserQuestion`, and the same `Notification` | No documented event |
| **Is interrupted** | `Interrupt`, from Claude Code 2.1.335 | `Interrupt` |

- **Claude Code's hooks in the Claude app, tried** in the settings of the throwaway folder: `PermissionRequest` ran for a permission and for a
  question, 0.07 to 0.12 seconds after the status was set. `Notification` came 6 seconds later, and not at all for a prompt that was
  gone by then. `Interrupt` ran after a denial too. So the status files are faster than
  `PermissionRequest`, and need no settings. `PreToolUse` came first, but it runs for every tool, whether or not a prompt follows.
- **Codex runs a hook only after somebody has trusted it.**
- **`UserPromptSubmit` in Claude Code is no proof that Terry wrote.** It also fires for turns that Claude starts itself.
- **Codex's `notify` setting on the laptop is taken** by Codex's own computer-use program.

## ACP, the Agent Client Protocol

[ACP](https://agentclientprotocol.com) is an open protocol between a client, such as an editor, and a coding agent. Zed started it. It is
not hosted by the labs: the client starts an adapter as a program on the same machine. All of this is read.

- **The ACP project has an adapter for each,** both under Apache-2.0: one for [Claude](https://github.com/agentclientprotocol/claude-agent-acp) and
  one for [Codex](https://github.com/agentclientprotocol/codex-acp).
- **They sit on the labs' own interfaces:** the Agent SDK for Claude and `codex app-server` for Codex. So they have the same limits, such as one
  writer for a Codex thread.
- **Both list permission requests and subagents** among what they support.

## T3 Code

[T3 Code](https://github.com/pingdotgg/t3code) is under the MIT license. It drives the installed Claude Code and Codex, through the
Agent SDK and `codex app-server`, and other agents through ACP. It does not read text off a terminal. All of this is read, the first part in
its source.

- **Its strength is mixed teams:** an agent of one lab can hand a task to the other, also on another machine over SSH.
- **It has a needs-input status, light and dark, and a choice of font.**
- **Subagents have no place in its sidebar.** A [change that would nest them](https://github.com/pingdotgg/t3code/pull/20976) was closed
  without being merged.
- **Several agents in one chat** was closed as not planned.
- **The trial is parked** (`#0021`): the missing tree answered its main question.

## CodexHost

[CodexHost](https://github.com/BytePioneer-AI/codex-host) 0.68.0 is under LGPL-3.0. All of this is read.

- **It has a tree of threads across machines and labs,** built from who delegated to whom. A lab's own subagents stay out of it.
- **It has group chats across labs and machines.** That makes it the first thing to try for `#0020`.

## AgentPulse

[AgentPulse](https://github.com/jstuart0/agentpulse) shows Working, Waiting, Idle or Error for sessions of both labs, from hooks. It is
small, and its README says that parts of its Windows support are untested. Read, not tried.

## Checkers and language servers

**Tried on 2026-12-29,** on Linux for ARM: one Svelte file, one TypeScript file and one Rust file, with planted mistakes. Versions: TypeScript
7.1.2, Svelte 5.63.1, svelte-check 4.8.2, Oxlint 1.100.0, ESLint 10.17.0 with eslint-plugin-svelte 3.24.1, Cargo 1.101.0.

- **Cargo's `warnings = "deny"`** stopped the build at one unused variable. `CARGO_BUILD_WARNINGS=warn` lets a single command through.
- **Oxlint** found a promise that nobody waits for, `any`, and `==` in the TypeScript file. In the Svelte file it found the `==`, but not the
  promise, nor `{@html}`, which puts text into the page as HTML.
- **ESLint with Svelte's rules** found `{@html}`, and a list without keys. With typescript-eslint it also found the promise in the Svelte file. typescript-eslint 8.79.0 accepts TypeScript only below 6.1 (read).
  ESLint ran from a folder of its own with TypeScript 6, on a project with 7.
- **svelte-check on TypeScript 7** checked no Svelte file at first, and ended with an error that says so. With `contentMappers` in
  `tsconfig.json`, and the package `@sveltejs/ts-content-mapper`, it found all planted mistakes of type and markup but the two that ESLint
  found.
- **TypeScript 7 has a language server of its own,** `tsc --lsp --stdio`. It reported the wrong type, and found a definition.
- **svelte-check 4.8.2 with TypeScript 7 changes an installed file at its first run after an install:** it puts a new
  `node_modules/svelte/types/index.d.ts` in the place of the old one. Windows refuses that with `EPERM` while another program reads the file, tried on
  GitHub's Windows machine. So our install lets it do that once, before any check runs.
- **svelte-language-server 0.19.3** accepts TypeScript 5.9 and 6, and not 7 (read). With 6 in its own folder, it worked on a project with 7.
- **A pre-push hook that formats** makes Git refuse that push, on Windows too: the commits to send are chosen before the hook runs. A hook that
  commits the new format and lets the push go on sends the old one.
- **A pre-commit hook that formats** put the new format into the commit itself, and one push was enough. It left a half-staged file's other
  changes alone, and worked in a worktree. It took 0.6 s for one Rust file, on Windows. A merge did not run it.
- **Prettier 3.10.3 on our own Markdown** changed 134 lines, most of them tables. **rumdl 0.4.4** changed 24. One of those was a space that
  belongs there, at the end of a piece of code, so its rule MD038 has to be off.
- **SQLFluff 4.6.1** formatted SQLite's own words, such as `strict` and `on conflict`. It makes the case of all names alike, by the first one that
  it meets. **PSScriptAnalyzer 1.25.0** formatted a PowerShell function.
- **Not tried:** the linters and language servers on Windows, any of it inside a Claude Code session, and rust-analyzer.

## Chrome, and a tab that nobody looks at

- **Chrome runs the timers of a hidden page about once a minute,** and those of a worker go on. Tried on 2026-12-30 with Chromium 161 on Linux, with six tabs that were hidden for 6 minutes.
  With its clock in a worker, OpsFloor's page noticed silence after 46 seconds there and in Google Chrome 159 on Windows.
- **Chrome can put a tab to sleep to save memory, and the tab then shows what it showed last.** Tried by hand in Chromium. When Chrome does it by itself was not tried.
- **The exception is under Settings, Performance, "Always keep these sites active",** seen on 2026-12-30 in both.

## Terry's own tools

- **localswim** forbids other pages to embed it. Every agentspace host already has its command.
- **swimcoach's** command and token are on the laptop alone, so an agent on AWS cannot report to it directly.
- **localswim pushes its changes, tried on 2026-12-30:** `GET /api/2026-11-10/events` has a heartbeat every 15 seconds. With no board named, it sends a change of
  the `catalog` within about a second after something was written on any board that we wrote to. It does not say which board. The list of boards then has a
  count `needs_input` for each open one. One connection can name one board at most. This page said 100 before, from its code.
- **localswim's address and token on the laptop, read in its `docs/windows-operations.md` by the keeper on 2026-12-30:** `service.json` in
  `%LOCALAPPDATA%\localswim-v2` names a folder with the credentials, which only Terry's Windows user can decrypt. Each cold start makes new ones. There is
  no token that only reads.
- **OpsFloor's board lets the agents' user create a card in Backlog, Ready For Work, Blocked and Needs Terry, and not in In Progress,** tried on 2026-12-30. So a card is made in Ready For Work and then moved.
- **A card in localswim has no address of its own, as far as we found on 2026-12-30.** `/board/` and an ID opens its board.
- **How localswim's API answers, tried on 2026-12-30 by reading, while `#0059` was built:**
  - Each change of a board gives it a new revision, and each revision has at least one entry in the board's activity. There was no gap in more than 30,000 revisions.
  - `activities` needs both `from` and `to`, and `to` MAY be in the future. The view `monitor` names the cards. Only `full` names the comment and the lanes.
  - A cursor is refused with 400 as soon as the board has changed, so a reader of many pages starts again.
  - `boards/<id>?view=lanes` leaves archived cards out. A closed board answers 503, and a wrong token 401.
- **agentspace** plans one page of hosts, holders and costs as its own `#0645`. OpsFloor SHOULD NOT build that twice.
- **agentspace's `agentspace-agents` is no live list, read:** it divides the tool calls of a recording among its agents, afterwards.
- **An SSH connection to an agentspace host can cost money, read:** it starts a stopped host while a lease is live, and it can count as a sign
  of life that keeps the host up. `AGENTSPACE_NO_START` and `AGENTSPACE_NO_PROOF` are its switches against both. agentspace's keeper confirmed it from its docs and
  code on 2026-12-29, and named a gap: a token that is due is sent over a second connection, which counts as a sign of life. An open
  connection alone holds no host up, and Windows hosts count no connection at all. None of this is tried.
