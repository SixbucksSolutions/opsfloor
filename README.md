# OpsFloor

**One screen that shows every AI agent working for you, whichever lab made it and wherever it runs, and says at a glance
whether any of them needs you.**

The picture behind it is a joint operations floor. Units from many services are on one big board, each with its designation, and
the right one gets the job. Here the units are coding agents: Claude Code and Codex today, on a laptop or on AWS hosts, with
room for a third lab later.

## Status

**Three sprints are built,** and the demo of the third is next. OpsFloor shows every agent of Claude Code and of Codex on this computer in one tree, with its status, the moment it changes. Beside it is a
light that says whether anybody needs you, from the agents' prompts and from the cards of localswim. Other machines and the chat come in the next sprints.

## Start it

On Windows, use Windows' own terminal, and not the one in the Claude app. What the app starts gets another `AppData` folder, and with it another secret.

**Once,** these have to be there:

| What | How to get it |
|---|---|
| **Git** | `winget install Git.Git` |
| **Node,** best at the version in [`.node-version`](.node-version). With another one, OpsFloor says so and goes on. 26.12.1 worked | `winget install OpenJS.NodeJS` |
| **The linker of Visual Studio,** which Rust needs on Windows | `winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` |
| **Rust,** by rustup. It gets the right version by itself | `winget install Rustlang.Rustup` |

winget knew all four names on 2026-12-29, and its Node was 26.12.1. Installing with these lines was not tried: the computers that we tried OpsFloor on had the
programs already.

Then open a new terminal, so that it finds them, and get OpsFloor:

```bash
git clone https://github.com/SixbucksSolutions/opsfloor
```

**Each time,** in the folder `opsfloor`:

```bash
npm start
```

- **The first start takes some minutes,** since it builds the program. After that it takes seconds.
- **The page opens in your browser,** at `http://opsfloor.localhost:8822`. Once it has opened there, you can bookmark that address: it works whenever OpsFloor
  runs, and after each new start.
- **Each start opens one more tab.** `node tools/start.ts --no-browser` does not. A tab or a bookmark that you have already goes on working.
- **To stop it,** press Ctrl+C in its window, or close the window. An open page says that it has no news, and goes on by itself after the next start.
  After Ctrl+C the prompt can come back about a second before the line "OpsFloor has ended".
- **When a browser is refused,** stop OpsFloor and start it again. That lets in the browser that opens.
- **When it is not the browser that you want,** open the file that OpsFloor names at its start in yours. Windows can have one browser for such a file and another
  for links, and each browser has to be let in once.
- **When the port is taken,** OpsFloor probably runs already, in another window.
- **To bring it up to date:** stop it, `git pull`, and start it again.
- **`node tools/start.ts --help`** shows what else it can be told. It is what `npm start` runs. In PowerShell, `npm start -- --drill` failed with "Unknown cli flag"
  (seen on 2026-12-30 with PowerShell 7.7.1), so a flag goes to the script itself.

On Linux and macOS it is the same, with Git, Node and rustup from wherever you get them. macOS was not tried.

### With Codex

- **OpsFloor finds Codex by itself,** in the folder `.codex` of your home or in the one that `CODEX_HOME` names. It only reads there. A chat shows up with its first message, and leaves when Codex lets go of it. The app keeps an idle chat open for a while.
- **To see when Codex asks you for permission, it needs [a hook](docs/codex-hook.md),** which only you can set up, once. Without it, the light names the chats whose prompts it cannot see. Once it is set up, `npm start` also keeps the hook's program [up to date](docs/codex-hook.md#a-new-version-of-opsfloor).
- **Without Codex, nothing is missing.** OpsFloor's window says at the start that there is no such folder, and the light does not mind. Only when `CODEX_HOME` names a file does the light keep a gap, until you correct that and start OpsFloor again.
- **After your yes, the light can stay yellow until the command has ended,** for a while at least: Codex does not say earlier that you answered.

