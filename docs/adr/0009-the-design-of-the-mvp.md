# 0009: The design of the MVP

**Status: Accepted.** The architect proposed it on 2026-12-29. Terry, the same day: "I approve the design, don't build yet".

**Decision.** [design.md](../design.md) holds it. In short:
- One Rust program on the laptop does everything behind the page.
- The page is TypeScript with Svelte, and no other layer on top.
- News is pushed from every source, with a heartbeat. Nothing asks on a timer.
- Chats stay in the labs' own records and cards in localswim. One SQLite file holds the rest.
- agentspace gets a small release for the AWS part. localswim needs no change.

**What it costs.** Claude's own library is for TypeScript and Python only. OpsFloor drives the `claude` command instead, and the messages that
carry a permission prompt are not documented. So OpsFloor tries each new version on a throwaway chat first.

**Work does not start with this decision.** Terry says when to build.
