# AGENTS.md

RFC 2119 keywords; the capitals are load-bearing. For any agent, of any lab, that works in this repository.

## Read first

1. [docs/vision.md](docs/vision.md): what Terry wants, and the words we use for it.
2. [docs/adr/README.md](docs/adr/README.md): what is decided, and what is only proposed.
3. [docs/existing-tools.md](docs/existing-tools.md), before you say that a tool can or cannot do something.
4. **OpsFloor's architect, after a `/clear` or in a new session:** [the handoff of sprint 03](docs/handoff-mvp-sprint03.md), before anything else.

## Where things live

- **Work is on the OpsFloor board in localswim,** and not in this repository. A card is written as `#` and four digits: `#0012`.
- **Every card MUST say `#mvp` or `#postmvp`** in its description or in a comment. localswim has no field for tags, and its search
  covers both places.
- **P0 to P3 are for the MVP alone.** Terry, 2026-12-29: "P0-P3 are reserved for MVP critical path". A `#postmvp` card MUST be P4 or
  lower, and every `#mvp` card MUST stand under the epic of a sprint.
- **Knowledge that outlives a card MUST be here:** a decision in `docs/adr/`, a finding about a tool in
  `docs/existing-tools.md`, and a change of what Terry wants in `docs/vision.md`.
- **A fact that an agent keeps in its private memory MUST also be here,** in the same piece of work.

## Laying out a sprint

- **An epic is a sprint, and each sprint ends in a demo.** The epic's card is `MVPSprint01: ` and a description, and its demo is
  `MVPDemo01: ` and three or four words. The demo is Terry's to run, and only his pass ends the sprint.
- **A card that Terry approves and moves to Completed is passed.** Terry, 2026-12-30: "it was passed when card is approved and marked completed!" An agent
  MUST NOT ask him for a pass again after that, and MUST NOT move a card to Completed itself.
- **A story MUST be named `E_MVPSprint01-T01-S01: ` and one to four words.** E is the epic, T the turn and S the story, which counts from
  01 again in each turn. The story's card stands right under the epic's, and a turn has no card, as on agentspace's and Xpired's boards.
- **All stories of a turn are independent.** Terry, 2026-12-29: "all stories in a turn are by definition independent and can be started
  at the exact same moment in parallel". So a story MUST NOT wait on one of its own turn, and two of them SHOULD NOT change the same file.
- **Each turn is a gate.** Terry, 2026-12-29: "set blocks dependencies so all T01 tickest block all T02 tickest, on up". So in localswim,
  every story of a turn MUST block every story of the next turn.
