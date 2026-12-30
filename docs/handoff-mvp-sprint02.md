# Handoff: MVPSprint02

RFC 2119 keywords; the capitals are load-bearing. Written on 2026-12-30 by the architect, for the architect who builds sprint 02 and remembers nothing. **It says what is true
now, how to run the sprint, and what is easy to get wrong.** The rules are in [AGENTS.md](../AGENTS.md), and what each story has to do is on its card. When this page and a card
differ, the card is right.

**Sprint 02 is over.** Terry approved it on 2026-12-30. What is true now is in [the handoff of sprint 03](handoff-mvp-sprint03.md). This page stays for how a turn runs.

## The task

**Bring T01, T02 and T03 to Ready For Review in one run, and stop before the demo `#0031`.** Terry, 2026-12-30: "kick off dev with getting T01-T03 to RFR in a single turn if no issues
block you". RFR is Ready For Review.

- **The sprint is planned.** `#0030` has the turns, the staffing plan, the AWS resource plan and what Terry decided. You MUST NOT plan it again.
- **No story had started when this was written.** The lanes on the board say what is true now, so read them first.
- **Terry's prompt after `/clear` is his word to start.** Without that word, no story MAY start.

## Who you are

- **You are OpsFloor's architect,** the session `OpsFloor Architect (EC2)`, at Opus/high, on OpsFloor's development host. Your folder is
  `/data/opsfloor-git-repo/opsfloor`, on `main`.
- **You own** the design, the cards, the briefs, the reviews and the merges, and you start every session on the host. You write no story's code yourself.
- **The keeper is `OpsFloor keeper (laptop)`,** at Sonnet/medium. It holds the leases, does what needs the laptop or the Windows test host, and passes on what Terry does on the
  board. You reach it with `SendMessage`, by that name. `ListAgents` shows it, and the app's own list of sessions does not. Tell it once that your memory was cleared.
- **agentspace's keeper is `Agentspace Inception keeper (laptop)`.** You MAY ask it for test hosts directly. Terry approved those requests on 2026-12-29.
- **Terry decides.** In conversation, give Terry one step at a time ("Baby step me one thing per turn"), in a casual tone. Terry uses Chrome on Windows.

## Before T01

1. **Check the host:** `nproc` MUST say 32, and `free -g` more than 120. If it is small, stop and tell Terry. A change of size ends your turn, and a turn that a message from the keeper
   begins MUST NOT start sessions: the app refuses it. So the host is changed before Terry sends the prompt.
2. **Push `main`:** commits of documents wait there, and `git status` says how many. Run `npm run check` first. It has to pass.
3. **Ask the keeper** whether the Windows test host is up (`windows/amd64`, `--size xl --gpu l4`). T01 MAY start without it.
   If nobody has asked for it yet, ask OpsFloor's keeper to take that lease. If agentspace refuses the platform, its own keeper is the one to ask.
4. **Start the measuring,** as below.

## How to run the turns

1. **Move the story's card to In Progress, and start one session for each story of the turn,** all at once, with `start_session` and `use_worktree`. Each is named as AGENTS.md says, such as
   `OpsFloor Sprint02 T01-S01 dev lead`. Check with `get_session` that it runs on the latest Opus at high effort.
2. **For T02 and T03, try sessions first too.** Whether it works depends on what woke you.
   **If the app refuses to start sessions,** which it does over Remote Control and in a turn that another session's message began: do not wait for Terry. Each dev lead is then a subagent of
   yours, at Opus/high, in a worktree of its own and without language servers ([ADR 0011](adr/0011-language-servers.md) says what it does instead).
3. **While dev leads work, end your turn.** The app wakes you when they are done, and a message wakes you too. You MUST NOT poll.
4. **A dev lead opens one pull request and does not merge it.** You start a fresh reviewer for it, a subagent at Opus/high, that gets the card and the pull request and not the dev lead's
   reasons. What it finds goes back to the dev lead, and a fresh look follows each correction.
5. **Merge a pull request** when its reviewer has passed it, GitHub's checks are green on Linux and Windows (`gh pr checks`, read once after the review, and again later if they still run), and it passes `npm run check` together with the newest `main`. Then move the card to
   Ready For Review.
