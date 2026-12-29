# 0003: No lab is special

**Status: Accepted.** Terry, 2026-12-29: "Want a lab-agnostic/-indepedent piece of glass where I can mix and match".

**Decision.**
- Nothing in the API or on the page MAY be named after one lab or need one.
- Each lab is an adapter. A third lab MUST fit without a change of the schema or the page.
- A parent and its child MAY be of different labs, and the schema MUST allow it from the first day. An Opus architect with an Astra
  dev lead is the case that Terry wants most (`#0022`).
- The MVP watches agents, starts them on the laptop, and talks to those ([ADR 0005](0005-chat-is-in-the-mvp.md)). The API MUST leave room
  for tasking agents on other machines without a new version of what is there (`#0023`).

**The adapters are the architect's design** for what Terry asked, and `#0003` settles them.