- **A story MUST be in the earliest turn it can be:** the one after the last story that it waits on.
- **The demo is S01 of the sprint's final turn.** Its card gets that name when the sprint is split, and keeps `MVPDemo01` in it.
- **The epic's card MUST have a staffing plan:** how many agents each ticket gets, each with its model and effort.
- **It MUST have an AWS resource plan too.** Terry, 2026-12-29: "Time >> money, >> for "much greater than", so create an AWS resource plan
  to aggressively but no RECKLESSLY optimzie for time. If you need more EBS, if you need on host NVMe, if you need S3, if you need 40
  test EC2, put it in the resourcing plan".
  - It MUST say what sets the pace, and what each machine buys. A machine that buys no time MUST NOT be in it.
  - It MUST be sized from measured use where there is some, and MUST say where there is none.
  - It MUST give a difference in price as a percent. agentspace's own rules for sizes and test hosts apply.
  - **A test host that nobody will use in the next 30 minutes or so SHOULD be stopped, and not retired.** Terry, 2026-12-30: "prudent-not-frugal with compute when stop/start is so time-cheap".
    Stopping keeps its boot disk, and a data disk only if the release names it ([the release line](#the-development-host)). A start takes about a minute, read in agentspace's guide on 2026-12-30. The keeper does both, and SHOULD be asked 10 minutes ahead.

### The steps of laying out an epic

Terry asked for them on 2026-12-30: "full planning (stories, lay stories into turn plan, create staffing plan, create aws resourcing plan)". The architect does them in this
order, and the rules above say what each result has to look like.

1. **Clear the memory first.** Terry, 2026-12-30: "before we context switch, we free up context memory!" The architect writes a handoff for the next sprint in `docs/`,
   which MUST be enough for an agent that remembers nothing, and gives Terry a prompt that starts with reading it. Terry then runs `/clear` and sends that prompt.
2. **Read** the handoff, the epic, its demo, each card under it, and the list of small findings for later.
3. **Find what is missing.** Walk the demo step by step, and ask of each step what has to be there for it. What nobody has tried and the demo rests on MUST be tried by a
   story of the first turn, or before.
4. **Split the work into stories,** each with its card. The epic goes to In Progress as this begins ([the lanes](#the-lanes-of-a-sprints-cards)). The card MUST say in one sentence what it is for, when it is done, and which files are its own.
5. **Lay the stories into turns,** name them, put them under the epic, and set in localswim which blocks which. The demo gets the final turn.
6. **Write the staffing plan** on the epic's card.
7. **Write the AWS resource plan** there too, sized from what the last sprint measured.
8. **Read it all once more against the demo:** each step of it MUST have a story that makes it work.
9. **Show Terry the plan, and stop.** It says what he has to decide. No story MAY start before he says so.

### The lanes of a sprint's cards

Terry, 2026-12-30: "the epic needs to be in In Progress and all epic stories need to be in RFW". RFW is Ready For Work. These hold from the moment that the breakdown into
stories starts:

| When | Card | Lane |
|---|---|---|
| **The breakdown starts** | The epic | In Progress. It MUST stay there until the demo has passed |
| **A story's card is made, or an older card becomes a story** | The story, and the demo too | Ready For Work |
| **Work on a story starts** | The story | In Progress |
| **It cannot go on without Terry** | The story | Needs Terry, with a comment whose first line says what he has to do |
| **Its pull request is merged** | The story | Ready For Review |
| **Terry approves it** | The story, the demo or the epic | Completed. Terry alone moves it there |

- **A new card MUST be made in Backlog or in Ready For Work, and moved from there.** Terry, 2026-12-30: "you can only start in backlog or RFW". localswim refuses any other lane with a 403.
- **The architect moves the cards,** apart from the last row. A throwaway card of a test is moved by the test's own agent.
- **Ready For Work is no permission to start.** The sprint starts when Terry says so, and a story when its turn does.

## The development host

OpsFloor is a project in agentspace since 2026-12-29, for `linux/arm64`. This line takes its host, and is to be copied from here each
time, since a mistyped host name makes a second, empty host and a mistyped disk name a second disk:

```
agentspace lease create --project opsfloor --host architect --platform linux/arm64 --size 2xl --memory 128 --disk opsfloor-git-repo:64 --label 0032 --wait
```

This line gives a lease back, and keeps the disk with the repository. `<id>` is the `id` that `lease create` answered with:

```
agentspace lease release <id> --retain-data-dir opsfloor-git-repo
```

Since agentspace v1.25, a data disk can end with its host's last lease. The rules of this list were read in `agentspace guide` on 2027-01-01. agentspace turns
those terms on for a project when its keeper confirms; `agentspace project show opsfloor` says `end_with_lease: true` once they are on.

- **Every release MUST name each data disk to keep,** with `--retain-data-dir` once for each, on the laptop and on a host alike. A disk that no release names is deleted,
  with no backup and no way back. A release of the development host MUST name `opsfloor-git-repo`.
- **A lease that runs out deletes every data disk of its host.** Whoever holds the lease MUST renew it (`agentspace lease renew <id>`) or release it with the names
  before `expires_at`. Waiting for Terry's answer does not stop the clock, so the keeper MUST NOT wait for one past that time: it renews.
- **A new data disk MUST be added to these rules,** with whether it is kept.
- **Every lease MUST name its host with `--host`,** since agentspace v1.23 of 2026-12-30 (read in agentspace's guide,
  [Changed in v1.23](https://github.com/SixbucksSolutions/agentspace/blob/main/docs/using-agentspace.md#changed-in-v123-name-the-host), that day). Without it there is no lease.
- **The development host is `architect`.** It is the same host as before v1.23, with its disks. A lease for it MUST use that name.
- **A second host MAY run beside it under another name,** which MUST say what it is for, such as `0089-win-test-01`. It has disks of its own, and
  is new and empty. A Windows test host is asked for as `--host gpu-desktop --platform windows/amd64 --size xl --gpu l4`. The one of sprint 03 was retired on 2026-12-30.
- **The size and the memory are the sprint's,** and change with its resource plan.
- **It is run on Terry's laptop,** by the session that keeps OpsFloor's lease. `--label` is the ticket that the host is for.
- **The keeper MAY add and remove hosts and leases as the architect directs,** without asking Terry each time. Terry, 2026-12-30: "Pre approved to add or remove resources
  as directed by architect". It SHOULD say what changed, and MUST still confirm with Terry, by name, the deletion of a disk, which cannot be undone.
- **A session MUST run `agentspace guide` and read it whole before it asks for, changes or gives back a machine, or copies or deletes what is on its disks.** A session MUST NOT run
  `agentspace-operator` or `aws`, and MUST NOT read agentspace's state files.
- **A host with no work for an hour is stopped, and its leases are released.** On the terms of v1.25 its data disks stay only until that lease's `expires_at`.
  Before then a release that names them, or a new lease on the same host, saves them. The repository is at `/data/opsfloor-git-repo/opsfloor`.
- **The disk MUST be asked for at 64 GiB until it is too small.** It can grow and never shrink.
- **What cannot be made again MUST be pushed.** agentspace keeps no copy of a project's data.

## Architect and keeper

- **The architect runs on the development host, at Opus/high.** It owns the design, the cards, the reviews and the merges, and starts every
  session on the host.
- **The keeper runs on Terry's laptop, at Sonnet/medium.** It holds the lease, does what needs the laptop, and starts every session there.
- **The keeper MUST NOT archive, delete or stop the architect's session.**
- **Sessions are named as agentspace's are:** `OpsFloor keeper (laptop)`, under it `OpsFloor Architect (EC2)`, and under that a dev lead for each
  story, such as `OpsFloor Sprint01 T01-S01 dev lead`. Terry, 2026-12-29: "mirror agentspace naming".
- [The handoff of sprint 03](docs/handoff-mvp-sprint03.md) says how things stand, and [that of sprint 02](docs/handoff-mvp-sprint02.md) how a turn runs.

## Codex agents that we start

- **A Codex agent that we start, a subagent included, MUST run in Fast.** Terry, 2026-12-30: "you have standing guidance to use codex subagents in "Fast" mode". For `codex exec` that is `--service-tier fast`, tried on 2026-12-30: its
  subagent had Fast too. A test of another speed is the exception.
- **It SHOULD run with `--verbosity low`.** Terry, the same day: "agentspace found `--verbosity low` to be helpful when talking to Codex".

## Rules for the design

- **Look before you build.** Terry often finds that a tool he has can already do it. Check the existing tools first, and say what
  you found.
- **An agent's need for Terry MUST come from an active signal.** No program MAY work it out by having a model read a chat
  ([ADR 0004](docs/adr/0004-needs-terry-is-an-active-signal.md)).
- **Nothing in the API or on the page MAY depend on one lab** ([ADR 0003](docs/adr/0003-no-lab-is-special.md)).
- **The web page MUST use only the public REST API** ([ADR 0002](docs/adr/0002-web-page-first-on-one-rest-api.md)).
- **New code SHOULD follow Terry's order of languages.** Terry, 2026-12-29: "I like TS for web, Svelte when needed. Rust is #1 with go #2,
  python distant #3". And: "I like TS for web, layers above TS when justified but as lightweight as possible". A design that picks another
  one MUST say why.
- **News SHOULD be pushed, and not polled.** Terry, 2026-12-29: "yeah I prefer push based tech to polling". A stream MUST have a heartbeat,
  so that silence is never read as calm. Where a source offers only polling, the design MUST say so.
- **What agentspace manages on its hosts MUST NOT be changed from here.** Ask that project's keeper.

## Rules for code

- **A warning is an error,** a compiler's and a linter's alike ([ADR 0010](docs/adr/0010-strict-but-sane-linting.md)). Read it before you turn
  a rule off.
- **`npm run check` runs every check, and MUST pass before every push.** `npm run setup` sets up a fresh clone and turns the hook on.
- **An exemption from a rule MUST say why, right beside it.**
- **Code MAY be written in any format. A hook puts it into the team's format at each commit,** with exactly one formatter for each language. An
  agent MUST NOT skip the hook, and a reviewer MUST NOT ask for another format.
- **An agent MUST use the language server of the language that it works in** ([ADR 0011](docs/adr/0011-language-servers.md)): for a definition,
  for a type, for every use of a name before it changes that name, and for the mistakes reported after an edit. This holds since `#0052`: a plugin gives
  the servers to Claude Code on Linux ([how to set it up, and what to know](.claude/skills/language-servers/README.md)).

## Rules for writing

- **This repository MUST stay fit to be public.** No secrets, host addresses, personal appointments or email addresses, and no
  swearing in files, commits, pull requests or cards.
- **A rule MUST say how strong it is,** with the RFC 2119 words. A statement of fact does not use them.
- **A line that a person reads MUST start with a capital,** unless it starts with a number, a name or a command.
- **A claim about a tool MUST say how we know it:** tried, read in its documentation, or neither. It MUST carry the date.
- **A model is named as model, slash, effort:** `Opus/high`. No version means the latest. A record of what was used carries the
  version.
- **A quote from Terry MUST be word for word,** with its date.

## Git

- **`main` is the only long-lived branch.**
- **Each story is a branch and a pull request, since sprint 01.** A fresh reviewer MUST pass it, and then the architect merges it.
- **Documents alone MAY go to `main` directly,** by the architect.
