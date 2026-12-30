# The call button

RFC 2119 keywords; the capitals are load-bearing. Draft for Terry, 2026-12-29. Nothing here is built.

**Not in the MVP.** The Needs Terry lane is the call button there. Terry, 2026-12-29, on a card in Needs Terry: "maybe STILL is the call button".
[ADR 0004](adr/0004-needs-terry-is-an-active-signal.md) says why. This draft then stays for the two cases
that the lane misses: an agent that is frozen on a permission prompt, and one that has no card.

**An agent that cannot go on without Terry presses a button, and a light comes on where Terry already looks.** It works like
the call button on an airplane: somebody pressed it, it says which seat, and it stays on until it is answered.

## The rule that everything else follows

Terry, 2026-12-29: "I want it to be an active signal, rather than AI inferred from text in session."

- **A call MUST come from a press:** a command that the agent runs, or a fixed event of its app.
- **No program MAY raise or clear a call by having a model read a chat.**

## Where it lives

**In localswim.** Terry spends most of his day there, and every agentspace host already has its command. Swimcoach's command
and token are on the laptop alone, so an agent on AWS could not press a button there.

## Pressing it

The names are a proposal. localswim's architect settles them.

```sh
localswim call raise --ticket 0199 "Merge now, or wait for PSC030?"
localswim call clear
localswim call list
```

A call holds the board, the agent's name, its lab, its host, its session, the ticket if there is one, one sentence of at most
200 characters, and when it was raised.

- **An agent MUST raise a call when its work has stopped and only Terry can start it again.** The sentence MUST say what he has to do.
- **An agent MUST NOT raise one to say that it is done.** That is what Ready For Review is for.
- **A session has one open call at most.** A second one replaces the first one's sentence.
- **A call MUST NOT move a card.** The Needs Terry lane says that work is stuck. A call says that an agent is.

## When the agent cannot press it

An agent that is stopped at a prompt cannot run a command, so its app presses for it, through a hook.

| | Claude Code | Codex |
|---|---|---|
| **Waits for permission** | `Notification`, `permission_prompt`: after about 6 seconds | `PermissionRequest`: just before it asks |
| **Asks a question** | `PreToolUse` on `AskUserQuestion` | No documented event, so the agent MUST press first |
| **Prompt is over** | `PostToolUse`, `PostToolUseFailure`, `Stop` or `Interrupt` | `PostToolUse`, `Stop` or `Interrupt` |

These come from both labs' documentation. In the Claude app, `Notification`, `PreToolUse` and `Interrupt` were tried on 2026-12-29, and so was
`PermissionRequest`, which runs there at once for a permission and for a question. Codex's are not tried. Codex runs a hook only after somebody has trusted it.

## Turning it off

- **The agent MUST clear its call as soon as Terry has answered.** Terry MAY clear any call with one click.
- **An agent that withdraws its question MUST clear its call too.** On 2026-12-29 the Claude app kept its yellow dot for a question
  that had been withdrawn.
- **A hook MUST clear only a call that a hook raised.**
- **`UserPromptSubmit` MUST NOT clear a call.** Claude Code also sends it for turns that it starts by itself.
- **A call MUST NOT expire.** It shows its age, so one from an agent that died looks old, and never looks answered.

## What Terry sees

At the top of every board, for all boards together:

| State | Text | Look |
|---|---|---|
| **Somebody calls** | `2 AGENTS NEED TERRY` | Yellow. A click lists who, where, which ticket, what for and since when |
| **Nobody calls** | `NO AGENTS NEED TERRY` | Calm |
| **localswim cannot tell** | `CALLS UNKNOWN` | Gray. It MUST NOT look like "nobody" |

## Done when

1. A Claude and a Codex agent, each on the laptop and on an AWS host, raise a call, and the light is on within 5 seconds.
2. A permission prompt in each lab's app turns it on with no help from the agent, and answering turns it off.
3. An agent that is killed during a call leaves its light on.
4. With localswim stopped, the board says `CALLS UNKNOWN`.
5. For one week of real work, Terry notes each time that an agent waited with no light. Those misses say whether to trust it.

## Not in the first version

- **His phone.** That is `#0018`, and which app does it is open.
- **A host while the laptop is off.** The board does not reach it then either.
- **What hosts cost and who holds them.** That is agentspace's `#0645`, and OpsFloor SHOULD NOT build it twice.
