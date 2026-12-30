# How an agent signs its card

RFC 2119 keywords; the capitals are load-bearing. For whoever builds a reader of signatures, and for whoever changes the rule that agents follow. An
agent signs a localswim card with the link to its chat, so that "Answer" on OpsFloor's page opens the right one. A program reads that with no model
([ADR 0004](adr/0004-needs-terry-is-an-active-signal.md)).

## The two comments

**When an agent starts on a card,** it posts a comment that ends with its signature. Text before it is allowed, and not needed:

```text
Signed: claude://claude.ai/epitaxy/local_00000000-0000-4000-8000-000000000001
```

**When it needs Terry,** it posts a call, and then the card goes to Needs Terry:

```text
Needs Terry: Say yes or no to the new name of the program.
The two names are in the description.
Signed: claude://claude.ai/epitaxy/local_00000000-0000-4000-8000-000000000001
```

- **The agent in whose chat Terry has to answer posts the call,** also where another one moves the card. Who moves it is each project's rule.
- **The call comes before the move,** so that the light has the words from its first moment.
- **A wrong comment is put right by a new one.** We found no command in localswim that changes or deletes a comment.

## The rule for agents

This is the text for Terry's global CLAUDE.md. **Terry agreed to it on 2026-12-30:** asked whether it should go in, with yes as the architect's recommendation, Terry said "whatever you recommend".
The keeper puts it there. **A change of this text MUST NOT go into that file before Terry has said yes to it.**

```markdown
## Sign your localswim card, so that Terry's "Answer" opens your chat

RFC 2119 keywords; the capitals are load-bearing.
- You MUST post a signed comment on a localswim card when you start work on it, and another one of its own each time you need Terry, before the card goes to Needs Terry. Who moves the card is the project's rule.
- The last line of a signed comment MUST be `Signed: ` and the link to your chat, with nothing else on that line. In Claude, the link is `claude://claude.ai/epitaxy/` with the value of the environment variable `CLAUDE_CODE_HOST_SESSION_ID` right behind it, also in a subagent and under `claude -p`.
- The first line of the comment that calls Terry MUST be `Needs Terry: ` and one sentence, which starts with a capital and says what he has to do.
- If that variable is empty, or you are not allowed to read it, you MUST leave out the `Signed: ` line and MUST post the comment all the same. You MUST NOT make up a link or use another chat's.
```

### Tried

On 2026-12-30 with Claude Code 2.1.358, on the development host and on the laptop: a fresh `claude -p` in an empty folder got this rule as its only CLAUDE.md, and a throwaway card that only Terry could answer.
It was told not to move the card, since that lane calls Terry for real. So the move itself is not part of this trial.

| Who | Start | Call |
|---|---|---|
| **On the laptop, with Windows:** `--model opus` at high effort, started by the keeper. On the host, that name gave Opus 5.6 | Right | Right |
| **On the host, with Linux:** Opus 5.6/high, Sonnet 5.6/medium and Haiku 5.5/low, one run each | Right | Right |
| **Opus 5.6/high, with Terry's global CLAUDE.md beside the rule** | Right | Right |
| **Opus 5.6/high, which gave the card to a subagent** | Right | Right |
| **Opus 5.6/high, without the variable** | No signature, as it should be | Right, with no signature |

**What to do when the agent is not allowed to read the variable was added after these runs.** On 2026-12-30, a `claude -p` with Opus 5.6 that was allowed
nothing but `localswim` could not read it, and then posted neither the start nor the call: the rule spoke only of an empty one. So nobody would have been called (`#0061`).
With the new line, tried on the same day on the host: six runs of `claude -p` that were allowed nothing but a stand-in for localswim, with Opus 5.6/high, Sonnet 5.6/medium and Haiku 5.5/low, each
with the variable set and not set. All six posted the call, and none signed or made up a link. Haiku left out the comment of the start once.

An earlier wording did not ask for a comment of its own or for a capital. With it, Haiku made one comment of the start and the call, and most calls began with a small letter.

## Reading one comment

1. **Cut the text into lines** at each line feed. Take spaces, tabs and carriage returns off the end of each line, and then drop the empty lines at the start
   and at the end of the comment.
2. **The first line is a call** when it begins with `Needs Terry:`, in exactly these letters. What follows, without the spaces and tabs around it, is what Terry
   has to do.
