# 0006: Agents are read from what their apps record, never from their chats

**Status: Accepted.** The architect proposed it on 2026-12-29, and Terry accepted it on 2026-12-29.

**Why.** Both labs' apps write a file for each session on the machine where it runs, with its subagents. So who runs, under whom and with which model can be read, with no guess by a model.

**Decision.**
- A collector on each machine reads those records and sends a list of agents to the API.
- It sends no text of a conversation, apart from a session's title.
- A host that stops reporting is shown as unknown, and never as calm.

**Hard parts.** The architect on AWS has its parent on the laptop, and neither side's files may hold that link (`#0011`). A Codex dev
lead that a Claude architect starts is only a command to the Claude app (`#0022`). A format can change with any version.

**Corrected the same day.** This said that agentspace's `agentspace-agents` already reads both labs' files for this. It does read them, but
it is a report on a recording, made afterwards, and not a list of who runs now. Its way of finding subagents is still worth a look.
