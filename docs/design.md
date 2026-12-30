# The design of the MVP

**Status: Accepted** ([ADR 0009](adr/0009-the-design-of-the-mvp.md)). Terry, 2026-12-29: "I approve the design, don't build yet". RFC 2119 keywords; the capitals are load-bearing.

## In short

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
| `project`, `folder` | Where it works |
| `ticket` | The card that it works on, whole: its number, title, board and link |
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
| `GET /light` | Whether anybody needs Terry, with the calls and with what OpsFloor cannot see |
| `GET /events` | Pushes each change of those, and answers as they are written |
| `GET /agents/{id}/messages` | Reads a chat. Each message says who it is `from`, so that two agents can share one chat later (`#0020`) |
| `POST /agents` | Starts an agent on the laptop (`#0027`) |
| `POST /agents/{id}/messages`, `/answers`, `/stop` | Talks to it. Refused for a chat that OpsFloor did not start |

## How news arrives

Terry, 2026-12-29: "yeah I prefer push based tech to polling".

- **Claude on the laptop:** Claude Code keeps a small status file for each running session. OpsFloor watches that folder. Tried: the change
  to `waiting` arrived less than 0.2 seconds after Claude's request, in the Claude app too. The files are not documented. `claude agents --json`
  is, and says the same, so OpsFloor reads it once at its start and whenever a file looks wrong.
- **Codex:** one Codex server, started by OpsFloor, pushes the events of its own chats. For all others OpsFloor watches the session files.
- **localswim:** its live events say that something changed on some board, with a heartbeat every 15 seconds. OpsFloor then asks which one ([tried](existing-tools.md#terrys-own-tools)). It needs
  no change. OpsFloor does it since `#0061`: on the laptop, a card that was moved lit the light 0.37 seconds after the command began (measured once, on 2026-12-30).
- **AWS hosts:** the same collector, built for Linux, writes its changes into one SSH connection that the laptop opens. No host calls in.
- **Silence is not calm.** Every stream has a heartbeat. After 45 seconds without one, that machine's agents are `unknown`, and the light is caution tape unless a call is known.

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

- OpsFloor listens on `127.0.0.1` and `::1` only, and MUST NOT start with one of them while another program has the other: the browser could give that
  program the secret. It MUST refuse a request whose `Host` or `Origin` is not its own, or that lacks its secret.
- The page's address is `http://opsfloor.localhost:8822`. How the browser gets the secret is in [the contract](contract.md).
- **What that does not stop:** an agent that runs as Terry on the laptop can read the secret, as it can read his other files.
- **Nor this:** while OpsFloor is not running, another program can take its port, and an open page then sends it the secret, which stays good. That
  matters for another user of the laptop or a container, since a program of Terry's can read the file anyway. Deleting the file makes a new secret.
- Text from an agent MUST be shown as text, and never run as part of the page.

## What we need from agentspace

Terry, 2026-12-29: "I own localswim and agentspace so we can get releases slotted in to meet our needs".

1. **News of a host that starts or stops,** pushed to the laptop. Without it, OpsFloor would have to connect to find out.
2. **A place for the collector** on each host, installed and updated by agentspace.
3. **The link from a keeper to its architect,** which crosses two machines.
4. **A connection that never costs money.** An SSH connection starts a stopped host, and can count as a sign of life. agentspace's keeper
   says that `AGENTSPACE_NO_START` and `AGENTSPACE_NO_PROOF` prevent both, with one gap: on connecting, agentspace sometimes sends a token
   over a second connection, which does count. That gap needs closing on its side.

So the collector MUST NOT write anything that agentspace takes for a sign of life, and OpsFloor MUST NOT reconnect in a tight loop. An
idle host then stops as usual, and the connection drops with it.

## The order of work

Terry, 2026-12-29: "Each sprint ends in a demo". A sprint is done when Terry has passed its demo, and not before.

| Sprint | Demo | Can start after |
|---|---|---|
| `#0028` MVPSprint01: See every Claude agent on the laptop | `#0029` Live Claude agent list | Terry's word |
| `#0030` MVPSprint02: The tree, and the light that says who needs Terry | `#0031` N3T light turns on | Demo 01 |
| `#0032` MVPSprint03: Codex joins the tree | `#0033` Both labs, one tree | Demo 02 |
| `#0034` MVPSprint04: AWS hosts join the tree | `#0035` AWS agents join in | Demo 02, and the agentspace release |
| `#0036` MVPSprint05: A Claude architect leads a Codex dev lead | `#0037` Opus drives Astra | Demo 03 |
| `#0038` MVPSprint06: Start an agent from the page | `#0039` Start agents from page | Demo 03 |
| `#0040` MVPSprint07: Talk to any agent in the middle of the page | `#0041` Chat with both labs | Demo 06 |
| `#0042` MVPSprint08: The work on the right, and only what is in play | `#0043` Whole floor, one screen | Demo 07 |
| `#0044` MVPSprint09: A week of real use | `#0045` One real work week | Demos 04, 05 and 08 |

## Not known yet

- How a prompt that Codex's automatic reviewer answers can be told from one that it passes on to Terry. A prompt inside the Codex app itself can be seen, by a hook ([tried](existing-tools.md#a-chat-in-the-codex-app) on 2026-12-30).
- Whether a prompt can be seen on an AWS host. A chat of the Claude app that runs on an AWS host is not tried (`#0034`).
- How long `waiting` stays on after Terry's click in the Claude app. For a `claude -p` that got its answer from a program, the light was off 0.02 seconds later on the laptop (measured once,
  on 2026-12-30).
- Whether Terry's own subscriptions may be used this way ([ADR 0005](adr/0005-chat-is-in-the-mvp.md)).
