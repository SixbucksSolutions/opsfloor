# Which Codex threads are open

RFC 2119 keywords; the capitals are load-bearing. For whoever builds on this crate, `#0007` first.

It says which threads a running Codex has open on this machine, and never gets in Codex's way. It is no source of agents: it knows no title, no state and no parent.

```rust
let mut threads = LiveThreads::watch(codex_home);
while let Some(report) = threads.next().await {
    match report { /* See below */ }
}
```

## What it reports

| Report | It means | What to make of it |
|---|---|---|
| `Snapshot` | Every thread that is open | It replaces all from before. It comes first, and again after `Missing` and `CannotSee` |
| `Opened` | A thread was opened, with the number of its process on Linux | |
| `Closed` | A thread is not open anymore, and how it was closed as far as that is known | |
| `Missing(Home)` | There is no Codex here | It is no silence, and MUST NOT make the light stale |
| `Missing(Locks)` | Codex's home is there, and no thread was ever locked in it | No thread of a Codex that locks its threads is open. An older Codex could run unseen |
| `CannotSee` | Something is there and cannot be read | **Silence.** It MUST NOT be read as "no agent runs". Nothing follows until it can be seen again |
| `Same` | Nothing has changed, and that is still seen | It comes at least every 10 seconds, so a source MAY send a heartbeat for each |

- **`next()` can stand in a `select!`.** Nothing is lost when it is dropped while it waits.
- **When `next()` gives `None`, the watching broke.** That is silence too.
- **A `CannotSee` has no path in it.** It can go into the log as it is.

## What it does not know

- **Whether the thread has a file.** Codex writes that with the first message, and the lock is there before. `#0007` waits for the file.
- **Whose thread it is.** With each chat, Codex 0.180.0 opened a second thread that has no file and that its own `thread/loaded/list` does not name (tried on 2026-12-30 on Linux). It is most likely that of the automatic reviewer,
  which Codex starts ahead of time (read in its source). Every such thread is reported like any other.
- **Whether the thread works.** An open thread can be idle for hours.
- **Who has it open, on Windows.** The system does not say, so `process` is `None` there.
- **Whether a program was killed, on Windows.** The lock's file stays then, and `Closed` says `Unknown`. On Linux it says `ProgramEnded`. In rare cases an end in order looks the same.
- **A thread that is closed and opened again within 0.1 seconds.** It counts as open the whole time.
- **A Codex in a container that shares its home with this machine.** Linux does not list its locks here (read, and not tried).

## How it tells, and what it MUST NOT do

Codex holds a lock on `thread-writer-locks/<thread>.lock` while a thread is open. If somebody else holds that lock, for a moment only, Codex refuses to open the thread.

**So this crate MUST NOT take such a lock, not a shared one either.**

- **On Linux it reads `/proc/locks`,** and never opens a lock's file. That list can leave out a lock that is held, while others come and go. So before a thread counts as closed, the process that held it is asked, by `/proc/<pid>/fdinfo`. Before
  a `Snapshot`, every process of this user is.
- **On Windows it reads one byte of the file.** The system refuses that while somebody else holds the lock.

`codex_can_open_a_thread_at_any_moment_while_we_look` in the tests holds that. The test beside it looks in the forbidden way, and shows that Codex would be refused.

**A lock counts only after 0.1 seconds.** Codex also takes one for a moment: when it clears away old files, repairs, renames, archives, deletes or compresses a thread (read in the source of 0.180.0).

## How fast it is

| News | Linux | Windows |
|---|---|---|
| **A thread opens** | 0.12 seconds after the order to Codex | The folder's change tells. A file that a kill left behind and that is locked again changes nothing: a look each second finds it |
| **A thread closes in order** | 0.01 seconds | The folder's change tells |
| **Its program is killed** | 0.01 to 0.02 seconds | A look each second finds it |

The times on Linux are those of a real Codex 0.180.0, tried on 2026-12-30.

**It asks each second on Windows, and that is polling.** Windows reports nothing when a lock changes hands, and does not say who holds one. On Linux everything is pushed. There it looks every 10 seconds all the same, in case
some news was lost, and each second only while the system refuses a watch.

## Trying it

`cargo run --example watch-threads` prints each report about the Codex of this machine. `-- --all-the-time` also looks without a pause, to see whether Codex minds. A folder at the end names another home.
