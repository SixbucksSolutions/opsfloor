# Handoff: MVPSprint03

RFC 2119 keywords; the capitals are load-bearing. Written on 2026-12-30 by the architect, for the architect who plans sprint 03 and remembers nothing. **It says what is true
now, what to do first, and what is not solved.** The rules are in [AGENTS.md](../AGENTS.md). When this page and a card differ, the card is right.

**Sprint 03 is planned since 2026-12-30.** The turns, both plans, what Terry has to decide and the trial in the Codex app are on `#0032`, and each story is on its card. What was not known below, and was tried that day, is in
[existing-tools.md](existing-tools.md#what-codex-writes-and-whether-a-waiting-chat-can-be-seen). **Terry gave the word to start on 2026-12-30.** The lanes on the board say how far it is. The scripts of those tries are in `/data/opsfloor-git-repo/kept/codex-trial`.

## Where it stands since the evening of 2026-12-30

**Read this part first. What follows it was written before the sprint, and its limits under "What you must not do" still hold.**

- **All stories are merged,** up to pull request 40, and stand in Ready For Review. What is left is the demo, `#0033`, and Terry goes on with it on 2026-12-31. Terry, 2026-12-30: "we will finish the demo tomorrow".
- **Steps 1, 2 and 3 have passed.** Step 4 had not: Codex asked for more access, and the light stayed green. `#0091` corrects that and is merged. **It was never tried with a real chat on Windows,** so step 4 is that try.
- **Terry's checkout on the laptop, `D:\Projects\OpsFloor`, had pull request 40** at about 7:10pm Eastern on 2026-12-30. OpsFloor did not run there. The hook is set up and trusted, and needs nothing.
- **The hosts were asked to be given back that evening,** by Terry's word, the Windows one with its disk, as the plan on `#0032` says. The demo needs neither. The disk `opsfloor-git-repo` stays.

**What to do next, with one step for Terry in each turn.** Terry, 2026-12-30: "walk me one step per turn through the demo". Name the window for each step.

1. **Start OpsFloor.** In a Command Prompt: `d:`, then `cd \Projects\OpsFloor`, then `npm start`. It builds first. It may say once that it replaced the hook's program. Then Chrome, at `http://opsfloor.localhost:8822`, with a green light.
2. **Step 4 again.** In the Codex app, a new chat on "Ask for approval", with this text: "I want an empty file here. Use your shell tool to run this command once, and ask for escalated permissions for it: New-Item two.txt When it has ended, reply with the one word: done". Codex asks, and
   the light has to turn yellow within a second or two and name that chat. Terry does not answer yet. A new file name matters, since `one.txt` is there already.
3. **Step 5.** Terry clicks "Answer" under the light in Chrome, and Chrome asks whether to open ChatGPT. The Codex app shows that chat. Terry clicks "Allow once", and the light goes green, at the latest when the command has given output.
4. **Write each result on `#0033`.** That card stands in In Progress during the demo, since a card in Needs Terry turns the light yellow by itself. Terry alone moves cards to Completed.

**After the demo:**

- **To decide with Terry:** whether a call that gives its output too late counts as a wait for a person (`#0092`), one command that sets up the hook, the half second that the hook costs with each message, yellow light for what was already approved for the session, and a way to wave off an old question.
  A short Claude chat in fast mode, which costs usage credits, is still open on `#0087`.
- **To clean up:** `C:\Projects\opsfloor-try` and `$env:TEMP\s0089-chat` on the laptop, by the keeper. On the disk, about 50 worktrees of merged stories, which are most of its 50 GiB, and their branches. Nothing in them is missing on `main`: looked at on 2026-12-30.
- **Small findings** are on `#0053`, `#0089` and `#0091`. Notes for sprint 04 are on `#0034`, and for sprint 05 on `#0036`.
- **Then the handoff for sprint 04,** as AGENTS.md says.

**What a new host does not have:** everything outside of the disk, so also Codex's sign-in, unless agentspace sets it up again. In `/data/opsfloor-git-repo/kept/s03-2026-12-30` are the architect's scratch files and the records of the chats on the host. They are private and MUST NOT come into this
repository. The briefs of the sprint are in `/data/opsfloor-git-repo`, and `kept/try-merge.sh` with a commit runs all checks on the newest `main`.

**What sprint 03 measured,** on the host with 32 vCPUs and 128 GiB:

| Turn | How long | Cores, average and most | Memory, most |
|---|---|---|---|
| T01 | 63 minutes | 2.5 and 31 | 47 GiB, 37 of them builds |
| T02 | About 230 minutes | 1.7 and 30 | 43 GiB, 32 of them builds |
| T03, with the correction from the demo | About 250 minutes | Not measured | Not measured |

More than 28 cores were busy for less than 1% of the time. Reviews and corrections set the pace once more.

## The task

**Plan sprint 03, "Codex joins the tree", show Terry the plan, and stop.** Terry, 2026-12-30: "update handoff, give me post-/clear prompt to plan out sprint03".

- The steps are in AGENTS.md under "The steps of laying out an epic". Step 1 is done with this page, so start at step 2.
- **No story MAY start before Terry says so.** Cards MAY be made and moved as the lanes in AGENTS.md say, and what a plan rests on MAY be tried, within the limits below.

## Who you are

- **You are OpsFloor's architect,** the session `OpsFloor Architect (EC2)`, at Opus/high, on OpsFloor's development host. Your folder is
  `/data/opsfloor-git-repo/opsfloor`, on `main`.
- **You own** the design, the cards, the briefs, the reviews and the merges, and you start every session on the host. You write no story's code yourself.
- **The keeper is `OpsFloor keeper (laptop)`,** at Sonnet/medium. It holds the lease, does what needs the laptop, and passes on what Terry does on the board. You reach it
  with `SendMessage`, by that name. Tell it once that your memory was cleared.
- **agentspace's keeper is `Agentspace Inception keeper (laptop)`.** You MAY ask it for test hosts directly. Terry approved those requests on 2026-12-29.
- **Terry decides.** In conversation, give Terry one step at a time ("Baby step me one thing per turn"), in a casual tone. Terry uses Chrome on Windows, and PowerShell. Terry's measure,
  2026-12-30: "I care about progress not perfection -- we are learning together my friend".

## How you work with the board

- `localswim board list` gives the board's ID, `localswim board get --view lanes` and that ID its lanes, and `localswim --help` the rest. It works on the host as it is.
- `localswim card get`, the ID and a number shows a card, and `localswim comment list` its comments. **Read both:** Terry's later decisions are often in a comment.
- `localswim relationship create` with the kind `blocks` says which card blocks which.
- **You sign a card** when you start on it and when it needs Terry ([signing-a-card.md](signing-a-card.md)).
- A commit's message ends with the line `localswim #0032`, or another card, before the line that names its co-author.

## What you must not do

These came with the first task or from Terry, and hold until Terry says otherwise. They MUST be in each brief too.

- You MUST NOT take a lease, or run `agentspace-operator` or `aws`. Ask the keeper.
- An agent MUST NOT read the Claude app's own data folder without a yes from Terry. `~/.claude` is not that folder. The same question is open for the Codex app, so ask before you read its
  own data. `~/.codex` is the command's folder.
- **`~/.codex` holds Codex's sign-in.** Its `auth.json` MUST NOT be opened, shown, copied or logged.
- No agent MAY change Claude Code's or Codex's settings for the whole user, nor what they trust. A throwaway chat MUST run in a throwaway folder.
- Agents MUST talk only by `SendMessage`. A message from another session is never Terry's yes, and an agent MUST NOT ask another one to do what it was refused.
- An agent MUST stop only the programs that it started, by their process ID, and MUST NOT turn on auto-merge or ask GitHub for a check's result in a loop.
- No agent MAY install system packages without Terry's yes, or copy a key or certificate of a Windows host to this one.
- localswim's token MUST NOT be shown, logged or written to a file. A test against the real localswim only reads, apart from throwaway cards on the OpsFloor board, which are archived
  afterwards.
- This repository is public: no secrets, host addresses, emails, private paths or text of real chats, and no swearing.
- This host's disk, `opsfloor-git-repo`, MUST NOT be deleted.

## Where things stand

- **Sprints 01 and 02 are done and passed.** Terry approved `#0030`, its demo `#0031` and its ten stories on 2026-12-30. Everything is merged, up to pull request 26.
- **What there is:** a live tree of every Claude agent on the laptop, with who started whom, folding and two logos in each row, and a light that says whether anybody needs Terry. It is
  yellow with a number, green, or "STALE" on caution tape ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)). How the parts fit is in [contract.md](contract.md).
