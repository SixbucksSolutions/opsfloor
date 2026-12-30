# Handoff: MVPSprint01

RFC 2119 keywords; the capitals are load-bearing. Written on 2026-12-29 by the architect, for the architect and the keeper who start the sprint with an
empty memory. **It says what is true now and what to do first.** The rules are in [AGENTS.md](../AGENTS.md), and what each story has to do is on its card.
When this page and a card differ, the card is right.

## Where we are

- **Sprint 01 is laid out.** When this was written, no story had started and there was no code.
- **The goal:** one live page that lists every Claude agent on the laptop, with its status, the moment it changes. It ends when Terry passes
  `#0029`, MVPDemo01.
- **The plan is on `#0028`:** the turns, the staffing and the AWS resources. Read it whole before you start anybody.
- **Read too:** [design.md](design.md), and ADRs [0004](adr/0004-needs-terry-is-an-active-signal.md),
  [0006](adr/0006-read-agents-from-records.md), [0010](adr/0010-strict-but-sane-linting.md) and [0011](adr/0011-language-servers.md).

## The turns

Every story of a turn starts at the same moment, and every story of a turn blocks every one of the next.

| Turn | Stories | Agents |
|---|---|---|
| T01 | `#0046` workspace and API contract, `#0002` are app prompts visible, `#0047` record Claude's files, `#0052` language servers | 10 |
| T02 | `#0006`, `#0048`, `#0008`, `#0049`, `#0050` | 14 |
| T03 | `#0051` one running program | 3 |
| T04 | `#0029`, Terry's demo | None new |

## Where it stands

On 2026-12-29 at 11:12pm Eastern, T01, T02 and T03 were merged and in Ready For Review. `#0029`, Terry's demo, is in Needs Terry, with its steps in a comment.
Terry asked for all leases to end that night, so both hosts are stopped. The Windows test host and its disk are deleted, and the Linux host's disk stays. The keeper
takes the Linux lease again for the demo, with the line in [AGENTS.md](../AGENTS.md). Small findings for later are on `#0053`.

## Who does what

Since 2026-12-29 there are two sessions, as in agentspace and Xpired. They talk by `SendMessage`. What matters also goes on a card.

| | The architect | The keeper |
|---|---|---|
| **Where** | The agentspace host, in `/data/opsfloor-git-repo/opsfloor` | Terry's laptop |
| **Runs at** | Opus/high | Sonnet/medium |
| **Owns** | The design, the cards, the briefs, the reviews and the merges | The lease, everything that needs the laptop, and the board watcher |
| **Starts** | Each session on the host: `#0046`, `#0052` | Each session on the laptop: `#0002`, `#0047`, with the architect's brief |
| **Asks agentspace's keeper** | For test hosts, directly. Terry approved those requests in advance on 2026-12-29, and by that keeper's word also to retire a test host and delete its disk. OpsFloor's keeper takes the leases | On the architect's request, or Terry's word |

- **The keeper MUST NOT archive, delete or stop the architect's session,** and MUST NOT let the lease end while there is work. It renews in time.
- **The keeper MUST raise each dev lead that it starts to Opus/high,** and confirm it with `get_session`, since a session starts at its
  starter's model and effort. The first prompt MUST say: start no work and end your turn, unless you run on the latest Opus.
- **The keeper MUST pass on what Terry does on the board** to the architect at once. The watcher runs on the laptop alone.
- **The architect reads and writes cards from the host,** with `localswim`. Only reading was tried, on 2026-12-29.

## Before T01 starts

Terry said on 2026-12-29 that work on the sprint starts with the architect's session on the host.

1. **The architect** starts `#0046` and `#0052` on the host, and sends the keeper the briefs for `#0002` and `#0047`.
2. **The keeper** arms the watcher, `watch.ps1 -Board opsfloor -Reader opsfloor`, and again each time that it expires. It checks the lease with
   `agentspace lease list`, and takes a new one with the line in AGENTS.md if the old one is gone.
3. **`#0002` and `#0047` MAY start later than the other two,** when the keeper is not up yet. No other story of T01 waits for them.

## How T01 runs

- **Each story has one dev lead, in a session of its own.** A helper is that lead's subagent. The reviewer is a fresh agent that the architect
  starts on the pull request, and that has not seen the lead's reasons. The models are on the cards.
- **Where:** `#0046` and `#0052` run on the host. `#0002` and `#0047` run on the laptop, and `#0047` also makes recordings on the host. Each session
  has a worktree of its own.
