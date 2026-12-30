# OpsFloor

**One screen that shows every AI agent working for you, whichever lab made it and wherever it runs, and says at a glance
whether any of them needs you.**

The picture behind it is a joint operations floor. Units from many services are on one big board, each with its designation, and
the right one gets the job. Here the units are coding agents: Claude Code and Codex today, on a laptop or on AWS hosts, with
room for a third lab later.

## Status

**The first sprint is nearly done.** OpsFloor shows every Claude Code agent on this computer on one page, with its status, the moment it changes. The tree of
all sites, the light for "who needs you", Codex and the chat come in the next sprints.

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
- **Each start opens one more tab.** `npm start -- --no-browser` does not. A tab or a bookmark that you have already goes on working.
- **To stop it,** press Ctrl+C in its window, or close the window. An open page says that it has no news, and goes on by itself after the next start.
  After Ctrl+C the prompt can come back about a second before the line "OpsFloor has ended".
- **When a browser is refused,** stop OpsFloor and start it again. That lets in the browser that opens.
- **When it is not the browser that you want,** open the file that OpsFloor names at its start in yours. Windows can have one browser for such a file and another
  for links, and each browser has to be let in once.
- **When the port is taken,** OpsFloor probably runs already, in another window.
- **To bring it up to date:** stop it, `git pull`, and start it again.
- **`npm start -- --help`** shows what else it can be told.

On Linux and macOS it is the same, with Git, Node and rustup from wherever you get them. macOS was not tried.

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
| [docs/handoff-mvp-sprint01.md](docs/handoff-mvp-sprint01.md) | Where sprint 01 stands, and how it starts |
| [docs/adr/](docs/adr/README.md) | The decisions so far, each with its reason |
| [docs/existing-tools.md](docs/existing-tools.md) | What the Claude app, Codex, T3 Code and others can and cannot do |
| [docs/call-button.md](docs/call-button.md) | Draft: how an agent says that it needs Terry |
| [AGENTS.md](AGENTS.md) | Rules for any agent that works here |

The work itself is on the OpsFloor board in localswim. Cards tagged `#mvp` come first, and `#postmvp` later.

## License

[MIT](LICENSE)
