# OpsFloor

**One screen that shows every AI agent working for you, whichever lab made it and wherever it runs, and says at a glance
whether any of them needs you.**

The picture behind it is a joint operations floor. Units from many services are on one big board, each with its designation, and
the right one gets the job. Here the units are coding agents: Claude Code and Codex today, on a laptop or on AWS hosts, with
room for a third lab later.

## Status

**The first sprint is being built, and nothing can be used yet.** The shared types and the checks are here, and the parts that build on them come next.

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