## What the light means

| The light | Means | The tab says |
|---|---|---|
| **Yellow, with a number** | So many calls wait for you. With a plus, there may be more, since OpsFloor cannot see everything | "2 need you" |
| **Green, with a check** | Nobody needs you, and OpsFloor sees everything that it watches | "Nobody needs you" |
| **Caution tape:** diagonal stripes in yellow and black, and no number | OpsFloor cannot tell. Below it stands what it cannot see | "STALE" |

- **A call** is an agent that stands at a prompt, or a card in a Needs Terry lane of localswim. One agent can have several. So the light can say 3 while the header counts one agent that waits.
- **"Answer"** opens the chat of the agent that calls. **"Open card"** is there when nobody signed the card ([how an agent signs](docs/signing-a-card.md)). "Cannot be opened here" is for
  an agent with no chat in an app, such as one of `claude -p`, and the entry says where it runs.
- **"May still need you"** stands at a call whose source went silent. OpsFloor does not know whether it still waits.
- **The tape comes up to 45 seconds after the news stopped.** Until then the light shows what it knew last.
- **Without localswim,** the agents are there and the light is caution tape, or yellow with a plus. On Windows, OpsFloor finds localswim by itself, also when that starts later. Elsewhere it needs
  `LOCALSWIM_URL` and `LOCALSWIM_TOKEN` in its environment.

**Keep the tab open, and tell Chrome to leave it alone.** Chrome can put a tab that nobody looks at to sleep, to save memory, and the tab then says what it said last. In Chrome:
Settings, Performance, "Always keep these sites active", "Add", and there `opsfloor.localhost`. That is where Google Chrome 159 on Windows and Chromium 161 have it (seen on 2026-12-30). A tab
that was put to sleep by hand went on saying "Nobody needs you" (tried in Chromium, 2026-12-30). When Chrome does so by itself was not tried.

**To see for yourself that silence turns the light to caution tape,** run [a drill](crates/opsfloor/README.md#a-drill).

## What it will do

- **Agents on the left:** one tree of agents and their subagents, each under whoever started it, with a logo for its lab and one
  for where it runs.
- **The chosen chat in the middle:** talk to any agent, of either lab, in the same place.
- **The work on the right:** who needs you, how each project is going, and which cards are in motion.

It is not a fork or a skin of another app, and it does not replace the [localswim](https://github.com/localswim/localswim)
kanban board, which stays the only place where cards are kept.

## Read next

| Document | What it holds |
|---|---|
| [docs/vision.md](docs/vision.md) | What Terry wants and why, in his words |
| [docs/design.md](docs/design.md) | How the MVP is built, and its nine sprints |
| [docs/contract.md](docs/contract.md) | How the parts of the code meet, whose place is where, and the commands |
| [docs/codex-hook.md](docs/codex-hook.md) | How you set up the hook for Codex, so that the light sees its prompts |
| [docs/signing-a-card.md](docs/signing-a-card.md) | How an agent signs its card, so that "Answer" opens its chat |
| [docs/handoff-mvp-sprint03.md](docs/handoff-mvp-sprint03.md) | Where things stand, and what sprint 03 needs |
| [docs/adr/](docs/adr/README.md) | The decisions so far, each with its reason |
| [docs/existing-tools.md](docs/existing-tools.md) | What the Claude app, Codex, T3 Code and others can and cannot do |
| [docs/call-button.md](docs/call-button.md) | Draft: how an agent says that it needs Terry |
| [AGENTS.md](AGENTS.md) | Rules for any agent that works here |

The work itself is on the OpsFloor board in localswim. Cards tagged `#mvp` come first, and `#postmvp` later.

## License

[MIT](LICENSE)

## Trademarks

OpsFloor is independent, and not affiliated with, sponsored or endorsed by the owners of the software that it works with. Their names are
theirs: [NOTICE.md](NOTICE.md) says whose.
