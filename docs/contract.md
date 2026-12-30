# How the parts meet

RFC 2119 keywords; the capitals are load-bearing. For whoever builds a part of OpsFloor. It says where each part has its place, what the parts say
to each other, and why it is that way. The types themselves are in [`crates/opsfloor-core`](../crates/opsfloor-core/src/lib.rs), each with its
own explanation, and `cargo doc --open` shows them.

## A place for each part

| Place | What it holds | Whose |
|---|---|---|
| `crates/opsfloor-core` | The shared types, the interface of a source, the floor, the fake source | `#0046` |
| `crates/opsfloor-claude` | How an agent of Claude Code is named, for the two sources that read its records | `#0046` |
| `crates/opsfloor-claude-sessions` | The source that knows what each session does | `#0006` |
| `crates/opsfloor-claude-details` | The source that knows what a session runs on, and its subagents | `#0048` |
| `crates/opsfloor-codex` | How an agent of Codex is named, what is known of one thread, and the reader of its file | `#0082`, `#0085` |
| `crates/opsfloor-codex-live` | Which Codex threads a running program has open | `#0083` |
| `crates/opsfloor-codex-hook` | The program that Codex runs before a prompt, and what it notes | `#0084` |
| `crates/opsfloor-codex-threads` | The source that knows the agents of Codex | `#0007` |
| `crates/opsfloor-recordings` | What Claude Code and Codex really wrote, cleaned, to test their sources with | `#0047`, `#0081` |
| `crates/opsfloor-localswim` | The source that knows the cards | `#0059` |
| `crates/opsfloor-api` | The API, and the clock of the floor | `#0008` |
| `crates/opsfloor-guard` | The guard before the API | `#0050` |
| `crates/opsfloor` | The program that puts all of it together | `#0051` |
| `web/src/tree/` | The tree on the left of the page | `#0010` |
| `web/src/light/` | The light at the top of the right side | `#0009` |
| `web/src/speed/` | The marks for Fast and Ultrafast | `#0086` |
| The rest of `web/` | The page around both, its connection, and what both share | `#0049`, `#0054` |
| `tools/`, `.githooks/`, and the settings at the root | The commands, the checks and the hook | `#0046` |

- **A story SHOULD change only its own place.** A new crate joins the workspace by its folder alone.
- **A library that a story needs is in the root's `Cargo.toml` already, at an exact version.** Each empty crate names those that its story can be
  seen to need. The story removes that block, and what it did not use. That changes `Cargo.lock`, which is committed with it.
- **A crate of ours that no other one uses yet cannot be in the root's `Cargo.toml`,** since Cargo refuses an entry without a user. The first that uses it adds it there, or names it by its path.
- **An exemption from a rule stands beside the code that it is for,** and not in the root's list.
- **A change of `opsfloor-core` while others build on it** goes to the architect first. The same goes for what the tree and the light share: `App.svelte`, `floor.ts`,
  `live.svelte.ts` and `words.ts` in `web/src`.

## From a source to the page

1. **A source reports** what it knows: everything at its start, then each agent that changed or is gone, and a heartbeat at least every 15 seconds. A source of cards says everything
   again at each change.
2. **The floor keeps** what each source said, makes one agent of it, finds who needs Terry, and says what is different now.
3. **The API owns the floor.** The program makes the sources and gives them to `opsfloor_api::start(sources: Vec<Box<dyn Source>>) -> (axum::Router, Ending)`.
   The API runs them, hands in their reports, and sends each event to every open page.
4. **The page gets everything first,** on each connection, and then each change. So a page that comes back needs nothing from before.

## Two sources, one agent

A Claude session is seen by two sources, and each field has one owner:

| Source | States |
|---|---|
| `opsfloor-claude-sessions` | Of a session: its status and what it waits for, `folder`, `open_url` |
| `opsfloor-claude-details` | Of a session: `parent`, `project`, `title`, `model`, `effort`, `speed`, `commands`. Of a subagent: everything, its status and `folder` too |

A new session gets a second for its first status, since its file came up to 0.6 seconds before that on Linux. After that it is `unknown`.