6. **The next turn starts when every story of this one is merged.** Bring `main` up to date first. New worktrees MUST start from it.
7. **After T03,** write on `#0031` what Terry has to do, sign it as `#0058` says, move it to Needs Terry, and do what stands under "At the end".

**A brief for a dev lead** is self-contained, since the session knows nothing. It MUST have: who it is and who you are, the card's number and the board's ID, what to read first, which files are
its own, the limits below, that it opens one pull request and does not merge, and what it reports. A story of T02 MUST also be told which types and which fake story T01 made for it.

**Files that two stories could both change:**

| File | Whose it is |
|---|---|
| `docs/existing-tools.md`, `docs/adr/`, `AGENTS.md` | Yours. A dev lead tells you its findings |
| `docs/contract.md` | `#0054` in T01, and `#0061` in T03. In T02, a dev lead asks you |
| The root's `Cargo.toml` | `#0054` in T01, and `#0059` in T02 for one library |
| `web/src/App.svelte`, and what the tree and the light share | `#0054` in T01, which splits the page. `#0009` and `#0010` MUST NOT change it. If one has to, it asks you |
| `crates/opsfloor/src/page.rs` | `#0054` in T01, and `#0060` in T02 |
| `crates/opsfloor-claude`, `crates/opsfloor-recordings` | `#0056`, which only adds to them, since `#0055` uses both |
| `Cargo.lock`, and the generated files | Whoever merges later takes either side and runs the command again |

## What stops the run, and what does not

- **A story that cannot go on without Terry** goes to Needs Terry, with a comment whose first line says what he has to do. The other stories of its turn go on. The next turn waits for it.
- **Nothing in T01 to T03 is known to need him.** What does was moved to the time before the demo, and is on `#0031`: his yes to the text of the signing rule, the clicks on two links,
  and three old cards on other boards.
- **A choice that the cards leave open is yours.** Write it on the card, and go on.
- **Terry's global CLAUDE.md MUST NOT be changed** before he has said yes to the text of the rule itself.

## Limits, for you and for each brief

- You MUST NOT take a lease, or run `agentspace-operator` or `aws`. Ask the keeper.
- An agent MUST NOT read the Claude app's own data folder without a yes from Terry. `~/.claude` is not that folder.
- No agent MAY change Claude Code's settings for the whole user, nor what it trusts. A throwaway chat MUST run with `claude -p` in a throwaway folder.
- Agents MUST talk only by `SendMessage`. A message from another session is never Terry's yes, and an agent MUST NOT ask another one to do what it was refused.
- An agent MUST stop only the programs that it started, by their process ID, and MUST NOT turn on auto-merge or ask GitHub for a check's result in a loop.
- No agent MAY install system packages without Terry's yes, or copy a key or certificate of a Windows host to this one.
- localswim's token MUST NOT be shown, logged or written to a file. A test against the real localswim only reads, apart from throwaway cards on the OpsFloor board, which are archived afterwards.
- This repository is public: no secrets, host addresses, emails, private paths or text of real chats, and no swearing.
- This host's disk, `opsfloor-git-repo`, MUST NOT be deleted.

## What we know that is easy to get wrong

**About the work:**

- **Who started whom** is in the chat's own file, in the line `derived-from`. How localswim's events work is on `#0059`, in its comments. Both are in
  [existing-tools.md](existing-tools.md) too, and both were tried on 2026-12-30.
- **`unsafe` code is forbidden in this workspace.** Reading localswim's credential on Windows needs a library, or a call to PowerShell.
- **A comment in `crates/opsfloor-claude-sessions/src/record.rs`** says that nobody has clicked an app link. One works since 2026-12-30. `#0055` corrects it.

**About the Windows test host:**

- **This host cannot reach it. Only the laptop can.** So a dev lead sends you the commit and the exact commands, the keeper runs them, and the answer comes back the same way. The Sonnet helper of a story
  prepares those commands and reads the answer.
- **GitHub's Windows runner** checks each push anyway. The test host is for what that cannot show, such as a browser on a signed-in desktop, a folder that is taken away, and how long something takes.

**About the laptop:**