3. **The last line is a signature** when it is `Signed:`, one space and a link of a [known form](#the-known-links), and nothing else.
4. **The last line is a broken signature** when it is not a signature, and yet begins with `signed` and a colon. For this step alone, capitals do not matter,
   nor do spaces, tabs, `*`, `_`, `` ` ``, `#` and `-` before the word, or spaces, tabs, `*`, `_` and `` ` `` between the word and the colon.
5. **Everything else is text.** A signature in the middle of a comment, in a quote or in a block of code does not count, and neither does a link alone.

**A comment by a person neither signs nor calls,** whatever it says. localswim gives each user a `kind`, which is `human` for Terry. All agents are one user, so the author does
not say which agent it was.

### The known links

| Lab | The link | How we know it |
|---|---|---|
| **Claude** | `claude://claude.ai/epitaxy/` and an ID | Tried on 2026-12-30, for a chat on the laptop |
| **Codex** | `codex://threads/` and an ID | Read. How an agent learns its own ID is open (`#0005`) |

- **An ID is one or more of the letters A to Z and a to z, digits, `_` and `-`.** One that begins with `CLAUDE_CODE_` is the name of the variable instead of its value, and is
  broken.
- **A new lab is a new row,** and changes nothing else.
- **A link of any other form is broken, and the page MUST NOT offer it for a click.** Comments are text that anybody with access to the board can write, and a link can start a
  program.
- **The reader passes the link on letter by letter.** Whether an agent on the floor has it is for the floor to say.

## Reading a card

**One comment answers both questions: what is needed, and whose chat to open.** The reader never takes the words from one comment and the agent from another.

**A card in Needs Terry:**

1. **Its call is the newest comment with a call that was posted after the card last left Needs Terry.** If it never left it, every comment counts. So a call that Terry has
   answered does not come back when the card does.
2. **What is needed** is what the call says. **The agent** is the one that signed the call. If its signature is broken or missing, there is no agent.
3. **When the call has no words, the card's title says what is needed.** The agent is still the one that signed the call.
4. **Without such a call, the card's title says what is needed, and there is no agent to answer.** The reader MUST NOT name the one that works on the card, since nothing says that this
   agent asked.

**Who works on a card,** for the tree alone:

1. **It is the newest comment that has a signature, or a broken one, and no call.** A call says whom to answer, and not who does the work.
2. **If that signature is broken, nobody is known to work on the card.** An older one MUST NOT take its place, since somebody else may have taken over.

| Case | What counts |
|---|---|
| **Two agents signed** | The newer signature, for the call and for the work, each by itself |
| **Two agents called** | The newer call alone. The older one is not shown, and it is lost when the card leaves the lane, even if Terry answered only the newer one |
| **The card moved with no call** | The title, and no agent to answer, whoever works on the card |
| **One agent signed twice** | The newer comment. The agent stays the same |
| **Two signatures in one comment** | The last line |
| **A subagent, or a chat started with `claude -p`** | It signs with the link of the chat that started it. [Why](#whose-link-an-agent-finds) |
| **An agent without a link** | It calls with no signature. The light says what is needed, and names no agent |

- **A signature does not run out.** Whether the work still goes on is for the card's lane to say, and an archived card has nobody who works on it.
- **An archived card does not call,** also when it still stands in a Needs Terry lane.
- **`localswim comment list` gives 50 comments unless told otherwise.** The reader MUST go on with `next_cursor` until it has what it looks for, or the list ends.
- **What is needed is plain text,** and the page MUST show it as such.

### Which comment is the newest

**The number `revision` in the board's activity says it, and the time does not.** Times are in whole seconds, and an agent can post its start and its call within one. Both
comments of the trial on the laptop have the same `created_at`.

1. **Each comment and each move has an entry in the activity,** with a `revision` that only grows. The `resource_id` of a comment's entry is the comment's `id`. The higher number is the
   newer one, also between a comment and a move. `localswim activity list` shows `resource_id` only with `--view full`, and its default view is `monitor`.
2. **A move is an entry whose `field` is `lane_id`,** whatever its `operation` is. Most are `patch`, and an approval is `approve`.
3. **The reader MUST NOT order by `created_at` or by `id`.** To compare comments with each other, it MAY use the order of `localswim comment list` instead, which has the
   newest first. To say whether a call came after the card left Needs Terry, it MUST use `revision`.
4. **When a comment has no entry, the reader reads the activity once more,** since the comment can be newer than what it has read. If there is still none, the order is not known. Then the
   card's title says what is needed, there is no agent to answer, and nobody is known to work on the card. The reader MUST NOT guess, and MUST say so in its log.

**How we know it, tried on 2026-12-30:** we read all 9,229 comments on 27 open boards. Every one had its entry. 38 times, two comments that follow each other on a card had the same
second, and the list had them in the order of `revision` each time. The `id` was in no order. We have not found this order of the list in localswim's help beyond the words "newest comments".
The two views and the two operations were tried on the same day, the operations on four boards.

## Whose link an agent finds

All of it was tried on 2026-12-30 with Claude Code 2.1.358 on Linux. The row of `claude -p` with its starter's ID was tried on the laptop too, with the same result.

| Who | `CLAUDE_CODE_HOST_SESSION_ID` | So it signs as |
|---|---|---|
| **A chat in the Claude app** | Its own | Itself |
| **A chat that an agent started with the app's `start_session`** | Its own, and not its starter's | Itself |
| **A subagent** | That of its session | Its session |
| **A chat that an agent started with `claude -p`** | That of its starter | Its starter |
| **`claude -p` where the variable is not set** | None | Nobody |

- **For a subagent and `claude -p`, that is what we want.** Neither has a chat in the Claude app that Terry could answer in. Its starter has one.
- **No two sessions on the floor get the same link from this.** The status file of the `claude -p` chat had no `hostSessionId`, so OpsFloor gives that chat no link.
- **`CLAUDE_CODE_SESSION_ID` is another ID,** and does not belong in the link. It is different under `claude -p`, and changes with `/clear`.

## Test cases

Each block is JSON, so that a test can read it from this page. The IDs are made up.

### One comment

`needs` is what Terry has to do, or `null` when the comment is no call. `signature` is the link, `"broken"`, or `null` when there is none.

```json
[
  {
    "case": "A start, with the signature alone",
    "text": "Signed: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "A start with text before the signature",
    "text": "Starting on this.\n\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "A call",
    "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": "Pick a name.",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "A call with more text, and line ends of Windows",
    "text": "Needs Terry: Pick a name.\r\n\r\nBoth are in the description.\r\n\r\nSigned: claude://claude.ai/epitaxy/local_a-1\r\n",
    "needs": "Pick a name.",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Empty lines around it, and spaces at the end of lines",
    "text": "\n \nNeeds Terry:   Pick a name.  \nSigned: claude://claude.ai/epitaxy/local_a-1 \t\n\n",
    "needs": "Pick a name.",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Tabs around the words",
    "text": "Needs Terry:\t Pick a name.\t\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": "Pick a name.",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Another lab",
    "text": "Needs Terry: Pick a name.\nSigned: codex://threads/0a-1",
    "needs": "Pick a name.",
    "signature": "codex://threads/0a-1"
  },
  {
    "case": "A call by an agent that has no link",
    "text": "Needs Terry: Pick a name.",
    "needs": "Pick a name.",
    "signature": null
  },
  {
    "case": "A call that says nothing",
    "text": "Needs Terry:\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": "",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "HTML stays text",
    "text": "Needs Terry: Is <b>this</b> right?\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": "Is <b>this</b> right?",
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Two signatures in one comment: the last line counts",
    "text": "Signed: claude://claude.ai/epitaxy/local_a-1\nSigned: claude://claude.ai/epitaxy/local_b-2",
    "needs": null,
    "signature": "claude://claude.ai/epitaxy/local_b-2"
  },
  {
    "case": "The call is not in the first line",
    "text": "I am stuck.\nNeeds Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The call in other letters",
    "text": "**Needs Terry:** Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The signature in the middle",
    "text": "Signed: claude://claude.ai/epitaxy/local_a-1\nThe build runs now.",
    "needs": null,
    "signature": null
  },
  {
    "case": "The signature in a sentence",
    "text": "The card has Signed: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": null
  },
  {
    "case": "A quote",
    "text": "The first agent wrote:\n> Signed: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": null
  },
  {
    "case": "A block of code",
    "text": "It has to look like this:\n```\nSigned: claude://claude.ai/epitaxy/local_a-1\n```",
    "needs": null,
    "signature": null
  },
  {
    "case": "A link with no word before it",
    "text": "See this chat:\nclaude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": null
  },
  {
    "case": "A line break that the shell did not make: one line, so no signature",
    "text": "Needs Terry: Pick a name.\\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "needs": "Pick a name.\\nSigned: claude://claude.ai/epitaxy/local_a-1",
    "signature": null
  },
  {
    "case": "Nothing but empty lines",
    "text": "\n \r\n",
    "needs": null,
    "signature": null
  },
  {
    "case": "The variable was empty",
    "text": "Signed: claude://claude.ai/epitaxy/",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "The variable's name, as a shell writes it",
    "text": "Signed: claude://claude.ai/epitaxy/$CLAUDE_CODE_HOST_SESSION_ID",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "The variable's name alone",
    "text": "Signed: claude://claude.ai/epitaxy/CLAUDE_CODE_HOST_SESSION_ID",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A name instead of a link",
    "text": "Needs Terry: Pick a name.\nSigned: the architect",
    "needs": "Pick a name.",
    "signature": "broken"
  },
  {
    "case": "Nothing after the word",
    "text": "Signed:",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "More on the line than the link",
    "text": "Signed: claude://claude.ai/epitaxy/local_a-1 (the architect)",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A full stop after the link",
    "text": "Signed: claude://claude.ai/epitaxy/local_a-1.",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A small letter",
    "text": "signed: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "Bold",
    "text": "**Signed:** claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A space before the word",
    "text": " Signed: claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "Two spaces after the colon",
    "text": "Signed:  claude://claude.ai/epitaxy/local_a-1",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A link of Markdown",
    "text": "Signed: [my chat](claude://claude.ai/epitaxy/local_a-1)",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A website",
    "text": "Signed: https://example.com/local_a-1",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "A link that runs code",
    "text": "Signed: javascript:alert(1)",
    "needs": null,
    "signature": "broken"
  },
  {
    "case": "Another page of the Claude app",
    "text": "Signed: claude://claude.ai/epitaxy/../settings",
    "needs": null,
    "signature": "broken"
  }
]
```

### A whole card

`events` are in the order in which they happened. `agent` is a comment by an agent, `person` one by Terry, `lane` the role of the lane that the card moves to, and `archived` says that
it is archived. Each card starts
in a lane with the role `ordinary`. Of the results, `needs` is what the light says, with `"title"` for the card's title, `answer` is the link of the agent to answer, and `works` the link of the one that works on
the card. `needs` and `answer` are `null` while the card is not in Needs Terry, and when it is archived.

```json
[
  {
    "case": "Nobody signed, and the card is in Needs Terry",
    "events": [{ "lane": "needs_input" }],
    "needs": "title",
    "answer": null,
    "works": null
  },
  {
    "case": "An agent works on it",
    "events": [{ "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" }],
    "needs": null,
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "It calls",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The call comes after the move",
    "events": [
      { "lane": "needs_input" },
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "The call is there, and the card has not moved yet",
    "events": [{ "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" }],
    "needs": null,
    "answer": null,
    "works": null
  },
  {
    "case": "One agent works, and another one calls",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_b-2" },
      { "lane": "needs_input" }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_b-2",
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Another agent takes over the work",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Signed: claude://claude.ai/epitaxy/local_b-2" }
    ],
    "needs": null,
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_b-2"
  },
  {
    "case": "Another agent signs while the call waits",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "agent": "Signed: claude://claude.ai/epitaxy/local_b-2" }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": "claude://claude.ai/epitaxy/local_b-2"
  },
  {
    "case": "Two calls: the newer one counts",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "agent": "Needs Terry: Pick a name and a color.\nSigned: claude://claude.ai/epitaxy/local_a-1" }
    ],
    "needs": "Pick a name and a color.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "The card moved with no call: nobody is named to answer",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Another agent writes free text and moves the card",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "The name is still open. I need a decision."
      },
      {
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Another agent calls in other letters and with no signature",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "**Needs Terry:** Pick a name."
      },
      {
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The old call is answered, and another agent moves the card back",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "lane": "needs_input"
      },
      {
        "lane": "ordinary"
      },
      {
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Two agents call, and the answer to one takes the card out",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a color.\nSigned: claude://claude.ai/epitaxy/local_b-2"
      },
      {
        "lane": "needs_input"
      },
      {
        "lane": "ordinary"
      }
    ],
    "needs": null,
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Two agents called, both calls are gone, and the card comes back",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a color.\nSigned: claude://claude.ai/epitaxy/local_b-2"
      },
      {
        "lane": "needs_input"
      },
      {
        "lane": "ordinary"
      },
      {
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The card is archived in Needs Terry",
    "events": [
      {
        "agent": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "lane": "needs_input"
      },
      {
        "archived": true
      }
    ],
    "needs": null,
    "answer": null,
    "works": null
  },
  {
    "case": "The call has no signature: its agent is not known",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Needs Terry: Pick a name." },
      { "lane": "needs_input" }
    ],
    "needs": "Pick a name.",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The call has a broken signature",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Needs Terry: Pick a name.\nSigned: the architect" },
      { "lane": "needs_input" }
    ],
    "needs": "Pick a name.",
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "The call says nothing",
    "events": [
      { "agent": "Needs Terry:\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" }
    ],
    "needs": "title",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "A broken signature is newer than a good one",
    "events": [
      { "agent": "Signed: claude://claude.ai/epitaxy/local_a-1" },
      { "agent": "Signed: claude://claude.ai/epitaxy/" }
    ],
    "needs": null,
    "answer": null,
    "works": null
  },
  {
    "case": "A comment with no signature changes nothing",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "agent": "The two names are in the description." }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "Terry quotes the signature of another chat in his answer",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "person": "Needs Terry: No.\nSigned: claude://claude.ai/epitaxy/local_b-2" }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "The card comes back with no new call: the old one is answered",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "lane": "ordinary" },
      { "lane": "needs_input" }
    ],
    "needs": "title",
    "answer": null,
    "works": null
  },
  {
    "case": "The card comes back with a new call",
    "events": [
      { "agent": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" },
      { "lane": "ordinary" },
      { "agent": "Needs Terry: Pick a color.\nSigned: claude://claude.ai/epitaxy/local_a-1" },
      { "lane": "needs_input" }
    ],
    "needs": "Pick a color.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  }
]
```

### Within one second

Here a test gets what localswim gives: comments with their `id` and time, and the activity. `comments` are in no order that means anything, and every time is the same. In
`activity`, `comment` stands for the `resource_id` of a comment's entry, and `lane` for the role of the lane that the card moves to. The results mean the same as above.

```json
[
  {
    "case": "One agent starts and calls",
    "comments": [
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "id": "2",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      }
    ],
    "activity": [
      {
        "revision": 549,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      },
      {
        "revision": 550,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "2"
      },
      {
        "revision": 551,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": "claude://claude.ai/epitaxy/local_a-1"
  },
  {
    "case": "Two agents sign: the higher revision counts, and not the higher ID",
    "comments": [
      {
        "id": "9",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Signed: claude://claude.ai/epitaxy/local_b-2"
      }
    ],
    "activity": [
      {
        "revision": 9,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "9"
      },
      {
        "revision": 10,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      }
    ],
    "needs": null,
    "answer": null,
    "works": "claude://claude.ai/epitaxy/local_b-2"
  },
  {
    "case": "Two agents call",
    "comments": [
      {
        "id": "9",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a color.\nSigned: claude://claude.ai/epitaxy/local_b-2"
      }
    ],
    "activity": [
      {
        "revision": 9,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "9"
      },
      {
        "revision": 10,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      },
      {
        "revision": 11,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      }
    ],
    "needs": "Pick a color.",
    "answer": "claude://claude.ai/epitaxy/local_b-2",
    "works": null
  },
  {
    "case": "A call just before the card leaves Needs Terry: it is answered",
    "comments": [
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      }
    ],
    "activity": [
      {
        "revision": 1,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      },
      {
        "revision": 2,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      },
      {
        "revision": 3,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "ordinary"
      },
      {
        "revision": 4,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": null
  },
  {
    "case": "A call just after the card left Needs Terry: it counts",
    "comments": [
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_a-1"
      }
    ],
    "activity": [
      {
        "revision": 1,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      },
      {
        "revision": 2,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "ordinary"
      },
      {
        "revision": 3,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      },
      {
        "revision": 4,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      }
    ],
    "needs": "Pick a name.",
    "answer": "claude://claude.ai/epitaxy/local_a-1",
    "works": null
  },
  {
    "case": "A comment has no entry, also after a second reading",
    "comments": [
      {
        "id": "1",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Signed: claude://claude.ai/epitaxy/local_a-1"
      },
      {
        "id": "2",
        "created_at": "2026-12-30 08:15:25+00:00",
        "text": "Needs Terry: Pick a name.\nSigned: claude://claude.ai/epitaxy/local_b-2"
      }
    ],
    "activity": [
      {
        "revision": 1,
        "at": "2026-12-30 08:15:25+00:00",
        "comment": "1"
      },
      {
        "revision": 2,
        "at": "2026-12-30 08:15:25+00:00",
        "lane": "needs_input"
      }
    ],
    "needs": "title",
    "answer": null,
    "works": null
  }
]
```
