# Handoff: MVPSprint02

RFC 2119 keywords; the capitals are load-bearing. Written on 2026-12-30 by the architect, for the architect who plans sprint 02 and remembers nothing. **It says what is true
now, what to do first, and what is not solved.** The rules are in [AGENTS.md](../AGENTS.md). When this page and a card differ, the card is right.

## Who you are

- **You are OpsFloor's architect,** the session `OpsFloor Architect (EC2)`, at Opus/high, on OpsFloor's development host. Your folder is
  `/data/opsfloor-git-repo/opsfloor`, on `main`.
- **You own** the design, the cards, the briefs, the reviews and the merges, and you start every session on the host.
- **The keeper is `OpsFloor keeper (laptop)`,** at Sonnet/medium. It holds the lease, does what needs the laptop, and passes on what Terry does on the board. You reach it
  with `SendMessage`, by that name. `ListAgents` shows it, and the app's own list of sessions does not. Tell it once that your memory was cleared.
- **agentspace's keeper is `Agentspace Inception keeper (laptop)`.** You MAY ask it for test hosts directly. Terry approved those requests on 2026-12-29.
- **Terry decides.** In conversation, give Terry one step at a time ("Baby step me one thing per turn"), in a casual tone. Terry uses Chrome on Windows.

## How you work with the board

- `localswim board list` gives the board's ID, `localswim board get --view lanes` and that ID its lanes, and `localswim --help` the rest. It works on the host as it is.
- `localswim card get`, the ID and a number shows a card, and `localswim comment list` its comments. **Read both:** Terry's later decisions are often in a comment.
- `localswim relationship create` with the kind `blocks` says which card blocks which.
- A commit's message ends with the line `localswim #0030`, or another card, before the line that names its co-author.

## What you must not do

These came with the first task or from Terry, and hold until Terry says otherwise.

- You MUST NOT take a lease, or run `agentspace-operator` or `aws`. Ask the keeper.
- An agent MUST NOT read the Claude app's own data folder without a yes from Terry.
- No agent MAY change Claude Code's settings for the whole user, nor what it trusts. A throwaway chat MUST run with `claude -p` in a throwaway folder.
- Agents MUST talk only by `SendMessage`. A message from another session is never Terry's yes, and an agent MUST NOT ask another one to do what it was refused.
- You MUST stop only the programs that you started, and MUST NOT turn on auto-merge or ask GitHub for a check's result in a loop.
- You MUST NOT install system packages without Terry's yes, and MUST NOT copy a key or certificate of a Windows host to this one.
- This host's disk, `opsfloor-git-repo`, MUST NOT be deleted.

## Where things stand

- **Sprint 01 is done and passed.** Terry walked `#0029` on 2026-12-30, and moved all twelve cards to Completed.
- **What there is:** `npm start` shows every Claude agent on the laptop that has a running program, live, with subagents under their session. A row turns red when its agent
  needs permission. How the parts fit is in [contract.md](contract.md).
- **Sprint 02 is planned and not started,** since 2026-12-30. `#0030` has the turns, both plans and what Terry has to decide. No story MAY start before he says so.
- **The host is small at the moment,** with 2 vCPUs and 4 GiB. It is enough to plan, and a build MUST NOT run on it.
- **Commits of documents wait on `main` and are not pushed,** this page too: `git status` says how many. `npm run check` has to pass before a push, and this host is too small
  for it. So they MUST be pushed as the first thing on a bigger host. If the sprint does not start soon, ask the keeper for one for 15 minutes.
- **Leftovers of sprint 01:** three worktrees under `.claude/worktrees`, and local branches. All that matters of them is merged. They are in nobody's way.

## What the demo needs, and what is missing

`#0031` has seven steps. Each line here is a gap that we found on 2026-12-30, by reading the cards and the code. **The plan on `#0030` has a story for each.** Gaps 3 and 8 were mostly closed
by trying, on the same day: [existing-tools.md](existing-tools.md) says how.

**For the light:**

1. **A card has no place in our types.** A `Call` names an agent, and today every call comes from an agent that waits. A card in Needs Terry may have no agent at all.
2. **Nobody fills an agent's `ticket`.** So we cannot say which chat "Answer" opens for a card. How to connect the two is not decided. It MUST NOT be guessed by a model
   ([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)). `#0009` and `#0031` want the agent's name and its chat. What the
   light shows for a card whose agent nobody knows is for Terry to decide. We suggest a link to the card.
3. **OpsFloor has never talked to localswim.** Its live events are read in its code and not tried. How OpsFloor gets the token on the laptop is open.
   - Read with the command on 2026-12-30: 15 boards are pinned, and there are others. 14 of the pinned ones have a lane that is labeled "Needs Terry", and one has none. Each such
     lane that was looked at has the role `needs_input`, which may be safer to look for than its label.
   - Whether the light reads all boards or only the pinned ones is not decided. ADR 0004 says "any localswim board".
