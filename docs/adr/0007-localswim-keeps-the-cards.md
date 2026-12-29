# 0007: localswim stays the only place for cards

**Status: Accepted.** The architect proposed it on 2026-12-29, and Terry accepted it on 2026-12-29.

**Why.** Terry runs his projects from localswim. A second place to move cards would make him ask which one is right.

**Decision.**
- OpsFloor reads cards through localswim's API, and shows those in motion for the project that Terry picked.
- To move or edit a card, a click opens it in localswim.
- A change that localswim needs, such as a call button, belongs to localswim's own project and board.

**A limit that shaped this.** localswim forbids other pages to embed it (`frame-ancestors 'none'`), so its board cannot sit inside
OpsFloor's page.
