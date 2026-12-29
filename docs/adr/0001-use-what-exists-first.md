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