- **An agent MUST NOT change Claude Code's settings for the whole user, nor what it trusts,** on any machine. So a throwaway chat runs with `claude -p` in
  a throwaway folder. A chat in a terminal asks its first-start questions and writes the answers into both. That happened on the host in `#0048`.
- **Each story is a branch and a pull request.** The architect merges it when its reviewer has passed it.
- **T02 differs in one point: its five dev leads are subagents of the architect,** each in a worktree of its own. On 2026-12-29 the app refused to
  start or propose a session while Terry worked over Remote Control. They have no language servers, since the architect's session began before
  `#0052` was merged, so they run the checks after their edits, as [ADR 0011](adr/0011-language-servers.md) says. A dev lead of a later turn
  SHOULD have a session of its own again.
- **The sprint runs through without a stop, up to the demo.** Terry, 2026-12-29: "work all cards _except_ sprint demo to RFR in one turn unless you
  hit an issue that needs to be raised to me. That moves the card to Needs Terry and I'll come check in". RFR is Ready For Review.
- **The architect alone moves cards:** to In Progress when the story starts, and to Ready For Review when its pull request is merged. A story that
  cannot go on without Terry goes to Needs Terry, with a comment that says in its first line what he has to do. The other stories go on.
- **A move to Ready For Review was refused to an agent once, on 2026-12-29,** before Terry asked for it. It worked for `#0002` after he had. If it is
  refused again, tell him, and do not work around it.
- **Builds on the host go into memory:** `CARGO_TARGET_DIR` in `/dev/shm`, one folder for each worktree. It has 62 GiB, and is empty after a stop.
- **Measure in T01,** and write it on `#0028`: cores, memory and build times. If more than 64 GiB is in use, T02's lease asks for 256.
- **T02 starts when all of T01 is merged,** and T03 when all of T02 is. The sprint stops at `#0029`, which is Terry's.

**Files that two stories could both change.** Say it in the briefs:

| File | Whose it is |
|---|---|
| `docs/existing-tools.md` | `#0002`. The table of `#0047` stands beside its recordings |
| `AGENTS.md`, "Rules for code" | `#0046` names the check command, `#0052` changes the line on language servers. Nothing else there |
| The set-up command | `#0046`. It calls the installer of `#0052` when that is there |

## What may need Terry

- **`#0002`:** a few clicks in the Claude app. Ask once, with the exact steps.
- **`#0052`:** to trust the repository's folder in Claude Code on the host. The plugin is left out without that.
- **`#0047`:** a yes, before anybody reads the Claude app's own data folder. He stopped one such read on 2026-12-29.
- **The Windows test host of T02:** OpsFloor is approved for `linux/arm64` alone. agentspace's keeper adds `windows/amd64` on Terry's word. Our
  keeper asks for it during T01, once Terry has said yes, so that T02 does not wait.

## What we know that is easy to get wrong

- **`#0002` said yes on 2026-12-29:** a prompt inside the Claude app on the laptop [can be seen from outside](existing-tools.md#can-another-program-see-that-a-chat-in-the-claude-app-waits-for-terry).
  So sprint 02 needs no other signal for it.
- **The files in `~/.claude/sessions` are not documented.** They showed `waiting` less than 0.2 s after Claude's request. `claude agents --json` is documented,
  takes about 0.3 s, and does not list subagents.
- **`svelte-check` on TypeScript 7 checks no Svelte file** until `contentMappers` is in `tsconfig.json`.
- **ESLint and Svelte's language server need TypeScript 6,** in folders of their own.
- **A recording MUST NOT hold anything of a real chat.** The repository is public.
- **On Windows, piping a script from PowerShell into `ssh` adds a carriage return to its lines.** Pipe it from Git Bash, with Windows' own
  `ssh.exe` by its full path.
- **On the laptop, plain `localswim` does not work, tried on 2026-12-29.** That name starts a leftover of its older Python install. The program itself
  works, by its full path and with the token that the board watcher's helper loads. agentspace's keeper calls it that way. On the host, plain
  `localswim` works.
- **The project's GitHub token can push,** as a dry run showed. Opening a pull request with it has not been tried.

## Not decided

- [ADR 0012](adr/0012-latest-stable-versions.md), latest stable versions, is only proposed. Exact pins are needed either way.
- `#0001` and `#0003` are finished and still in Backlog. They are Terry's to move.