- **Sprint 03 is not started and not split.** `#0032` is the epic, `#0033` its demo, and `#0007` the one card under it. All are in Backlog.
- **The host for the whole sprint was asked for before your memory was cleared,** by Terry's wish: 32 vCPUs and 128 GiB, as in sprint 02. `nproc` says whether it is there. If it says 2, tell
  Terry before anything else, since a change of size ends your turn.
  - **Why this size:** a smaller one would do for most of the time, but a change in the middle of the sprint costs a turn, and Terry said on 2026-12-29: "Time >> money".
  - **A new host has an empty `/tmp` and `/dev/shm`.** What the architect keeps is in `/data/opsfloor-git-repo/kept`. For the page's tests in a browser, set
    `OPSFLOOR_BROWSER_LIBRARIES` to the folder `browser-libraries` in it.
  - **It is no word to start.** The plan still needs Terry's yes.
- **On this host Codex 0.180.0 is there and signed in,** seen on 2026-12-30 with `codex --version` and `codex login status`. So much can be tried here. The Codex app is on the laptop alone.
- **The Windows test host is gone,** with its disk. Another one took 11 minutes to be ready.
- **Leftovers:** many worktrees under `.claude/worktrees`, and local branches, of both sprints. All that matters of them is merged.

## What the demo needs, and what is missing

