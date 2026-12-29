# The design of the MVP

**Status: Proposed, 2026-12-29 (`#0003`).** Terry has not said yes. RFC 2119 keywords; the capitals are load-bearing.

## What Terry says yes to

1. **One Rust program on the laptop** does everything behind the page.
2. **The page is TypeScript with Svelte,** and no other layer on top.
3. **Everything is pushed.** Nothing asks "anything new?" on a timer.
4. **OpsFloor keeps very little.** Chats stay in the labs' own records, and cards stay in localswim.
5. **agentspace gets a small release** for the AWS part.

## How it fits together

```mermaid
flowchart LR
  subgraph Laptop
    C[Claude chats] -->|file changes| O
    X[Codex server] -->|events| O
    L[localswim] -->|its live events| O
    O[OpsFloor in Rust] <-->|REST, and live events| P[The page]
  end
  H[Collector on an AWS host] -->|stream over SSH| O
```

## What it is built with

| Part | Choice | Why this one |
|---|---|---|
| **Back end** | Rust with axum | Terry: "Rust is #1 with go #2". The native client can share its types later. The cost is under "Talking to agents" |
| **Page** | TypeScript, Svelte | Much of the page changes while Terry types, which is hard to get right by hand. Solid or Preact would do as well. Terry named Svelte. No router, no component library |
| **API** | JSON under `/api/v1` | The Rust code generates its OpenAPI description, and the page's types come from that |
| **Live changes** | Server-sent events | One way, over plain HTTP. Orders to agents go by REST |
| **Storage** | One SQLite file | Holds which chats OpsFloor started, links between parents and children, pins, and when each call began and ended |

## What an agent is

The same fields for every lab. A field that a lab does not report is empty, and never guessed.

| Field | Holds |
|---|---|
| `id`, `lab_id` | OpsFloor's own ID, and the lab's |
| `parent`, `parent_from` | Who started it, of any lab and on any machine. Then how we know: from the lab's record, from OpsFloor, or set by Terry |
| `kind` | Session or subagent |
| `lab`, `model`, `effort` | For the first logo |
| `site` | Laptop, an AWS host or another machine, for the second logo |
| `project`, `folder`, `ticket` | Where it works, and on which card |
| `title` | The session's title |
| `status` | `working`, `waiting`, `idle`, `ended` or `unknown` |
| `waiting_for` | `permission`, `answer` or `other` |
| `commands` | How many shell commands run under it |
| `owner`, `open_url` | Whether OpsFloor started it, and the link that opens it in its own app |
| `seen_at` | When its machine last reported |

## The API

| Call | Does |
|---|---|
| `GET /agents`, `/projects`, `/sites`, `/calls` | Who runs, for what, where, and who needs Terry |
| `GET /events` | Pushes each change of those, and answers as they are written |
| `GET /agents/{id}/messages` | Reads a chat. Each message says who it is `from`, so that two agents can share one chat later (`#0020`) |
| `POST /agents` | Starts an agent on the laptop (`#0027`) |
| `POST /agents/{id}/messages`, `/answers`, `/stop` | Talks to it. Refused for a chat that OpsFloor did not start |

## How news arrives

Terry, 2026-12-29: "yeah I prefer push based tech to polling".

- **Claude on the laptop:** Claude Code keeps a small status file for each running session. OpsFloor watches that folder. Tried: the change
  to `waiting` arrived 0.02 seconds after Claude asked for permission. The files are not documented. `claude agents --json`
  is, and says the same, so OpsFloor reads it once at its start and whenever a file looks wrong.
- **Codex:** one Codex server, started by OpsFloor, pushes the events of its own chats. For all others OpsFloor watches the session files.
- **localswim:** its live events cover up to 100 boards, with a heartbeat every 15 seconds. It needs no change.
- **AWS hosts:** the same collector, built for Linux, writes its changes into one SSH connection that the laptop opens. No host calls in.
- **Silence is not calm.** Every stream has a heartbeat. After 45 seconds without one, that machine's agents are `unknown` and gray.

## Talking to agents

Each lab is one adapter with five actions: start, send, answer, stop and read. A third lab is a third adapter.

- **Codex** goes through `codex app-server`, which is documented and marked experimental.
- **Claude** goes through the `claude` command. **This is the price of Rust:** Claude's own library is for TypeScript and Python only. The
  flags are documented, and the messages that carry a permission prompt are not. They worked on 2.1.358.
- **So an update can break it.** When either command has a new version, OpsFloor MUST run a short throwaway chat before it uses that
  version for real, and MUST say on the page if that fails.
- **The way back** is the [ACP adapter for Claude](existing-tools.md#acp-the-agent-client-protocol), which uses Claude's own library. It
  replaces one adapter and nothing else. Not tried.
- **A restart of OpsFloor cuts off an answer that is being written.** So OpsFloor MUST NOT restart itself while an agent works.

## Safety

- OpsFloor listens on `127.0.0.1` only. It MUST refuse a request whose `Host` or `Origin` is not its own, or that lacks its secret.
- **What that does not stop:** an agent that runs as Terry on the laptop can read the secret, as it can read his other files.
- Text from an agent MUST be shown as text, and never run as part of the page.

## What we need from agentspace

Terry, 2026-12-29: "I own localswim and agentspace so we can get releases slotted in to meet our needs".

1. **News of a host that starts or stops,** pushed to the laptop. Without it, OpsFloor would have to connect to find out.
2. **A place for the collector** on each host, installed and updated by agentspace.
3. **The link from a keeper to its architect,** which crosses two machines.
4. **Its word on two switches it has.** An SSH connection starts a stopped host, and can count as a sign of life. Both cost money.
   `AGENTSPACE_NO_START` and `AGENTSPACE_NO_PROOF` look like the answer (read, not tried).

## The order of work

1. **See the laptop:** Claude's agents and the API (`#0006`, `#0008`), then the tree and the light (`#0010`, `#0009`). Useful from here on.
2. **See the rest:** Codex (`#0007`) and the AWS hosts (`#0011`), side by side. agentspace hears about its part on the first day.
3. **Talk:** start an agent and chat with it (`#0027`, `#0025`).
4. **Watch the work:** the right side, and the Inactive folder (`#0026`, `#0012`).
5. **One week of real use** (`#0014`).

## Not known yet

- Whether a prompt inside the Claude or Codex app itself shows up as `waiting`. Step 1 tests it, because the light depends on it.
- Whether Terry's own subscriptions may be used this way ([ADR 0005](adr/0005-chat-is-in-the-mvp.md)).
