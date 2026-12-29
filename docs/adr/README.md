# Decisions

RFC 2119 keywords; the capitals are load-bearing. One file for each decision, numbered in the order they were made.

- **Accepted:** Terry decided it, or said yes to a proposal of the architect. The file says which.
- **Proposed:** the architect recommends it, and Terry has not said yes or no. Nobody SHOULD build on it as if he had.
- **Replaced:** a later decision took its place. The file stays, and names that decision.

A decision MUST NOT be deleted. The status here MUST match the one in the file.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-use-what-exists-first.md) | Use what exists first, and build only the missing view | Accepted, with one question reopened |
| [0002](0002-web-page-first-on-one-rest-api.md) | A web page first, on one REST API that a native client can use later | Accepted |
| [0003](0003-no-lab-is-special.md) | No lab is special | Accepted |
| [0004](0004-needs-terry-is-an-active-signal.md) | "Needs Terry" is an active signal, never inferred | Accepted, with one open question |
| [0005](0005-chat-is-in-the-mvp.md) | Chat is in the MVP: who on the left, talk in the middle, work on the right | Accepted, if a test succeeds |
| [0006](0006-read-agents-from-records.md) | Agents are read from what their apps record, never from their chats | Accepted |
| [0007](0007-localswim-keeps-the-cards.md) | localswim stays the only place for cards | Accepted |
| [0008](0008-localhost-until-sign-in.md) | OpsFloor listens on the laptop alone until it has a sign-in | Accepted |

## Still open

- Language, framework and where data is kept (`#0003`).
- How a collector on an AWS host sends what it sees (`#0011`).
- Who may write in a chat that another app has open, and whether the page starts agents ([0005](0005-chat-is-in-the-mvp.md)).
- Whether a fork of T3 Code gets us to the MVP sooner ([0001](0001-use-what-exists-first.md)).
- Whether moving a card to Needs Terry is the call button ([0004](0004-needs-terry-is-an-active-signal.md)).