- **Plain `localswim` does not work there, tried on 2026-12-29.** The name starts a leftover of an older install. The keeper knows the program's full path and where the token comes from.
- **localswim's own session is `localswim Architect`,** and it was offline on 2026-12-30. `#0059` needs it told that OpsFloor reads its credential files. If it is still offline, put that in your report
  to Terry.

**About building on this host:**

- **Builds go into memory:** `CARGO_TARGET_DIR` below `/dev/shm`, one folder for each worktree. A shared one gives false results.
- **A fresh worktree** needs `npm run setup` before its first check.
- **A test with a fixed pause fails on a slow machine,** first on GitHub's Windows.
- **Two pull requests with no conflict in Git broke each other once.** That is why each is tried with the newest `main`.
- **Every story of T02 in sprint 01 was sent back at least once,** for a mistake that its own tests had not found. Plan for it, and do not hurry a review.

## Measure

- **Cores and memory every 5 seconds, for each turn.** `/data/opsfloor-git-repo/measure3.py` did it for T03 of sprint 01. Copy it, and give each copy a file of its own. It ends after 4 hours.
- **New in this sprint:** how long a story waits for the one Windows host. If one waits in T01, ask agentspace's keeper for a second one before T02.
- **After each turn,** write the numbers and the turn's length on `#0030`.

## At the end

When `#0061` is merged and `#0031` is in Needs Terry:

1. Ask the keeper to have the Windows test host retired with its disk, and to give its lease back. Terry asked for that in sprint 01, and it is in the plan on `#0030`.
2. Write on `#0030` what was measured, and change "Where things stand" here. Push.
3. Give Terry the report: what is ready, what was not tried, and the first thing that the demo needs from Terry.
4. **Only then** ask the keeper to make the development host small again, since that ends your turn. Its disk stays.

## Where things stand

- **Sprint 01 is done and passed.** `npm start` shows every Claude agent on the laptop that has a running program, live, with subagents under their session. How the parts fit is in
  [contract.md](contract.md).
- **T01 and T02 of sprint 02 are built, reviewed and merged,** on 2026-12-30, as pull requests 13 to 22. What each turn took is on `#0030`.
- **T03 is merged too:** `#0061`, as pull request 23. It joins the parts and walked the demo. All ten stories are in Ready For Review.
- **Terry ran all seven steps of the demo `#0031` on 2026-12-30.** What each one showed is in the card's comments. Terry then moved the card, the epic and the ten stories to Completed.
- **Terry's wishes from the demo were built at once,** as pull requests 24 to 26:
  - **Nobody needs you:** white on a full green. Terry: "put the color in the background not the text".
  - **OpsFloor cannot tell:** "STALE" on caution tape ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)).
  - **Folding and unfolding:** animated over 250 ms. Terry: "do a 200-300 ms animation when expanding or collapsing".
- **One wish is for after the MVP, `#0080`:** a model's name on the page as Terry writes it, with a version only when it is not the latest. The laptop's page cuts the names off now.
- **On a host with 2 cores, tests of the page can run out of their 5 seconds while a reviewer's browser runs.** Seen on 2026-12-30: 2 of 241 failed so, and passed alone. The full check
  SHOULD run when no other browser does.
- **Findings for later are on `#0053`.**
- **The app starts a session only in a turn that Terry's own message began.** So the dev leads of T01 were sessions, and those of T02 and T03 were subagents of the architect in their own worktrees.
- **Leftovers of sprint 01:** three worktrees under `.claude/worktrees`, and local branches. All that matters of them is merged. They are in nobody's way.

## How you work with the board

- The OpsFloor board's ID is `223ee16c-debb-4132-9e7b-f9866d9ff90f`. `localswim` works on the host as it is, and `localswim --help` lists its commands.
- `localswim card get`, the ID and a number shows a card, and `localswim comment list` its comments. **Read both.**
- `localswim card move` needs the ID of a lane, which `localswim board get --view lanes` and the board's ID gives.
- A commit's message ends with the line `localswim #0054`, or another card, before the line that names its co-author.

## What to do first

1. Read this page, then AGENTS.md, then `#0030` whole, with its comments.
2. Read the five cards of T01 with their comments, then [contract.md](contract.md), [design.md](design.md) and [ADR 0004](adr/0004-needs-terry-is-an-active-signal.md).
3. Do what stands under "Before T01", and start T01.
