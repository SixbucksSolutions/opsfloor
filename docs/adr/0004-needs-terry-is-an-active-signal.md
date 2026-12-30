# 0004: "Needs Terry" is an active signal, never inferred

**Status: Accepted.** Terry, 2026-12-29: "I want it to be an active signal, rather than AI inferred from
text in session".

**Decision.**
- The light MUST come from a deliberate act or a fixed event: a card moved to Needs Terry, a command, or a hook of the agent's app.
- No program MAY raise or clear it by having a model read a chat.
- A card in the Needs Terry lane of any localswim board lights it. Terry on swimcoach: "Red is "a card in needs terry"".
- OpsFloor reads that lane from localswim itself.
- When OpsFloor cannot tell, the light is gray, and MUST NOT look calm.

**Added on 2026-12-30.** Terry, on four suggestions of the architect for sprint 02 (`#0030`): "Take all four".
- **An agent signs its card** with the link to its own chat, when it starts on the card and when it moves it to Needs Terry. OpsFloor finds the agent of a card by that
  signature alone, and MUST NOT guess it. The exact form is the work of `#0058`.
- **"Needs Terry" is yellow** on the whole page. Terry's "Red" above was about swimcoach.
- **All open boards count,** and not only the pinned ones.
- **A known call wins over a silent source.** The light then stays yellow and MUST say that there may be more. It is gray when no call is known and a source is silent.

**Why not the Claude app's own yellow dot.** On 2026-12-29 it was wrong in both directions at the same time:
- MileageDollarTracker had a card in Needs Terry, a demo that only he can do. The Claude app showed nothing yellow for that project,
  and swimcoach was red.
- Xpired's session stayed yellow for a question that had been withdrawn. Nothing there needed him.

**In the MVP, the lane is the call button.** The accepted design ([0009](0009-the-design-of-the-mvp.md)) needs no change in localswim, so a
separate button waits until after the MVP (`#0004`). Terry, on a card in Needs Terry: "maybe STILL is the call button". It works like
this: an agent moves its card and says in one line what it needs, and there is nothing new to build. Two cases stay
uncovered: an agent that is frozen on a permission prompt, and one that has no card. Tests on
2026-12-29 found a way to cover the first with no hook, because both labs report it as a status: `claude agents --json` says that a
session waits, and for what, and Codex's server says `waitingOnApproval`. A prompt inside the Claude app
shows up in the same way, [tried the same day](../existing-tools.md#can-another-program-see-that-a-chat-in-the-claude-app-waits-for-terry). Not tested: a prompt inside the
Codex app, and an AWS host. The draft of a separate button is in [call-button.md](../call-button.md).

**To watch.** An old card in Needs Terry keeps the light on for good, and then nobody trusts it. That day, two of the three cards
that would light it had not been touched since 2026-11-12.
