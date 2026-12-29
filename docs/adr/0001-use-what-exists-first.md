# 0001: Use what exists first, and build only the missing view

**Status: Accepted.** Terry, 2026-12-29.

**Why.** Terry hoped for an integration project: "What I'm hoping: we don't have to make a Special Snowflake skin for Terry". He also
said that he is not good at finding what his tools can already do, and may be "holding it wrong". And: "my vision for what I want
feels hard to meet, hence the custom OpsFloor data presentation may become a thing".

**Decision.**
- Before OpsFloor builds something, we MUST check whether a tool that Terry has can do it, and write down the answer.
- OpsFloor MUST NOT be a fork or a skin of another app.
- It builds the view that no app has: one tree of all agents of all labs and sites, with who needs Terry on top.

**What the check found.** No app that we looked at shows that tree ([existing-tools.md](../existing-tools.md)). None of the other
apps has been used yet: this rests on their documentation. One wish needed no code: the Claude app's sidebar sections gave Terry
his Inactive folder on the same day.

**Looked at again: a fork of T3 Code, to get to the MVP sooner.** Later the same day, Terry: "T3 is MIT as well so we can fork it for our
needs as one possible avenue of exploration. Forks scare me about staying current with upstream but calling it out maybe as an MVP
accelerator and then we go our own way based on what we learned". The design that he then approved
([0009](0009-the-design-of-the-mvp.md)) is a program of our own, so "MUST NOT be a fork" stands.

| Way | Gives | Costs |
|---|---|---|
| **Fork it, and never merge from upstream again** | Chat with both labs on the first day | More than 22,000 TypeScript files that are not ours. Its sidebar has no subagents, and N3T would have to be built into it |
| **Copy its Claude and Codex adapters, with their MIT notice** | Code for chat that works | About 32,000 lines, tied to the rest of T3 Code |
| **Run the ACP adapters as programs of their own** | One protocol for both labs and for a third one, kept up to date by others | We depend on two more projects, and have not tried them |
| **Talk to each lab's own interface** | The least between us and the lab. Tried for both, and it works | We follow each lab's changes ourselves |

The architect recommends the last two, and T3 Code as a place to look up how a hard case is solved. The first recommendation was to copy its
adapters, before their size was known. [existing-tools.md](../existing-tools.md) has what was tried. The tests of `#0024`
worked on the labs' own interfaces with about 60 lines for both labs together, which is a test and not a product.
