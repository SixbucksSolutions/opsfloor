# Decisions

RFC 2119 keywords; the capitals are load-bearing. One file for each decision, numbered in the order they were made.

- **Accepted:** Terry decided it, or said yes to a proposal of the architect. The file says which.
- **Proposed:** the architect recommends it, and Terry has not said yes or no. Nobody SHOULD build on it as if he had.
- **Replaced:** a later decision took its place. The file stays, and names that decision.

A decision MUST NOT be deleted. The status here MUST match the one in the file.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-use-what-exists-first.md) | Use what exists first, and build only the missing view | Accepted |
| [0002](0002-web-page-first-on-one-rest-api.md) | A web page first, on one REST API that a native client can use later | Accepted |
| [0003](0003-no-lab-is-special.md) | No lab is special | Accepted |
| [0004](0004-needs-terry-is-an-active-signal.md) | "Needs Terry" is an active signal, never inferred | Accepted |
| [0005](0005-chat-is-in-the-mvp.md) | Chat is in the MVP: who on the left, talk in the middle, work on the right | Accepted |
| [0006](0006-read-agents-from-records.md) | Agents are read from what their apps record, never from their chats | Accepted |
| [0007](0007-localswim-keeps-the-cards.md) | localswim stays the only place for cards | Accepted |
| [0008](0008-localhost-until-sign-in.md) | OpsFloor listens on the laptop alone until it has a sign-in | Accepted |
| [0009](0009-the-design-of-the-mvp.md) | The design of the MVP: Rust, a TypeScript page with Svelte, and pushed news | Accepted |
| [0010](0010-strict-but-sane-linting.md) | Linting is as strict as is sane, and every warning is an error | Accepted |
| [0011](0011-language-servers.md) | Every language has a language server, and agents use it | Accepted |
| [0012](0012-latest-stable-versions.md) | Everything is at its latest stable version, and pinned | Proposed |

## Still open

- When building starts. Terry says so.
- What agentspace has to add for the AWS hosts (`#0011`).
- Whether ADR 0012 holds here.
