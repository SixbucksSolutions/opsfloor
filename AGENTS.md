# AGENTS.md

RFC 2119 keywords; the capitals are load-bearing. For any agent, of any lab, that works in this repository.

## Read first

1. [docs/vision.md](docs/vision.md): what Terry wants, and the words we use for it.
2. [docs/adr/README.md](docs/adr/README.md): what is decided, and what is only proposed.
3. [docs/existing-tools.md](docs/existing-tools.md), before you say that a tool can or cannot do something.

## Where things live

- **Work is on the OpsFloor board in localswim,** and not in this repository. A card is written as `#` and four digits: `#0012`.
- **Every card MUST say `#mvp` or `#postmvp`** in its description or in a comment. localswim has no field for tags, and its search
  covers both places.
- **P0 to P3 are for the MVP alone.** Terry, 2026-12-29: "P0-P3 are reserved for MVP critical path". A `#postmvp` card MUST be P4 or
  lower, and every `#mvp` card MUST stand under the epic of a sprint.
- **An epic is a sprint, and each sprint ends in a demo.** The epic's card is `MVPSprint01: ` and a description, and its demo is
  `MVPDemo01: ` and three or four words. The demo is Terry's to run, and only his pass ends the sprint.
- **A story MUST be named `E_MVPSprint01-T01-S01: ` and a description.** E is the epic, T the turn and S the story, which counts from 01
  again in each turn. The story's card stands right under the epic's, and a turn has no card, as on agentspace's and Xpired's boards.
- **Knowledge that outlives a card MUST be here:** a decision in `docs/adr/`, a finding about a tool in
  `docs/existing-tools.md`, and a change of what Terry wants in `docs/vision.md`.
- **A fact that an agent keeps in its private memory MUST also be here,** in the same piece of work.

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

- **`main` is the only long-lived branch.** The first commits, which are documents alone, go to it directly. Whether later work
  needs pull requests is Terry's to say, and has not been asked.
