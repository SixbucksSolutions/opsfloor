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
- **Whether a program crashed.** `ProgramEnded`, and `Unknown` on Windows, say that the lock's file was left behind. **A reader MUST NOT take that for a crash or a kill.** Codex leaves files after an end in order too, and the more threads it closes at
  once, the more: 1 of 31 with one chat, 13 of 61 with two, and 42 of 181 with six (tried on 2026-12-30 on Linux). Its source says why: it clears a file away only when nobody else is busy with the folder at that moment.
- **A thread that is closed and opened again within 0.1 seconds.** It counts as open the whole time.
- **A Codex outside of the container that this crate runs in.** Linux does not list its locks in there, so it says `Snapshot` with no thread, which reads as "no agent runs". **So OpsFloor MUST NOT run in a container of its own while Codex runs outside.** The other way around works:
  a Codex in a container is seen from outside, and its kill too (both tried on 2026-12-30, with a PID namespace alone).

## How it tells, and what it MUST NOT do

Codex holds a lock on `thread-writer-locks/<thread>.lock` while a thread is open. If somebody else holds that lock, for a moment only, Codex refuses to open the thread.

**So this crate MUST NOT take such a lock, not a shared one either.**

- **On Linux it reads `/proc/locks`,** and never opens a lock's file. That list can leave out a lock that is held, while others come and go. So before a thread counts as closed, the process that held it is asked, by `/proc/<pid>/fdinfo`. Before
  a `Snapshot`, every process of this user is.
- **On Windows it reads one byte of the file.** The system refuses that while somebody else holds the lock.

`codex_can_open_a_thread_at_any_moment_while_we_look` in the tests holds that. The test beside it looks in the forbidden way, and shows that Codex would be refused.

Two trials with a real Codex 0.180.0 show the same, both on 2026-12-30, with a program that looked without a pause:

| | Looks | Codex |
|---|---|---|
| **Linux** | About 70,000 a second | Started 10 threads and resumed them 120 times. None was refused |
| **Windows Server 2025** | 318,898 in 19 seconds | The same, and the same again with nobody looking |

**A lock counts only after 0.1 seconds.** Codex also takes one for a moment: when it clears away old files, repairs, renames, archives, deletes or compresses a thread (read in the source of 0.180.0).

### A look that is refused

**On Windows, 8 of those 318,898 looks were refused.** That is a look at which the system did not let us open or read some file, for another reason than a held lock. It is us who were refused, and not
Codex. The cause is not known: the trial did not record it. `watch-threads --all-the-time` prints it since.

**It neither closes a thread nor hides one.** The whole look counts for nothing, so each thread stays as it was reported, and one that is just being opened is reported 0.1 seconds later. The next look comes after that time. Only when every
look for 3 seconds was refused does `CannotSee` say so, and that is silence and not "closed". In the trial it never came.

## How fast it is

| News | Linux | Windows |
|---|---|---|
| **A thread opens** | 0.12 seconds after the order to Codex | 0.11 to 0.12 seconds |
| **A thread opens whose file a kill left behind** | 0.13 to 0.14 seconds | 0.13 seconds with a new Codex, which clears the file away first. 1.06 seconds with one that runs already: nothing changes in the folder then, and a look each second finds it |
| **Codex closes a thread** | 0.01 to 0.02 seconds | 0.04 to 0.08 seconds |
| **Its program is killed** | 0.01 to 0.03 seconds | 0.48 seconds in the one trial. A look each second finds it, so it can take a little more than one |

The times are those of a real Codex 0.180.0, tried on 2026-12-30, on Windows with `codex app-server` alone.

**In the trial on Windows, `codex app-server` closed its threads when its input ended, and its process went on.** The script stopped it 10 seconds later. So `LetGo` was seen there for threads that Codex closed itself, and not for a process that ended by
itself. One server of nine did the same in the longer trial, and one of nine with nobody looking.

At rest, watching took 0.016 seconds of a core in 20 seconds on Windows, and too little to measure on Linux.

**It asks each second on Windows, and that is polling.** Windows reports nothing when a lock changes hands, and does not say who holds one. On Linux everything is pushed. There it looks every 10 seconds all the same, in case
some news was lost, and each second only while the system refuses a watch.

## What may take longer

- **A folder with locks that is removed and made again** can get the same number on the disk. The watch on the old one then hears nothing, and changes are seen every 10 seconds only (read by the reviewer, on Linux).
- **A look before a `Snapshot` asks every process of this user for its open files.** If one of those lies on a network drive that does not answer, the look can hang. Nothing is reported then, no `Same` either, and that is silence, as it should be.

## Trying it

`cargo run --example watch-threads` prints each report about the Codex of this machine. `-- --all-the-time` also looks without a pause, to see whether Codex minds. A folder at the end names another home.