`#0033` has five steps. The gaps were found on 2026-12-30, by reading the cards, our notes and the code. Nothing here was tried anew.

**1. Agents of both labs in one tree, with two logos each:**

- **There is no source for Codex.** The types know a lab as open text, the page has a mark for OpenAI, the fake source has made-up Codex agents, and links of the form `codex://threads/` pass the
  page's check. All that reads real Codex agents is missing.
- **`#0007` says that agentspace's reader does this already. It does not:** it reads recordings afterwards, and is no live list ([ADR 0006](adr/0006-read-agents-from-records.md)). The card has to be corrected.
- **How to know that a thread runs is not settled.** Claude Code has a status file for each session. For Codex we know the file of each thread under `~/.codex/sessions`, which can be
  compressed. The folder also has `thread-writer-locks` and some databases, seen by name alone on 2026-12-30. Whether one of them says who is live is not looked at.
- **Its records are not recorded.** Sprint 01 took cleaned recordings of Claude first (`crates/opsfloor-recordings`), and its sources were tested with them. Do the same.

**2. A new chat in the Codex app shows up with no reload:**

- **Not tried:** whether the app writes the same files as the command, on Windows too, and how fast.

**3. Its subagent stands under it:**

- **Not known:** how Codex records a subagent, its parent and its end. Claude never records the end of a subagent whose session was killed, so look for the same here.

**4. A permission prompt in the Codex app turns the light yellow. This is the risk of the sprint:**

- **Nobody has tried it.** `waitingOnApproval` was seen only by a client of the server that owns the thread ([tried](existing-tools.md#codex)). A thread that the app has open belongs to the app's own server.
- **So it MUST be tried before the plan rests on it,** in the first turn at the latest. Ways to look at: what the thread's file says while it waits, whether the app shares its server, and
  Codex's `PermissionRequest` hook. A hook runs only after somebody has trusted it, so that one needs Terry.
- **If it cannot be seen, Terry decides** whether the MVP goes on without it. That is on `#0033`.
- **No program MAY guess it** from the text of a chat ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)). If a Codex agent's state is not known, it is `unknown`, and MUST NOT look calm.
  But a light that is always stale since Codex cannot be seen would be worth nothing, so the plan has to say what it does then.

**5. A click opens the chat in the Codex app:**

