# The vision

RFC 2119 keywords; the capitals are load-bearing. All quotes are Terry's, from 2026-12-29.

## The scene

> "a JSOC ops floor in the pentagon. By definition JSOC integrates uinits from across the US and allied military forces and
> throws the right one at the job."

A floor like that does two things: it knows where every unit is, and it sends the right one. OpsFloor does the first in the MVP.
The second comes in two steps: an architect of one lab drives a dev lead of the other by hand (`#0022`), and later from the page
(`#0023`).

## The problems

1. **Terry cannot freely mix the labs.** He wants Opus architects "driving Astra 6.3 dev leads today, but don't feel I have a
   great path to that."
2. **He cannot see who is working.** Which agents exist, what they do, who started them and where they run is spread over
   several apps and machines.
3. **He cannot tell whether anybody waits for him.** He learns it by checking each window.

> "Want a lab-agnostic/-indepedent piece of glass where I can mix and match"

## Words we use

| Word | Means |
|---|---|
| **N3T** | "Needs Terry To Type": an agent cannot go on without him |
| **Lab** | Who made the agent: Anthropic with Claude Code, OpenAI with Codex, or a later one |
| **Site** | Where the agent runs: the laptop, an AWS host, or another machine over SSH |
| **Keeper, architect, dev lead** | Roles in Terry's projects. A keeper on the laptop holds the AWS host, an architect on the host leads the work, and dev leads build |
| **In play** | A project that Terry works on today, or that has an agent working on a card now |

## The page

> "we need chat sessions that get picked from left pane like CLaude/Codex. Then everything to teh right is "watching work" --
> swimcoach-like and localswim-like with a N3T CTA section I can't miss at a glance"

| Part | Holds | Cards |
|---|---|---|
| **Left: who** | The projects in play, each with its tree of agents. All other projects wait in one folded "Inactive" folder | `#0010`, `#0012` |
| **Middle: talk** | The chat with the agent that Terry picked, whichever lab it is from. Terry types in chats that he started from the page, and reads the others ([ADR 0005](adr/0005-chat-is-in-the-mvp.md)) | `#0025`, `#0027` |
| **Right: watch** | N3T on top, then one line for each project, then the cards in motion | `#0009`, `#0026` |

It has to work on Terry's desk, a 34-inch 21:9 ultrawide, beside other windows. It has a light and a dark mode, a font that can be
changed and starts as Inter, and a clock with the day of the week, the date as YYYY-MM-DD and the time as `h:mm` with am or pm
(`#0013`).

### The tree is a big board

> "little logos next to each nested agent: _what lab are you_ and _where are you running_? [...] not unlike unit designations on a
> JSOC ops floor Big Board"

- **Every row has the same two logos in the same two columns, however deep it is:** first the lab, then the site.
- **Subagents are in the tree, under the agent that started them.** Terry on the Claude app: "Background tasks aren't under the
  agents that spawned them. I want them in my expand tree."
- **Shell commands are a count on the agent's row,** and not rows of their own. They would bury the agents.

### Only what is in play

After the Claude app's sidebar was sorted into active projects and an Inactive section by hand:

> "so much less visual/attention draws. I can llimit visual parse to "what is in play today" (which is intensely dynamic)"

- **Projects MUST move in and out of play by themselves.** Terry does not clean up lists.
- **"Last active" alone MUST NOT count as in play.** That day, one round of news between agents touched the keepers of five quiet
  projects within three seconds.
- **A project whose agent needs Terry MUST NOT stay hidden** in the folder.

## Needs Terry

This is the part that matters most. It has three tests.

1. **Across the room:** "NO agents N3T" and "1+ N3T" look different before a word is read.
2. **The couch:** "see at a glance if I need to stop playing video games and go help". The answer SHOULD also say whether he has to
   get up, or can do it on the phone (`#0018`).
3. **No round trip:** Terry used to see a project go red on the phone beside his monitor, then "checked in and said what u need my
   dude?" The light MUST already say what is needed, and one click MUST lead to that agent's chat.

It lights for a card in the Needs Terry lane of any localswim board, and for an agent that calls
([call-button.md](call-button.md)). It never lights for finished work or an unread message.

### The picture to beat

On 2026-12-29, during sprint 01, Terry sent a picture of OpsFloor's own agents in the Claude app's sidebar: "just so you can see what you are helping me
make way more inutitive and efficient". It is on `#0030`.

| What was true at that moment | What the sidebar showed |
|---|---|
| Three of the four dev leads were working | A gray dot for each, the same as for the idle one |
| `#0002` could not go on without Terry | A gray dot too. The only dot with a color was the keeper's, which did not need him |
| Each lead had a story with a name | `T01-S02`, and no word of what that is |

Its nesting was right: the keeper, then the architect, then the dev leads. OpsFloor keeps that.

## Agents that talk to each other

The best that Terry has seen so far:

> "opus started a convo with fable and relayed messages back and forth. It was workable but painful"

What would be enough:

> "if one owned the chat and just posted "from opus" and "from fable" that would be fine"

So Terry reads one chat, and each message says who it is from. An agent SHOULD NOT have to retell another one's words, because each
retelling costs tokens and can lose detail. OpsFloor could pass the messages on itself when it has started both agents. Nobody has
tried that (`#0020`, `#0022`).

## What came before

- **swimcoach** is a phone page that shows each project's state, and turns red for "a card in needs terry". Terry: "I dunno if
  swimxcoach is the right solution, it was an iteration", and it "met PART of my need". OpsFloor keeps its tests, and does not
  depend on the app.
- **localswim** is the kanban board where Terry spends nearly all of his time when agents build for him. It stays.
- **T3CodeSpire** was an earlier note for the same idea: projects on the left, chat in the middle, agents, board and swimcoach to
  the right.

## Later

- Google sign-in, and OpsFloor away from the laptop (`#0015`). Terry, 2026-12-29: "plan is to run opsfloor on an EC2, hit it via web browser.
  Opsfloor has agentspace to create the sub EC2's per project and connect to them". And right after that: "eventually. but it's why backend has a REST API".
  So the MVP runs on the laptop. The sign-in and the move belong together: "it's why REST API will need login with google auth
  eventually" ([ADR 0008](adr/0008-localhost-until-sign-in.md)).
- A fast native Windows client on the same API (`#0016`).
- Alarms for appointments, with a snooze and a hard stop (`#0017`).
- What the AWS hosts cost and which sit idle, from agentspace's own numbers (`#0019`).
- Several agents in one chat, such as an architect and a reviewer who today can talk to Terry only through each other (`#0020`).

## How we will know that it works

Terry uses it for one week of real work (`#0014`). The MVP is done when he stops checking the other windows. We count each time
that an agent waited with no light on, that the light was on for nothing, and that he had to open another app to find out who was
doing what.
