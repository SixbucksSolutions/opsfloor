# opsfloor-claude-details

RFC 2119 keywords; the capitals are load-bearing.

The source that says what each running Claude Code session runs on and works on, and which subagents it has.

## Watch it work

```
cargo run --release -p opsfloor-claude-details --example watch -- --seconds 120
```

It prints each report with its time, and for a subagent how old its note was when the report came. It sees real chats, so it prints titles, folders and
projects only with `--show-texts`.

## How it decides

- **A subagent works** when its note has no `finished`, nobody stopped it, no later notification tells of its end, and its files were written since the
  session came into its present program. The last one keeps the subagents of a killed session from coming back with it.
- **A program runs** when the system has a process with its number and its start. Nothing tells us of a kill, so this is **polled** every 10 seconds, and
  again right before a subagent is reported.
- **A count of commands that is not sure is empty.** That is so while the session waits for permission, and while a call stands behind another open one of
  the same message: the two may run one after the other. A subagent's commands are in its own count, and not in its session's.
- **What the session before left in the background counts for the next one** in the same program, after `/clear` or `/resume`. We know that only when we saw the
  change: when OpsFloor starts after it, such a command is missing from the count until it ends.
- **While the system refuses to watch some folder, nothing is reported,** and no heartbeat either, so that the agents turn unknown. The source writes the reason
  to the log once, asks again every 15 seconds, and then reports everything anew. Linux allows each user so many watchers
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
| 20 chats at rest, for 30 s | Under 10 ms | 71 MiB |
| 20 chats that write 11 lines a second each, 1.4 MB a second in all, for 20 s | 60 ms | 73 MiB |
| First read of 20 chats of 20 MB each | 0.23 s, once | 71 MiB |

The memory is that of the whole example program, and it is the same with no chat at all: about 2 MiB for each of its threads, of which it starts
one for each core of this machine.
