# opsfloor-claude-details

RFC 2119 keywords; the capitals are load-bearing.

The source that says what each running Claude Code session runs on and works on, who started it, and which subagents it has.

## Watch it work

```
cargo run --release -p opsfloor-claude-details --example watch -- --seconds 120
```

It prints each report with its time, and for a subagent how old its note was when the report came. It sees real chats, so it prints titles, folders and
projects only with `--show-texts`.

## How it decides

- **A subagent works** when its note has no `finished`, nobody stopped it, no later notification tells of its end, and its files were written since the
  session came into its present program. The last one keeps the subagents of a killed session from coming back with it.
- **A program runs** when the system has a process with its number and its start. This is asked right before a subagent is reported, and every 10 seconds.
- **Every 10 seconds, it asks for four things that it is not told of.** All else is pushed:
  - **Which programs still run.** `opsfloor-claude-sessions` waits for the end of each program and says so at once, and the floor drops the subagents with
    their session. So this look only catches what is left, and is an exemption for that reason.
  - **Which project each folder belongs to.** Somebody can make a repository of it.
  - **Where a chat's file is,** while a session has none yet, or while that of an earlier self of a session is not there.
  - **A file that could not be read.** It is tried again after 50 ms, and then after twice as long each time, up to these 10 seconds.
- **A session stands under the one that started it, as that one is now.** The chat's file names it in a line `derived-from`
  ([what we know of it](../opsfloor-recordings/README.md#who-started-a-chat)).
  - **A starter that was cleared** has a new ID, and its file names the old one. OpsFloor follows that back over any number of clears, and for this alone it reads
    the files of sessions that are over: each once, and never again.
  - **A session that was cleared itself** keeps its starter. The file of its first self says who that is.
  - **When the starter does not run,** its last known name is given. Nobody on the floor has it, and a client shows the session at the top.
  - **A chat that an agent starts as a shell command** counts too, such as a throwaway chat with `claude -p`.
  - **A starter on another machine is not named here,** and neither is a person. Then nothing is reported.
  - **In a circle, the session that began first loses its link,** since none that came later can have started it. A circle needs an old chat that is opened again.
  - **A line that is missing, broken or of another version costs only this link.**
- **When events were lost or a watch broke,** it lets go of all watches, takes them anew and reads everything again.
- **A clock that is set back hides new subagents** until it is past the start of their program again, since their files then look older than it. One that
  works already stays.
- **The speed is that of an agent's last answer,** as `message.usage.speed` says it: `standard` or `fast`.
  - **Before its first answer it is empty,** and so it is for a word that we do not know, and for an answer without one. It never becomes `standard` by itself.
  - **A subagent has the speed of its own answers.** That can be another one than its session's, since not every model has a fast mode.
  - **`/fast` shows with the next answer,** as a new model does. Turned on in a turn that began at standard speed, it counts from the next turn on (read on 2026-12-30). The two come in one report.
  - **An answer that Claude Code wrote itself does not count,** such as one about an error. It names no real model, and the one that we saw had `null` for its speed.
  - **Fast mode was never tried here.** It is paid from the user's usage credits, also when the plan has room. That the word is `fast` is **read** in
    [the API's documentation](https://platform.claude.com/docs/en/build-with-claude/fast-mode) on 2026-12-30, and that Claude Code writes it into the chat's file as it does `standard` is concluded from that.
- **A count of commands that is not sure is empty.** That is so while the session waits for permission, and while a call stands behind another open one of
  the same message: the two may run one after the other. A subagent's commands are in its own count, and not in its session's.
- **What the session before left in the background counts for the next one** in the same program, after `/clear` or `/resume`. We know that only when we saw the
  change: when OpsFloor starts after it, such a command is missing from the count until it ends.
- **While the system refuses to watch some folder, nothing is reported,** and no heartbeat either, so that the agents turn unknown. The source writes the reason
  to the log once, asks again every 10 seconds, and then reports everything anew. Linux allows each user so many watchers
  (`fs.inotify.max_user_instances`, 128 on our development host) and so many watched folders (`fs.inotify.max_user_watches`), and another program can take
  them all. Tried on 2026-12-29, with a library that refused both to this program alone.
- **On Windows there is one watch on the whole of `projects`,** and on Linux one for each folder that matters. A watched folder on Windows keeps the
  folders above it from being moved, and Claude Code moves a chat's folder. That is known of Windows, and was not tried here.

## What Claude Code writes, beyond the recordings

[The recordings](../opsfloor-recordings/README.md) say most of it. This was **tried** on 2026-12-29 on Linux with Claude Code 2.1.358, in 26 throwaway
chats.

- **A subagent that is stopped or interrupted never gets `finished`.** The last line `user` in its own file is then a text that starts with
  `[Request interrupted by user`. One that it runs in the foreground gets the same, and one in the background runs on.
- **A subagent that failed at once,** with a model that does not exist, has `finished` like any other.
- **A finished subagent can go on,** when another agent writes to it. Its note then loses `finished`, and gets it again at the end.
- **All ends of background tasks are told in the session's file,** also those of a subagent's commands. They are lines `queue-operation` with the operation
  `enqueue`, and hold the `<task-id>` and the `<status>`.
- **No end is told of a command that the model stops** with `TaskStop`. Only that call names it.
- **A subagent's file has no `toolUseResult`,** so only a sentence in the result tells the number of a command in the background: `Command running in
  background with ID:` or `was moved to the background (ID:`.
- **`--resume` after a kill** starts a program with a new `startedAt`, and leaves the old notes as they are. For what the kill cut off, notifications with the
  status `stopped` come.
- **A chat moves when its session enters a worktree:** its file and its folder go to another folder under `projects`, and `cwd` in the status file changes.
- **`/clear` and `/resume` in a terminal** give the same program another session, and leave `startedAt` as it is.
  - A subagent in the background runs on. Its note is at once in the new session's folder too, and its own file follows with its next line.
  - A command in the background runs on, and its end is told in the file of the session that the program has then.
  - A killed session that comes into a program with `/resume` gets the same notifications as with `--resume`.

**Not tried:** the tool `Monitor`, which is not counted as a command; a person who stops a task or sends it to the background in the terminal; macOS.

## What it costs

Measured on 2026-12-29 on the development host, a Linux machine with arm64, with the release build and made-up chats.

| | Processor time | Memory |
|---|---|---|
| 20 chats at rest, for 30 s | Under 10 ms | 74 MiB |
| 20 chats that write 11 lines a second each, 1.4 MB a second in all, for 20 s | 70 ms | 72 MiB |
| First read of 20 chats of 20 MB each | 0.23 s, once | 72 MiB |

The memory is that of the whole example program, and it is the same with no chat at all: about 2 MiB for each of its threads, of which it starts
one for each core of this machine.

**Who started a session, measured on 2026-12-30** on the same machine, with its real chats:

- **A new session was reported with its starter** 0.08 s after the start of its program, which was 0.01 s after the line came into the file. Twice, with `claude -p`.
- **The first look took 0.05 s,** at six sessions. One had been cleared twice, and the file of its first self has 20 MB.