A Codex agent is seen by one source alone, `opsfloor-codex-threads`, which states all of it ([its rules](#the-agents-of-codex)).

An agent's `ticket` comes from no source of agents. The floor takes it from the cards.

- **The parent of a session is the session that started it,** as the lab's record says (`#0056`). A starter that does not run is still named by its child. So `parent` can hold the ID of an
  agent that is not on the list, and a client MUST still show the child: a session at the top, a subagent under its `session`.
- **An agent's ID is made from its lab and the lab's own ID.** So both sources name the same agent, on every machine and after every start, and
  neither has to know of the other. Both MUST name it with the functions in `opsfloor-claude`.
- **A source always reports all that it knows about an agent, and never a part.** The floor keeps what each source said apart. So neither can
  overwrite the other, and a source takes something back by leaving it out.
- **An agent is on the list once a source states its status.** What another source said before that waits. So the order does not matter, and a
  title that is still in the records does not bring back a session that has ended.
- **Two sources SHOULD NOT state the same field.** If they do, one that reports beats a silent one, and then the first name in the alphabet wins.
  For a parent, what a person set beats what OpsFloor knows, and that beats the lab's record.
- **A subagent's facts name its session,** and it is on the floor only while that session is. Its parents do not count: one of them can end before
  it, a record can name none, and two can name each other. The page gets the session too, so it can place a subagent whose parent has left.
- **A subagent leaves with its session.** The floor then forgets what was said about it, so that it does not come back when the session does. While a
  session is shown as `ended`, its subagents are `ended` too.
- **Claude Code never records the end of a subagent whose session was killed.** So `opsfloor-claude-details` MUST NOT take a missing end for a sign of
  work:
  - Whenever it reads the records anew, after its own start or later, a subagent with no recorded end counts as running only if its files were
    written since the session's present program started.
  - It MUST NOT report a subagent as working while the session has no program.
- **After `/clear`, a background subagent goes on under the new session.** Tried on 2026-12-29 (`#0048`). It leaves the list with the old session, and
  `opsfloor-claude-details` reports it again under the new one.
- **`opsfloor-claude-sessions` MUST report a session as gone only when its program has ended or goes on with another session,** as after `/clear`, and never because a file is missing or cannot be read
  for a moment. It MUST NOT leave such a session out of a `Snapshot` either. The floor would forget the session's subagents, and they would stay away
  until the other source has something new to say about them.
- **A field that no source states is `null`.**
- **`speed` is `standard`, `fast` or `ultrafast`, the same for every lab.** Each source puts its lab's word into one of these. A word that it does not know, or none, is `null`, and MUST NOT become `standard`.
- **`opsfloor_core::project::of_folder` says which project a folder belongs to, and every source MUST ask it.** One project MUST NOT show up under two names. It is the one part of `opsfloor-core` that reads the disk, so a source calls it where waiting is allowed.

## The agents of Codex

What Codex writes, and how we know it, is in [existing-tools.md](existing-tools.md#what-codex-writes-and-whether-a-waiting-chat-can-be-seen). A **thread** is what Codex calls a chat. A subagent has a thread of its own.

### Which threads are agents

| Thread | On the list? |
|---|---|
| **A chat** | While a running program holds its lock, idle or not |
| **A subagent** | While its program holds the lock **and** it is in a turn. It leaves when the turn is over, as Claude's do, and comes back with its next one. One that still has an open question stays |
| **One that Codex runs for itself,** such as its automatic reviewer | No |
| **A lock that nobody holds** | No. Its program is dead, whatever the thread's file says |
| **A lock with no thread's file** | No. A new chat has its file from its first message on, so it comes then. `.coordination.lock` is no thread at all |
| **One whose file is there and cannot be read** | Yes, as a session that is `unknown`, so that the light names it. When its first line is only not whole yet, it waits for the rest |

- **A held lock says that a program has the thread open, and not that it works.** The app keeps the locks of idle chats and of finished subagents for minutes at least.
- **OpsFloor MUST NOT take a lock, not for a moment.** Codex would refuse the thread.

### What an agent of Codex has

`opsfloor_codex::thread::Thread` holds what a file says, and `Thread::facts` makes the agent of it by this table. So `opsfloor-codex-threads` adds only what the last two rows say.

| Field | Comes from |
|---|---|
| **Its name in OpsFloor** | `opsfloor_codex::agent`: the lab `openai` and the thread's ID. That is enough for a subagent too |
| **`session`, `parent`** | `session_id` in the first line is the thread at the top, for a subagent of a subagent too, and `parent_thread_id` is the one that started it. A subagent's file can go on with a copy of its parent's lines, a first line of the parent too, and nothing of that copy counts |
| **`status`** | `working` while its last turn has no end on file and [the thread was not opened again since](#a-thread-that-was-opened-again), and `idle` otherwise. `waiting` for an answer while a question is open, **also when its turn is over:** newer models ask and end their turn (tried by `#0081`) |
| **`title`** | The name that somebody gave the thread. Without one, what Codex takes for its title: the first line of its first message, cut to a row, and for a subagent the name of its task |
| **`speed`** | `service_tier`: `default` is `standard`, `priority` is `fast`, `ultrafast` is that. Often there is none, and then it is `null` |
| **`project`** | The folder, by `opsfloor_core::project::of_folder`, as for Claude's agents |
| **`commands`, `owner`** | Not known, so `null` |
| **`open_url`** | `codex://threads/` and the ID, for a subagent that of the thread at the top. A link that a subagent shares with its session is the session's for a card that is signed with it |
| **`waiting` for permission** | The hook, see below. The file says nothing of it |
| **`prompts_unseen`** | The hook, see below |

- **A name is not in the thread's file.** It is in `session_index.jsonl` in Codex's folder, where the last line about a thread counts (tried on 2026-12-30 with 0.180.0 on Linux). `opsfloor_codex::names` reads that text, and `opsfloor-codex-threads` MUST watch that file too.
- **A missing `~/.codex` is a computer without Codex.** The source then reports an empty `Snapshot` and its heartbeats, and MUST NOT make the light stale. One that is there and cannot be read is silence.

### A thread that was opened again

Codex writes nothing when it opens a thread. So a chat that was killed in a turn, and is open again, has a turn without an end on file until its next message (tried by `#0081` on
2026-12-30). It MUST NOT show as `working`, nor call for a prompt that is gone.

**The rule: a turn that began before the thread was last opened is over, and so are its open calls and its prompts.** `opsfloor_codex::opening::Opening` finds the moment, and
`Thread::end_turns_from_before` ends the turns. `#0007` MUST ask both after each read, since a reader knows the lines alone. The first of these that is known counts:

| `#0007` knows | A turn is over when it began before |
|---|---|
| **When the thread closed** | That moment. Every turn on file by then is over |
| **When it was opened,** and not that it closed | 2 seconds before the report of that. A new chat's first turn begins about 0.02 seconds after its lock. The report comes 0.1 seconds later, and up to about 1.1 seconds on Windows, when a program that runs already opens a chat whose lock file was left behind (1.06 measured by `#0083` on 2026-12-30) |
| **When the program began that holds the lock,** since OpsFloor itself started later | That moment |

- **When another program takes a thread over, both reports come at once,** and its first turn can have begun just before them. So the moment is never later than 2 seconds before the report of
  the opening.
- **It holds for a reviewer's thread too,** by its own moment and by that of the thread that it answers: a review from before the chat was opened again answers no prompt.
- **An open question is not ended by this,** since nobody answered it. [Its own rule](#a-question-to-a-person) says when it is over.
- **`Thread::can_wait_for` says whether a noted prompt can still wait:** only when the thread is in a turn that began before it.
- **Known gaps, both only when OpsFloor started later than the program that holds the lock.** On Windows nobody says which program that is, so a turn that was broken off looks open until the
  chat's next message. And so it does on every system when that program was running already before the turn began, such as an app that opened the chat again after another program was killed.

### Who fills what

| Part | Fills it | Uses it |
|---|---|---|
| `Thread` with its rules, `Opening`, `names` | Done, `#0082` | `#0085`, `#0007` |
| `read::open`, which gives a `Reader` for a file | Done, `#0085` | `#0007` |
| `opsfloor-codex-threads` | Done, `#0007` | The program, since `#0089` |

- **`Reader::read` gives the whole `Thread` as all lines so far say it,** and reads only what is new. `Reader::is_over` says whether a prompt that the hook noted has been answered. What a line means is known in the reader alone. It takes a question out of `Thread::questions` when that is over, by [the rule below](#a-question-to-a-person).
- **`#0085` MUST fill the turns with `Thread::begin_turn`, `Thread::end_turn` and `Thread::fail_turn`.** They know which turns to keep.
- **`#0007` MUST take what opens a reader as a value, `read::Open`.** Its tests then give it made-up threads, and it needs nothing of `#0085`.
- **A `Reader` waits for the disk,** and a long thread can have 100 MB. So it MUST run where waiting is allowed, and MUST NOT hold up the heartbeat.

### A prompt for permission

The floor needs two things of `opsfloor-codex-live` and `opsfloor-codex-hook`, whose interfaces are their own:

- **Of the first:** which threads a running program has open, each change of that, and whether it can see it at all.
- **Of the second, for each prompt and each turn's start:** the thread that waits, a subagent's own when it is one, and the moment. The turn's ID is in what Codex gives the hook (tried on 2026-12-30), and SHOULD be noted. **It does not settle alone which turn a note belongs to:** a script that a call left in the background goes on when its turn is over. When it asks during a later turn, Codex names the turn in which the script began (seen live on 2026-12-30). `Reader::is_over` knows that: a named turn that ended before the note counts for nothing, and then the turn that was open at that moment does.

A noted prompt that is still open (`can_wait_for` is `true`, and `is_over` is `false`) is Terry's, unless Codex's reviewer answers it. `asks_a_person_since` in `thread` holds that rule, as `#0084` tried it on 2026-12-30:

| Codex's reviewer for that very thread | The agent is |
|---|---|
| **Was in a turn at the note's time,** or began one within 1 second after it | Not `waiting` for `permission`, also when the prompt stays open for long: an allowed command does |
| **Neither, or there is none** | `waiting` for `permission` |

- **A turn of the reviewer that failed for good does not count,** since Codex then asks the person. That happens when a prompt is too large for the reviewer. Its turn begins as any other and ends at once or
  many seconds later (between 8 ms and 15 s in our tries), and its `task_complete` has an `error` that is not `null` (`context_window_exceeded`). Tried several times on 2026-12-30 with 0.180.0 on Linux, and 19 other turns of reviewers ended without that field. `Turn::failed` says it.
- **An error after which Codex reviews once more, up to three times in all, leaves the prompt to the reviewer** (`Failure::TriedAgain`), and the reviewer's next turn decides, also when that is in another thread. Read in Codex's source at 0.180.0 on
  2026-12-30, not tried. These are `rate_limit_exceeded`, `flex_unavailable`, `server_overloaded`, `policy_capacity_unavailable` and `internal_server_error`. And there are four with the status that the server gave, when that is none, 408, 429 or 500 to 599:
  `http_connection_failed`, `response_stream_connection_failed`, `response_stream_disconnected` and `response_too_many_failed_attempts`.
- **Every other error counts as failed for good, an unknown one too.** After most of them Codex refuses by itself and asks nobody, so the light can then be yellow for nothing, until the next output or the turn's end. A prompt that nobody sees would be worse.
- **Once a review has failed for good, `Reader::is_over` MUST be asked with the end of that turn as `asked_at`,** and not with the note's time. While the reviewer is at work, Codex does not hold outputs back, so one that came then says nothing. So a source MUST go by these steps for each note, and MUST NOT ask
  `is_over` before the first one gave a moment:
  1. `asks_a_person_since(asking, note, threads)`, with all threads that are known. `None` means that the reviewer answers it.
  2. `can_wait_for` and `is_over` with the moment that it gave.
- **A review can outlive the turn that asked,** when a script in the background did. When it fails for good, Codex asks the person in the turn that runs at that moment, under the ID of the one before, and asks nobody when none runs. So step 2 looks at the
  turn that is open now, and not at the one that the note names. Tried on 2026-12-30 with 0.180.0 on Linux: a turn that had begun 0.2 seconds or more before the review's end was asked in 9 of 9 chats, a few milliseconds after that end. When no turn ran at the
  end, nobody was asked in 8 of 8, also when the next turn began only 8 ms later.
- **Known gap: a very long command can be asked in the next turn, although its review failed before that turn began.** Codex reads the whole command before it looks which turn runs, and for one of around a megabyte that took 0.5 to 0.7 seconds. When the old turn ended
  and the next one began in that time, the light was calm for the whole wait (tried on 2026-12-30 with 0.180.0 on Linux). A rule for it would make the light yellow for nothing with every shorter command, for up to 20 seconds in our tries.
- **So the answer for a note can change until the reviewer's turn has ended:** first the reviewer answers it, and then the person has to. A source MUST go through the steps again after each read of the reviewer's file, and MUST NOT drop a note while the reviewer answers it.
- **Another review of the same thread that was open at the note's time and did not fail still counts.** Nothing on file says which of the two the note belongs to.
- **The reviewer has a thread and a file of its own,** with the source `guardian` and the waiting thread as its parent. That is the subagent's own thread when a subagent asks. So the source MUST read those threads too, and MUST NOT report them.
- **A source SHOULD wait that second before it reports a call,** so that the light does not flicker at each prompt that the reviewer answers.
- **A reviewer's `Thread` holds all of its turns,** and any other one the last 16 and the last one of a person. An allowed command can run on while the reviewer answers many others, and it MUST
  NOT become a call by that.
- **`approvals_reviewer` in the file MUST NOT be used.** After a switch it was wrong in both directions.
- **`codex exec` answers by itself** (`answers_itself`), so such a thread never waits for permission.
- **A question that waits and a prompt at the same moment** are one call, for `permission`.
- **Known gaps:** a connected tool (an MCP server) that asks a person runs no such hook, and [neither do some others](existing-tools.md#every-way-in-which-codex-waits-for-a-person). Our own hook gives up after 3 seconds and leaves no note then. Only an input or a disk that hangs should take so long: a release build read a command of 4 MB in about 0.1 seconds with four busy programs on each core (measured on 2026-12-30 on Linux and on GitHub's Windows). And a prompt that comes while a review runs counts as reviewed, also when the reviewer was switched off in between.
- **A prompt is over with the output of the call in which Codex asked,** and at the latest with the turn that was open when it was asked. While a person is asked, Codex holds back the output of each `exec` and `wait` of that thread (read in its
  source at 0.180.0, and tried on 2026-12-30 on Linux). So such an output that comes after the prompt says that nothing waits anymore. It comes at once after a denial. After a yes it comes when the command has ended, or when the call gives
  back what it has so far: 30 seconds after an `exec` began and 10 seconds after a `wait` did, unless the model asks for another time (read).
- **A prompt that is still open when that turn ends is refused by Codex itself** (tried once on 2026-12-30 on Linux): the server said that the thread is idle, and the command ended as `declined`. While no turn runs, a script in the background asks nothing (read, and tried once).
- **An output does not count that can have been on its way before the prompt was shown,** so `Reader::is_over` goes by these: the output of another call that was open at the same moment ends nothing alone, nor one within half a second
  after the note, since Codex shows the prompt only when the hook has ended. Nor does one in another thread's file, such as a subagent's: each thread holds back its own.
- **What cannot be told:** with two prompts side by side in one call, nothing on file says that the first one was answered until both are. Even the end of the first command is written only then (tried). So both stay open until the last
  answer, and the agent does wait until then. When the answer comes and the call goes on for long, `waiting` lasts until its output.
- **Known gaps of this rule:**
  - **A review that ends without an error and is still tried again:** Codex does so when it cannot read the reviewer's answer, or when what is allowed changed meanwhile (read). If the next attempt is then too large for the reviewer, the
    person is asked and the light stays calm. Nothing on file tells it apart. It takes two rare things in a row.
  - **A review that begins afresh in a chat that was compacted** (read): the light can be yellow for nothing until the next output that is held back.
  - **Another program's `PermissionRequest` hook that is slow** makes the half second too short. Codex waits for all hooks before it shows the prompt, so an output from that time can end the note too early.
  - **An `exec` or `wait` that Codex refuses for its form** gets its output at once, also while a person is asked (read). It ends a note that is open.
  - **"Approve for this session"** makes Codex run the hook again for each such command, and ask nobody (tried once). So the light is yellow until the next output that is held back, which is as long as that command runs. Its own end is on file no
    sooner than that output.

#### A call that asks by its name

**The model can ask for more access than its sandbox gives, with the tool `request_permissions`, and no hook runs for that** (read in Codex's source at 0.180.0, and tried on 2026-12-30). The Codex app on Windows asked Terry so on that day, and the light stayed calm. So the
file tells it: `Thread::asking` holds each such call that is open, and a source MUST treat one as it treats a note of the hook, with the call's time as the note's.

**A question can keep a turn waiting in the same way,** by the tool `request_user_input`, which Codex 0.180.0 offers in Plan mode (read, and tried on 2026-12-30). The same list has it as `Asks::Question`, and such an agent is `waiting` for an `answer`. The rules below are for both, where they do not say otherwise.

- **It is open from its line until its first output, or its turn's end.** The line is there 5 to 15 ms before Codex asks. While a person is asked, Codex holds the output back, and it came within 2 ms of a yes, a no and Esc (tried on 2026-12-30 with 0.180.0 on Linux). In the Windows app the output came with
  the click too, and said only that the script still runs.
- **Codex's reviewer answers a call for more access too,** and its turn began 6 ms after the call. A question it never answers. A script can do other things before it asks, and it can ask several times, so `access_asks_a_person_since` decides here: every review counts that began while the call is open, and one that failed for good is enough for a call to Terry, also when another one passed. That lasts until the next output, since no line says which prompt a review was for.
- **The policy of the turn that asks MUST be used,** from its own `turn_context`, since it can change with each turn. Under `never`, and under a `granular` one whose `request_permissions` is `false`, Codex refuses at once and asks nobody. Such a call is not in `Thread::asking`. A policy that is not known counts as one that asks. No policy keeps Codex from asking a question.
- **A script goes on when its call has an output.** That output then begins with `Script running with cell ID …`, and the model calls `wait` with that ID. Codex writes it with the first answer when that takes longer than the script's own time, 30 seconds unless the model asks for another one, and
  a second prompt opens at the same moment (tried). So while a script asks by its name, each `wait` for it is in `Thread::asking` too, also after another "still running" and in a later turn. A `wait` for any other script never is. `sure_after` says how long such a call MUST be open before it counts:
  - **No time,** when all that the script does with tools is to ask. After an answer it can then only ask again or end, and the next `wait` is over in some milliseconds. The light for the second prompt came on 1.7 to 1.8 seconds after it (tried): the model needs most of a second to call `wait`, and a call waits a second as any other.
  - **The time of the `wait` itself,** when the script uses other tools too, or a timer. It may be at work, and only a `wait` that is held back beyond its time says that a person is asked. That is the time that the model asks for, else 10 seconds, and one more from 10 seconds up (read). OpsFloor adds its usual second. So the light for a second prompt came on 3 seconds after it with a
    `wait` of 1 second, and 33 seconds after it with one of 30 (tried). One model asked for 60 seconds, was answered after 20, and the light stayed calm for all of that prompt. It cannot be sooner without yellow for nothing after a late answer, for as long as the script works: the file has a command of the script only when that has ended.
- **A newer model uses the tool inside a script, and the reader looks for that in the code of the script.** A call counts, and so does the tool handed on: under another name, taken out of `tools`, or given to a function. GPT-6 Luna wrote `const p = tools.permissions__request_permissions` by itself. A name in a text, a comment or a pattern MUST NOT count, nor a
  look at whether the tool is there: models do look for the tool by its name before they use it. A model without scripts makes a call of its own, `request_permissions` in the namespace `permissions`
  or `request_user_input` in `message_user` (read, and not tried, since we met no such model).
- **A source SHOULD wait a second before it reports one,** since Codex can refuse it at once: a call in a wrong form, or a question outside of Plan mode. That took up to 0.17 seconds (tried).
- **A question that goes on without an answer after a time** ends with the output, as any other. Codex 0.180.0 has a field for that time (`auto_resolution_ms`) and always leaves it empty (read), so it was not tried.
- **The hook and the file can tell of one wait.** The thread is `waiting` once, for as long as either says so, and for `permission` when it waits for an answer too.
- **`prompts_unseen` stays as it is.** It is about the hook, and these calls need none.
- **What cannot be told:**
  - **When inside its script a call asks.** So the agent is `waiting` from the line on, also while the script still does something else first, and after the answer until the first output if it goes on. That output comes when the script ends or its time is over, and the model picks that time: the light was yellow for nothing for 20 to 50 seconds after a
    yes when the script went on with commands (tried). It is not limited, since a model can ask for two minutes and more.
  - **Whether the script gets there.** One that asks only under some condition counts as one that asks, until its output.
- **Known gaps:**
  - **A script that asks while no `wait` for it is open.** The light stays calm until the model waits for it, which was about a second in all our chats. If the model does something else first, or ends its turn, it stays calm for that long. [The list of all waits](existing-tools.md#every-way-in-which-codex-waits-for-a-person) has it.
  - **A name that the script puts together,** or takes from the list of all tools, as in `tools[one.name](…)`. No model wrote that in our chats.
  - **A policy that somebody changes inside a turn that runs.** Codex goes by the new one, and may not write it (read, not tried).

### A question to a person

`Thread::questions` holds each question that is open. `#0081` tried on 2026-12-30 what begins and ends one, with 0.180.0 on Linux, and the reader of `#0085` MUST go by it:

| The model | A question is open from | Until the first of these in the same file |
|---|---|---|
| **A newer one,** which asks and goes on or ends its turn | Its `AgentMessage` with the `delivery` `async` and a list `questions` that is not empty. The question's ID is the `call_id` | A later `UserMessage`, or a `turn_aborted` of the turn that asked |
| **An older one,** or any in Plan mode, which waits inside its turn | The call that asks | The call's output, or the end of its turn. A next turn's beginning is that end too, when none is on file |

**`Thread::questions` has the first row alone.** The second one is in `Thread::asking`, since a call decides about it: [see above](#a-call-that-asks-by-its-name).

- **`delivery` alone is no question.** A second tool, `send_message_to_user_async`, writes the same kind of line for a message that wants no answer, and that one has no `questions` (read in Codex's source at 0.180.0 on 2026-12-30, not tried).
- **For a newer model, the start of the next turn MUST NOT end a question,** since a message can come inside a turn that runs. The call's output MUST NOT end it either: it is there at once, says `accepted`, and is no answer.
- **OpsFloor does not claim that a question was answered.** Codex does not say whether it was answered or dropped, so all that is known is that it is over.
- **No line marks a question whose chat was closed.** The chat leaves the list, and its question with it. When the chat is opened again, the question counts again.
- **A wait inside the turn ends with that turn.** Esc ended both at once. A chat that is killed while it waits never writes the output, and was idle when it was opened again (each tried once on 2026-12-30 with 0.180.0 on Linux).

### Prompts that nobody would see

A source sets `prompts_unseen` on an agent when it knows that a prompt of it would not be noticed. For Codex:

- **A chat is judged by the last turn that a person's message started** (`Thread::last_turn_of_a_person`): when the hook has noted no turn of that chat at or after the beginning of that one, it is not set up, not trusted or off. `Thread::misses_prompts` holds the rule. The hook does not run at the start of a turn that a subagent's answer began (tried by `#0084`).
- **Any note of a turn of that chat since then will do, and not only that turn's own.** A person who writes into a turn that a subagent's answer began makes a new note.
- **The hook deletes a prompt's note only when a note of an earlier turn of its thread came after it, and every note after 30 days.** So a note that is there says nothing about whether the prompt still waits. A note that is gone was over, but for a clock
  that was set back.
- **It is `true` while the chat is in a turn,** of a person or not. An idle one cannot ask.
- **A subagent is judged by its chat,** and it is `true` while the subagent itself is in a turn.
- **It is `false` for a thread that answers its prompts by itself.**
- **The note comes after the turn's first line in the file.** In a chat of five turns it came 2.36 seconds after it for the first turn and 0.01 to 0.16 seconds for the others, and never before it
  (tried on 2026-12-30 with 0.180.0 on Linux). So the source SHOULD wait 5 seconds after a turn's beginning (`HOOK_SPEAKS_WITHIN`) before it says `true`, or the light flickers.

## Cards, calls and the light

The types are in [`card.rs`](../crates/opsfloor-core/src/card.rs) and [`light.rs`](../crates/opsfloor-core/src/light.rs). A **call** is something that cannot go on without Terry.

### What a source of cards reports

- **It names itself with `SourceInfo::of_cards("localswim", "localswim")`,** the name of the source, and what a person calls the service. It has no machine, so its silence is not told as the
  silence of one.
- **It has one report, `Report::Cards`,** with every card that an agent works on or that needs Terry, on every open board. It is sent at the start and at each change, and it replaces
  everything from before. A card that is not in it calls nobody.
- **It MUST NOT send that report when it could not read all of it,** such as one board out of ten. It then sends nothing, no heartbeat either, and is silent after 45 seconds.
- **Each card is a `CardFacts`:**

| Field | Holds |
|---|---|
| `card` | Its board with ID and name, its number (`CardNumber::new(54)` is `#0054`), its title, and its link. For now that is the link of its board |
| `worked_on` | The signature of each agent that works on it: the link, and when it was signed. Empty when the work is over |
| `call` | `None`, unless the card is in a lane for that |
| `call.what` | What Terry has to do, as an agent wrote it. `None` when nobody did or the call has no words. It MUST NOT be an empty text or the card's title: the page falls back on the title by itself |
| `call.signed` | The link that the agent signed with that calls. `None` when no signature counts |
| `call.since` | When the card came into the lane |

- **Which signature counts is the source's to read,** by `docs/signing-a-card.md` (`#0058`): when two agents signed, when one is broken, and when the call has none but the card does. The floor never
  decides that.

### What the floor makes of it

- **It finds the agent by the link alone,** compared letter by letter with the agent's `open_url`. It MUST NOT guess. When no agent has the link, or when two have it, the call has no agent.
- **A card whose agent is not known is still a call.** With a link it still has its "Answer", since the link opens the chat all the same:

| `agent` | `answer_url` | It means | The page offers |
|---|---|---|---|
| There | There | The agent is in the list | "Answer" |
| There | `null` | The agent is in the list, and its chat has no link | Nothing to click, unless there is a card |
| `null` | There | Somebody signed who is not in the list | "Answer" |
| `null` | `null` | Nobody signed | "Open card" |

- **An agent that waits at a prompt and has a card in the lane is one call.** It has both `card` and `waiting_for`, and the first of both moments. An agent with two such cards is two calls.
- **A call keeps its `id`** when the agent's card comes after its prompt, and when one of the two is over before the other. So a page can leave an entry where it is.
- **A subagent that waits is answered in its session,** so `answer_url` is then the link of the session. Claude's records do not name such a subagent, and show its session as waiting.
- **An agent's `ticket` is the card that it signed last,** by `worked_on`. A card that it only calls with is not its ticket.

### When the light is on

| Is a call known? | Can OpsFloor see everything? | `state` | The page says |
|---|---|---|---|
| Yes | Yes | `on` | Who needs Terry |
| Yes | No | `on` | The same, and that there may be more |
| No | Yes | `calm` | Nobody needs Terry |
| No | No | `unknown` | What OpsFloor cannot see. It MUST NOT look calm |

**OpsFloor cannot see everything** in two cases, and the light says which:

- **`gaps`: a source is silent.** Each gap says whether the agents or the cards are missing, on which machine or in which service, and when it last reported.
- **`unclear`: an agent is `unknown` although its source reports,** such as a session whose file cannot be read. It may wait, and nobody would know. The agents of a silent source are not in here,
  since the gap stands for them.

**`prompts_unseen` changes none of this.** It names each agent that OpsFloor sees and whose prompts it would not notice, by what a source says of it.
- **The state stays as it is,** `calm` too, by Terry's decision of 2026-12-30 ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)). So the page MUST say in words which agents these are, where nobody has to click or point to read it.
- **The calm light then says "As far as OpsFloor can see." too,** since it cannot promise more.
- **The page counts chats, and not agents.** A subagent's prompts are answered in its chat, so both together are one chat, which names the subagent.
- **What to do about it stands by lab,** in `guides` in [`web/src/light/missed.ts`](../web/src/light/missed.ts). A lab without a line there gets a sentence that only says what does not run.
- **An agent is in one of the lists at most.** One that is `unknown` is in `unclear`, one of a silent source is in neither, and one that has ended is in none.

More on the table:

- **Terry decided the second row** on 2026-12-30: a known call wins over a silent source.
- **What a silent source said is not known anymore.** So its own calls are over with it, and come back with their old `began_at` once it speaks again. A card's call keeps its agent while the
  agents are silent.
- **A source that has never reported is silent,** and so is one that is not there at all. Its gap then has no `seen_at`. It has no `name` only when
  OpsFloor has no source at all for what is missing.
- **The program has all four sources since `#0089`:** the two of Claude Code, `opsfloor-codex-threads` and `opsfloor-localswim`. Without a localswim, that one is silent from the start, and the light cannot tell. Without Codex, its source reports
  that there are no agents, and the light can be calm. A `CODEX_HOME` that names a file is a gap for good on Linux (tried on 2026-12-30). Windows was not tried.
- **The light comes whole:** `state`, `calls`, `gaps`, `unclear` and `prompts_unseen` are one value, in the `snapshot`, in a `light` event at each change, and at `GET /api/v1/light`. So a page never has a call without its state.
- **An agent needs Terry when a call names it,** also when it is idle. The tree MUST go by the calls, and not by the status `waiting` alone.
- **A page that has lost OpsFloor shows the light as not known,** whatever it said last.

## A drill

- **`opsfloor_api::start_drill` does what `start` does,** and tells every page that this is a drill. The page's header then says so the whole time.
- **It gives no way to silence a source.** That is the program's (`#0060`), around the sources that it gives to the API. It MUST NOT silence one without `start_drill`.
- **The program is started for it with `--drill`.** `--silence <source>` and `--speak <source>` then give the orders from another window ([how](../crates/opsfloor/README.md#a-drill)).
- **They go to `POST /drill`,** with a list of `{ "source", "silent" }`. It is there only in a drill, and it is no part of the API: it is not under `/api`, not in `openapi.json`, and the page never
  asks for it.
- **A silenced source MUST send nothing at all,** no heartbeat either. The 45 seconds and the caution tape are then the real ones. When it speaks again, it MUST report everything first, since what it
  held back is lost otherwise.
- **It works for every kind of source,** since those of cards and those of agents have the same interface.

## Silence

- **The floor notices it, and the API calls the floor at the right moment.** The floor says when that is, so nothing asks on a timer. A source
  never has to notice that it is silent itself.
- **After 45 seconds without a report, a source's agents are `unknown`.** Only those whose status it stated: a session keeps its status when the
  source of its title hangs. Its number of commands turns `null`, since an old count would be a guess. An old title stays.
- **A machine says whether all of its sources report.** Without that, an empty list would look calm while nobody is watching.
- **A source counts as reporting from its first `Snapshot` on.** What comes before that counts for nothing, a heartbeat too, since nobody knows
  yet what the source has not seen.
- **A source that starts again reports everything first.** Who is not in it has ended meanwhile.
- **A source's error MUST NOT hold a title, a folder or any text of a chat,** since the API writes it into the log as it is. The same goes for the text of
  a panic.
- **Nobody starts a source again that has ended with an error.** The API MUST log the error, and the source's
  agents turn `unknown` after the 45 seconds, as with any silence.
- **So a source MUST get over by itself what it can get over,** such as a lost event or a folder that is gone for a moment. It then reads
  everything again and reports a `Snapshot`, which it MAY do at any time. It MUST end only when it cannot go on.
- **A system that has no file watch left is no reason to end.** The source tries again at least every 15 seconds and sends nothing meanwhile, so that its
  agents turn `unknown`. It says in the log why, once, and again when it works.
- **When `opsfloor-claude-sessions` falls silent** (`#0055`): when Claude's folder is missing, refused or cannot be listed, and when a running process has a status file
  that nobody can read or name. It sends no last word before that, and never ends by itself: it tries again in the same way.
- **One session that it knows and cannot read is `unknown`,** while the others stay right and the source goes on reporting. The light then names it in `unclear`.
- **Time is measured with a clock that nobody can set.** The one that people read is only shown.
- **An agent says since when it waits,** as far as OpsFloor saw it. When its source falls silent and it still waits after that, the first moment
  stays.

## The guard and the page

`#0050` builds the guard, and `#0049` the page. This is what each can count on:

- **The secret is a cookie that the browser keeps.** It MUST be `HttpOnly` and `SameSite=Strict`. The page's code neither sees it nor sends it: the
  browser adds it to each request, that of an `EventSource` too.
- **The page's address is `http://opsfloor.localhost:8822`,** and the guard takes no other `Host`. A cookie does not depend on the port. So at `127.0.0.1`
  the browser would hand it to every other local server that Terry opens.
- **The browser gets the cookie from a file on the laptop** that Terry's user alone can read. OpsFloor opens that file in the browser, and its form
  sends the secret to `/open`. The secret stays the same when OpsFloor starts again, so an open page and a bookmark go on working.
- **On Windows, OpsFloor's own folder MUST be in the user's `AppData\Local`,** and not `AppData\Local` itself. The secret's protection rests on that.
- **The page MUST NOT give an order while it loads,** since a link on another website may open it. An order needs a click.
- **When a request is refused, the answer is a `Problem`,** as JSON, and says what a person can do.
- **Three more answers are a `Problem`,** and are not in `openapi.json`: 404 for an unknown path under `/api`, 405 for a method that a path does not have,
  and 503 when the floor's own loop is over or does not answer within 3 seconds. When it only hung, it comes back by itself. When it is over, only a new
  start of OpsFloor helps. The answer cannot tell which it is, so it names both.
- **An `EventSource` does not show that answer.** So after a connection that failed, the page MUST ask `GET /api/v1/agents` once to learn why, and then
  say what to do.

### The two sides of the page

- **The tree is on the left, and the light at the top of the right side.** In a narrow window the light is above the tree. `App.svelte` puts them there, and gives both all that they need.
- **Each has a folder with its own component, words and tests:** `web/src/tree/` and `web/src/light/`. What each gets, and what they share, is in
  [the page's README](../web/README.md).
- **"Needs Terry" is yellow everywhere,** by Terry's decision of 2026-12-30. The color is in `App.svelte`.
- **A call whose source went silent says "May still need you",** and has no yellow. The page keeps its entry, since a call that went away would look answered.
- **An entry with no link says "Cannot be opened here",** and where its agent runs.
- **A notice of the page MUST NOT move what somebody may be about to click.** That of a lost connection lies over the end of the window. One notice does not keep to this yet: that a machine does
  not report stands above the tree and pushes its rows down (seen on 2026-12-30, on `#0053`).
- **What the page has to notice by itself, such as silence, MUST run on `everySecond` of `web/src/seconds.ts`.** Chrome runs the timers of a page that nobody sees once a minute (tried on 2026-12-30 with
  Chromium 161). A worker's go on.
- **A link of an agent and a link of a card have different rules,** both in `web/src/words.ts`. localswim's boards are at `http://127.0.0.1`, which a card's link MAY use and an agent's MUST NOT.
- **The page may show its own images,** as files. The policy refuses an image inside of a `data:` address, so Vite is told to make none.

## The program

`crates/opsfloor` puts the parts together. The order in which it starts them is in [its code](../crates/opsfloor/src/main.rs), with the reasons.

- **The page's files are inside the program.** `web/dist` is what Cargo puts in, so the page has to be built first. `npm start` and `npm run check` do that. A
  program that was built without the page says so, and does not start.
- **It serves the page's files, and nothing else outside of `/api`.** Every other path is an empty 404. The page has no paths of its own.
- **A new kind of file on the page** MUST get its type in `crates/opsfloor/src/page.rs`. Until then, the program does not start and names the file.
- **The end takes up to 1.5 seconds.** The open pages have half a second, and then their connections are dropped, since a page never leaves by itself. The
  sources then have a second. One that hangs is left behind.
- **`Ending::wait`** waits for that, and MUST be called after the router and all of its connections are gone.

## The fake source

`opsfloor_core::fake` has made-up agents and cards, for tests and for the page.

- **`FakeSource::scripted`** does a list of steps, and **`FakeSource::directed`** does what a test tells it: report, wait, go silent.
- **`story()`** is the demo of sprint 02, told by three sources in 115 seconds, always the same. It has two labs, a tree of four levels, both kinds of call and one that is both, a card that nobody
  signed, one signed by a stranger, HTML in two titles, a silent source of agents, then a silent source of cards, and an agent that nobody can tell about. It has
  an agent at each speed and one with none, a model that is not the latest, and a subagent whose prompts nobody would see, in each state of the light with it and without it. Its table of moments, with the light at each, is
  [in the code](../crates/opsfloor-core/src/fake.rs), and a test holds it.
- **`record()`** runs any sources with a clock that takes no time, and gives every event that a page would have got. A test of a real source MAY
  use it for what the source finds at its start. A test of a change that the system reports, such as a file that is written, MUST use the real
  clock and a `Floor` instead: the clock of `record()` jumps ahead while the notice is still on its way.
- **`web/src/api/fake-events.ts`** is that story as the page gets it, each event with its moment. So the page can be built before the API is there.
  Its only `snapshot` is the empty one at the start. The page's own tests make fuller ones, in `web/tests/made-up.ts`.

## Generated files

`npm run generate` makes three files from the Rust types. Nobody SHOULD change them by hand, and the check fails when they are old.

| File | What it is |
|---|---|
| `api/openapi.json` | The API's description |
| `web/src/api/types.ts` | The page's types, made from that description |
| `web/src/api/fake-events.ts` | The story of the fake source |

- **When two branches both changed a shared type, these files collide.** Take either side, and run `npm run generate`.

## Commands

| Command | What it does |
|---|---|
| `npm start` | Builds OpsFloor and starts it ([README](../README.md#start-it)) |
| `npm run setup` | Sets up a fresh clone, and turns the hook on |
| `npm run check` | Runs every check. On a person's computer it also formats. `npm run check -- --list` names them |
| `npm run generate` | Makes the generated files |

- **`npm run check -- rust`** runs only the checks whose name begins with `rust`, for between two edits. It does not stand for the whole run.
- **While the page is worked on,** `npm run dev` in `web/` passes on what it asks of `/api` to `127.0.0.1:8822`. `OPSFLOOR_API_PORT` names another port.
  The guard has no switch for that: Vite's proxy sends the program's own address as `Host`, and Vite itself MUST refuse a stranger's name.
- **A new kind of file** fails the check until `tools/files.ts` knows it and it has its linter and formatter
  ([ADR 0010](adr/0010-strict-but-sane-linting.md)). What lies in a folder named `recordings` is left as it is.
- **Tests join by themselves:** those of a crate by `cargo test`, those of the page by the script `test` in `web/package.json`.

They need Node, `uv`, and `rustup`. The versions are in `.node-version` and `rust-toolchain.toml`.