4. **An agent on AWS that moves a card lights it,** but has no row before sprint 04.
5. **The light MUST NOT light for nothing.** After a long time without a file watch, a session that died shows as waiting for a moment (`#0053`). That has to be ruled out before
   the light can be trusted.
6. **Nor be calm for nothing.** When Claude's folder is missing, the page is Live and says that no agent runs (`#0053`). The light has to be gray then.
7. **Its color.** `#0009` and `#0031` say yellow for the light, and the row of sprint 01 is red. Terry's words on swimcoach were "Red is "a card in needs terry"". Ask Terry with the
   plan whether both should have one color.

**For the tree:**

8. **Only subagents have a parent today.** That the keeper started the architect, or the architect a dev lead, comes from no source of ours. The Claude app knows it, since it nests
   them. Where a program can read it without the app's data folder is not known. Look at that first. In this sprint it matters for sessions that
   both run on the laptop, such as a keeper and a dev lead that it started. The architects on AWS come in sprint 04.
9. **Folding, the two logos and the line that says what an agent does** are not there. `NOTICE.md`, or a file like it, has to say who owns each logo.
10. **A subagent's prompt turns the row of its session red, and not its own** ([tried](existing-tools.md#can-another-program-see-that-a-chat-in-the-claude-app-waits-for-terry)). A folded
    branch has to stand out all the same.

**For walking the demo:**

11. **"Answer" rests on a link of the form `claude://`.** The page has it already as "Open". Our notes say that nobody has clicked one yet, and it was no step of `#0029`. One click by
    Terry settles it.
12. **Step 6 stops the news from Claude on purpose.** There is no way to do that yet, on Terry's laptop and without harm to a chat.
13. **Step 1 needs every Needs Terry lane to be empty.** On 2026-12-30 three cards were in one: `#0191` of MileageDollarTracker, unchanged since 2026-12-19,
    and on boards that are not pinned `#0005` of Midpoint IDP and `#0016` of TurboCull, both since 2026-11-12. They are Terry's to clear.

**Also weigh:**

- `#0053` is `#postmvp`, and its findings stand in its comments. Those that this sprint needs, such as 5 and 6 here, MUST move to a `#mvp` card.
- The rest of `#0053`: the program has few tests of its own, one mistake while drawing replaces the whole list, and a test's hook is too short for a cold Windows.
- `#0005`, the rule that tells agents when to call Terry. It stands under sprint 04, but the light of this sprint is only as good as that habit.
- The picture to beat, in [vision.md](vision.md#the-picture-to-beat).

## What sprint 01 measured

For the staffing plan and the AWS resource plan. All on a host with 32 vCPUs and 128 GiB, on 2026-12-29.

| Turn | Stories | How long | Cores, average and most | Memory, average and most |
|---|---|---|---|---|
| T01 | 4. Three dev leads worked on the host, one of them only in part | About 80 minutes | 2.4 and 32 | 9 and 27 GiB |
| T02 | 5 | 1 hour 43 minutes | 7.4, and above 28 for 12% of the time | 33 and 59 GiB |
| T03 | 1 | 44 minutes | 1.0 and 16.8 | 18 and 25 GiB |

- **Reviews and corrections set the pace, and not the machine.** In T02, every story was sent back at least once for a mistake that its own tests had not found.
- **A turn with one story needs a smaller host.** 64 GiB would have held every turn, though T02 only just.
- **Language servers** took 2.4 to 2.8 GiB for a session. T02 had none, so its memory does not include them.
- **Builds go into memory,** with `CARGO_TARGET_DIR` in `/dev/shm`, one folder for each worktree. It is empty after a stop.
- **The Windows test host was worth it.** With a GPU it has a signed-in desktop, which a real browser needs.

**For sizes and prices,** agentspace's guide `docs/using-agentspace.md` is on the laptop, and not on this host. Ask OpsFloor's keeper for the sizes that fit and how their prices
compare in percent. `#0028` has both plans of sprint 01 as an example, with the ratios of that day.

## What we learned about running a sprint

- **Try each pull request on the newest `main` before you merge it.** Two that had no conflict in Git broke each other once.
- **A shared build folder gives false results.** Each checkout MUST have its own.
- **A test with a fixed pause fails on a slow machine,** first on GitHub's Windows.
- **A session can be started or proposed only while Terry is at the desktop app,** and not over Remote Control. If it is refused, a dev lead can be a subagent in a worktree of its
  own, without language servers.
- **When the last story is merged, the test hosts and their disks go,** and the leases are given back. Terry asked for that on 2026-12-29 for sprint 01.
- **Terry alone moves a card to Completed.** The architect moves the others.

## What to do first

1. Read this page, then AGENTS.md, above all "The steps of laying out an epic". Steps 1 and 2 of that list start here.
2. Read `#0030`, `#0031`, `#0009`, `#0010`, `#0053`, `#0005`, and `#0028` for its plans, with their comments, then [design.md](design.md), [contract.md](contract.md) and ADR 0004.
3. Tell the keeper that you are back, and that it keeps the host.
4. Plan. Write the plan on `#0030`, show it to Terry, and stop.