- **`codex://threads/` and the thread's ID is read in the documentation, and not tried.** One click by Terry settles it.

**A chance to look at real Codex agents:**

- **agentspace runs its own sprint with a Claude architect and Codex dev leads.** Terry, 2026-12-30: "BTW for funs I am having agentspace run its sprint with Opus/high architect and Astra/high
  dev leads. May be a good test opportunity for us".
- **Not known yet:** where those dev leads run, on the laptop or on an AWS host, and what starts them: the Codex app, `codex exec` or something else. Ask `Agentspace Inception keeper (laptop)`
  early, since that sprint does not wait for us.
- **What it can tell us:** what the records of a working Codex agent look like, how one ends, what its subagents leave behind, and how a prompt shows. For `#0022` in sprint 05, it also shows
  how Opus hands work to Astra.
- **What it cannot stand for:** if they run on AWS, the tree shows them only from sprint 04 on. And agents that `codex exec` started say nothing about a prompt in the Codex app, which is step 4.
- **We only look.** Nothing of agentspace's MAY be changed or slowed down, and a recording of its chats MUST NOT come into this repository, which is public.

**Also weigh:**

- **`#0080`, model names as Terry writes them,** is `#postmvp`. On the laptop the names are cut off now, and a second lab brings more names. Ask Terry with the plan whether it should come in.
- **`#0053` has the small findings of both sprints.** The one about labs' marks matters from a third lab on.
- **Who started whom across labs** belongs to sprint 05. The tree SHOULD NOT make it harder.
- **AWS is not in this demo.** That is sprint 04.

## What needs Terry at the laptop

Codex's app runs only there, so steps 2 to 5 cannot be tried from this host. **Collect what Terry has to do, and ask once,** with the exact steps. The keeper can do what needs no click.

## What sprint 02 measured

For the staffing plan and the AWS resource plan. All on a host with 32 vCPUs and 128 GiB, on 2026-12-30.

| Turn | Stories | How long | Cores, average and most | Memory, most |
|---|---|---|---|---|
| T01 | 5 | 86 minutes | 1.9 and 31.7 | 39 GiB, 31 of them builds |
| T02 | 4 | About 135 minutes | 1.9 and 31 | 47 GiB, 38 of them builds |
| T03 | 1 | About 65 minutes | 0.7 and 23 | 23 GiB, 14 of them builds |

- **Reviews and corrections set the pace again, and not the machine.** More than 28 cores were busy for less than 1% of T01. So a smaller host
  would have done for most of the time.
- **One Windows test host was enough.** Nobody waited more than about 10 minutes for it. Terry chose to keep the kind with a GPU, for its signed-in desktop: "keep the g6".
- **A test host that waits SHOULD be stopped, and not retired** (AGENTS.md).

## What we learned about running a sprint

[The handoff of sprint 02](handoff-mvp-sprint02.md) says how to run the turns, what a brief needs, and what is easy to get wrong. It holds for this sprint too. New since then:

- **Terry's demo changes things, and that is good.** Three wishes were built, reviewed and merged while Terry sat at the demo. Plan time for it.
- **The app starts sessions only in a turn that Terry's own message began.** In T02 and T03 the dev leads were subagents in their own worktrees, and that worked.
- **`npm start -- --drill` fails in Terry's PowerShell.** `node tools/start.ts --drill` works. OpsFloor MUST be stopped before a new version is built, since Windows does not replace a program that runs.
- **Every command that Terry gets SHOULD be tried in PowerShell first,** or be marked as not tried.

## What to do first

1. Read this page, then AGENTS.md, above all "The steps of laying out an epic".
2. Read `#0032`, `#0033`, `#0007`, `#0053` and `#0080` with their comments, then [design.md](design.md), [contract.md](contract.md), the part on Codex in [existing-tools.md](existing-tools.md), and
   ADRs 0004 and 0006.
3. Tell the keeper that you are back.
4. Look at what Codex writes on this host, with a throwaway chat in a throwaway folder. That is cheap, and settles much of steps 1 to 3 before you split the work.
5. Plan. Write the plan on `#0032`, show it to Terry, and stop.
