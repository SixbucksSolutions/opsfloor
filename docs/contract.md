# How the parts meet

RFC 2119 keywords; the capitals are load-bearing. For whoever builds a part of OpsFloor. It says where each part has its place, what the parts say
to each other, and why it is that way. The types themselves are in [`crates/opsfloor-core`](../crates/opsfloor-core/src/lib.rs), each with its
own explanation, and `cargo doc --open` shows them.

## A place for each part

| Place | What it holds | Whose |
|---|---|---|
| `crates/opsfloor-core` | The shared types, the interface of a source, the floor, the fake source | `#0046` |
| `crates/opsfloor-claude` | How an agent of Claude Code is named, for the two sources that read its records | `#0046` |
| `crates/opsfloor-claude-sessions` | The source that knows what each session does | `#0006` |
| `crates/opsfloor-claude-details` | The source that knows what a session runs on, and its subagents | `#0048` |
| `crates/opsfloor-recordings` | What Claude Code really wrote, cleaned, to test the two sources with | `#0047` |
| `crates/opsfloor-localswim` | The source that knows the cards | `#0059` |
| `crates/opsfloor-api` | The API, and the clock of the floor | `#0008` |
| `crates/opsfloor-guard` | The guard before the API | `#0050` |
| `crates/opsfloor` | The program that puts all of it together | `#0051` |
| `web/src/tree/` | The tree on the left of the page | `#0010` |
| `web/src/light/` | The light at the top of the right side | `#0009` |
| The rest of `web/` | The page around both, its connection, and what both share | `#0049`, `#0054` |
| `tools/`, `.githooks/`, and the settings at the root | The commands, the checks and the hook | `#0046` |

- **A story SHOULD change only its own place.** A new crate joins the workspace by its folder alone.
- **A library that a story needs is in the root's `Cargo.toml` already, at an exact version.** Each empty crate names those that its story can be
  seen to need. The story removes that block, and what it did not use. That changes `Cargo.lock`, which is committed with it.
- **An exemption from a rule stands beside the code that it is for,** and not in the root's list.
- **A change of `opsfloor-core` while others build on it** goes to the architect first. The same goes for what the tree and the light share: `App.svelte`, `floor.ts`,
  `live.svelte.ts` and `words.ts` in `web/src`.

## From a source to the page

1. **A source reports** what it knows: everything at its start, then each agent that changed or is gone, and a heartbeat at least every 15 seconds. A source of cards says everything
   again at each change.
2. **The floor keeps** what each source said, makes one agent of it, finds who needs Terry, and says what is different now.
3. **The API owns the floor.** The program makes the sources and gives them to `opsfloor_api::start(sources: Vec<Box<dyn Source>>) -> (axum::Router, Ending)`.
   The API runs them, hands in their reports, and sends each event to every open page.
4. **The page gets everything first,** on each connection, and then each change. So a page that comes back needs nothing from before.

## Two sources, one agent

A Claude session is seen by two sources, and each field has one owner:

| Source | States |
|---|---|
| `opsfloor-claude-sessions` | Of a session: its status and what it waits for, `folder`, `open_url` |
| `opsfloor-claude-details` | Of a session: `parent`, `project`, `title`, `model`, `effort`, `commands`. Of a subagent: everything, its status and `folder` too |

A new session gets a second for its first status, since its file came up to 0.6 seconds before that on Linux. After that it is `unknown`.

An agent's `ticket` comes from no source of agents. The floor takes it from the cards.

- **The parent of a session is the session that started it,** as the lab's record says (`#0056`). A starter that does not run is still named by its child. So `parent` can hold the ID of an
  agent that is not on the list, and a client MUST still show the child: a session at the top, a subagent under its `session`.
- **An agent's ID is made from its lab and the lab's own ID.** So both sources name the same agent, on every machine and after every start, and
  neither has to know of the other. Both MUST name it with the functions in `opsfloor-claude`.
- **A source always reports all that it knows about an agent, and never a part.** The floor keeps what each source said apart. So neither can
  overwrite the other, and a source takes something back by leaving it out.
- **An agent is on the list once a source states its status.** What another source said before that waits. So the order does not matter, and a
  title that is still in the records does not bring back a session that has ended.
- **Two sources SHOULD NOT state the same field.** If they do, one that reports beats a silent one, and then the first name in the alphabet wins.
  For a parent, what a person set beats what OpsFloor knows, and that beats the lab's record.
- **A subagent's facts name its session,** and it is on the floor only while that session is. Its parents do not count: one of them can end before
  it, a record can name none, and two can name each other. The page gets the session too, so it can place a subagent whose parent has left.
- **A subagent leaves with its session.** The floor then forgets what was said about it, so that it does not come back when the session does. While a
  session is shown as `ended`, its subagents are `ended` too.
- **Claude Code never records the end of a subagent whose session was killed.** So `opsfloor-claude-details` MUST NOT take a missing end for a sign of
  work:
  - Whenever it reads the records anew, after its own start or later, a subagent with no recorded end counts as running only if its files were
    written since the session's present program started.
  - It MUST NOT report a subagent as working while the session has no program.
- **After `/clear`, a background subagent goes on under the new session.** Tried on 2026-12-29 (`#0048`). It leaves the list with the old session, and
  `opsfloor-claude-details` reports it again under the new one.
- **`opsfloor-claude-sessions` MUST report a session as gone only when its program has ended or goes on with another session,** as after `/clear`, and never because a file is missing or cannot be read
  for a moment. It MUST NOT leave such a session out of a `Snapshot` either. The floor would forget the session's subagents, and they would stay away
  until the other source has something new to say about them.
- **A field that no source states is `null`.**

## Cards, calls and the light

The types are in [`card.rs`](../crates/opsfloor-core/src/card.rs) and [`light.rs`](../crates/opsfloor-core/src/light.rs). A **call** is something that cannot go on without Terry.

### What a source of cards reports

- **It names itself with `SourceInfo::of_cards("localswim", "localswim")`,** the name of the source, and what a person calls the service. It has no machine, so its silence is not told as the
  silence of one.
- **It has one report, `Report::Cards`,** with every card that an agent works on or that needs Terry, on every open board. It is sent at the start and at each change, and it replaces
  everything from before. A card that is not in it calls nobody.
- **It MUST NOT send that report when it could not read all of it,** such as one board out of ten. It then sends nothing, no heartbeat either, and is silent after 45 seconds.
- **Each card is a `CardFacts`:**

| Field | Holds |
|---|---|
| `card` | Its board with ID and name, its number (`CardNumber::new(54)` is `#0054`), its title, and its link. For now that is the link of its board |
| `worked_on` | The signature of each agent that works on it: the link, and when it was signed. Empty when the work is over |
| `call` | `None`, unless the card is in a lane for that |
| `call.what` | What Terry has to do, as an agent wrote it. `None` when nobody did or the call has no words. It MUST NOT be an empty text or the card's title: the page falls back on the title by itself |
| `call.signed` | The link that the agent signed with that calls. `None` when no signature counts |
| `call.since` | When the card came into the lane |

- **Which signature counts is the source's to read,** by `docs/signing-a-card.md` (`#0058`): when two agents signed, when one is broken, and when the call has none but the card does. The floor never
  decides that.

### What the floor makes of it

- **It finds the agent by the link alone,** compared letter by letter with the agent's `open_url`. It MUST NOT guess. When no agent has the link, or when two have it, the call has no agent.
- **A card whose agent is not known is still a call.** With a link it still has its "Answer", since the link opens the chat all the same:

| `agent` | `answer_url` | It means | The page offers |
|---|---|---|---|
| There | There | The agent is in the list | "Answer" |
| There | `null` | The agent is in the list, and its chat has no link | Nothing to click, unless there is a card |
| `null` | There | Somebody signed who is not in the list | "Answer" |
| `null` | `null` | Nobody signed | "Open card" |

- **An agent that waits at a prompt and has a card in the lane is one call.** It has both `card` and `waiting_for`, and the first of both moments. An agent with two such cards is two calls.
- **A call keeps its `id`** when the agent's card comes after its prompt, and when one of the two is over before the other. So a page can leave an entry where it is.
- **A subagent that waits is answered in its session,** so `answer_url` is then the link of the session. Claude's records do not name such a subagent, and show its session as waiting.
- **An agent's `ticket` is the card that it signed last,** by `worked_on`. A card that it only calls with is not its ticket.

### When the light is on

| Is a call known? | Can OpsFloor see everything? | `state` | The page says |
|---|---|---|---|
| Yes | Yes | `on` | Who needs Terry |
| Yes | No | `on` | The same, and that there may be more |
| No | Yes | `calm` | Nobody needs Terry |
| No | No | `unknown` | What OpsFloor cannot see. It MUST NOT look calm |

**OpsFloor cannot see everything** in two cases, and the light says which:

- **`gaps`: a source is silent.** Each gap says whether the agents or the cards are missing, on which machine or in which service, and when it last reported.
- **`unclear`: an agent is `unknown` although its source reports,** such as a session whose file cannot be read. It may wait, and nobody would know. The agents of a silent source are not in here,
  since the gap stands for them.
- **Terry decided the second row** on 2026-12-30: a known call wins over a silent source.
- **What a silent source said is not known anymore.** So its own calls are over with it, and come back with their old `began_at` once it speaks again. A card's call keeps its agent while the
  agents are silent.
- **A source that has never reported is silent,** and so is one that is not there at all. Its gap then has no `seen_at`. It has no `name` only when
  OpsFloor has no source at all for what is missing.
- **The program has all three sources since `#0061`:** the two of Claude Code and `opsfloor-localswim`. Without a localswim, that one is silent from the start, and the light cannot tell.
- **The light comes whole:** `state`, `calls`, `gaps` and `unclear` are one value, in the `snapshot`, in a `light` event at each change, and at `GET /api/v1/light`. So a page never has a call without its state.
- **An agent needs Terry when a call names it,** also when it is idle. The tree MUST go by the calls, and not by the status `waiting` alone.
- **A page that has lost OpsFloor shows the light as not known,** whatever it said last.

## A drill

- **`opsfloor_api::start_drill` does what `start` does,** and tells every page that this is a drill. The page's header then says so the whole time.
- **It gives no way to silence a source.** That is the program's (`#0060`), around the sources that it gives to the API. It MUST NOT silence one without `start_drill`.
- **The program is started for it with `--drill`.** `--silence <source>` and `--speak <source>` then give the orders from another window ([how](../crates/opsfloor/README.md#a-drill)).
- **They go to `POST /drill`,** with a list of `{ "source", "silent" }`. It is there only in a drill, and it is no part of the API: it is not under `/api`, not in `openapi.json`, and the page never
  asks for it.
- **A silenced source MUST send nothing at all,** no heartbeat either. The 45 seconds and the caution tape are then the real ones. When it speaks again, it MUST report everything first, since what it
  held back is lost otherwise.
- **It works for every kind of source,** since those of cards and those of agents have the same interface.

## Silence

- **The floor notices it, and the API calls the floor at the right moment.** The floor says when that is, so nothing asks on a timer. A source
  never has to notice that it is silent itself.
- **After 45 seconds without a report, a source's agents are `unknown`.** Only those whose status it stated: a session keeps its status when the
  source of its title hangs. Its number of commands turns `null`, since an old count would be a guess. An old title stays.
- **A machine says whether all of its sources report.** Without that, an empty list would look calm while nobody is watching.
- **A source counts as reporting from its first `Snapshot` on.** What comes before that counts for nothing, a heartbeat too, since nobody knows
  yet what the source has not seen.
- **A source that starts again reports everything first.** Who is not in it has ended meanwhile.
- **A source's error MUST NOT hold a title, a folder or any text of a chat,** since the API writes it into the log as it is. The same goes for the text of
  a panic.
- **Nobody starts a source again that has ended with an error.** The API MUST log the error, and the source's
  agents turn `unknown` after the 45 seconds, as with any silence.
- **So a source MUST get over by itself what it can get over,** such as a lost event or a folder that is gone for a moment. It then reads
  everything again and reports a `Snapshot`, which it MAY do at any time. It MUST end only when it cannot go on.
- **A system that has no file watch left is no reason to end.** The source tries again at least every 15 seconds and sends nothing meanwhile, so that its
  agents turn `unknown`. It says in the log why, once, and again when it works.
- **When `opsfloor-claude-sessions` falls silent** (`#0055`): when Claude's folder is missing, refused or cannot be listed, and when a running process has a status file
  that nobody can read or name. It sends no last word before that, and never ends by itself: it tries again in the same way.
- **One session that it knows and cannot read is `unknown`,** while the others stay right and the source goes on reporting. The light then names it in `unclear`.
- **Time is measured with a clock that nobody can set.** The one that people read is only shown.
- **An agent says since when it waits,** as far as OpsFloor saw it. When its source falls silent and it still waits after that, the first moment
  stays.

## The guard and the page

`#0050` builds the guard, and `#0049` the page. This is what each can count on:

- **The secret is a cookie that the browser keeps.** It MUST be `HttpOnly` and `SameSite=Strict`. The page's code neither sees it nor sends it: the
  browser adds it to each request, that of an `EventSource` too.
- **The page's address is `http://opsfloor.localhost:8822`,** and the guard takes no other `Host`. A cookie does not depend on the port. So at `127.0.0.1`
  the browser would hand it to every other local server that Terry opens.
- **The browser gets the cookie from a file on the laptop** that Terry's user alone can read. OpsFloor opens that file in the browser, and its form
  sends the secret to `/open`. The secret stays the same when OpsFloor starts again, so an open page and a bookmark go on working.
- **On Windows, OpsFloor's own folder MUST be in the user's `AppData\Local`,** and not `AppData\Local` itself. The secret's protection rests on that.
- **The page MUST NOT give an order while it loads,** since a link on another website may open it. An order needs a click.
- **When a request is refused, the answer is a `Problem`,** as JSON, and says what a person can do.
- **Three more answers are a `Problem`,** and are not in `openapi.json`: 404 for an unknown path under `/api`, 405 for a method that a path does not have,
  and 503 when the floor's own loop is over or does not answer within 3 seconds. When it only hung, it comes back by itself. When it is over, only a new
  start of OpsFloor helps. The answer cannot tell which it is, so it names both.
- **An `EventSource` does not show that answer.** So after a connection that failed, the page MUST ask `GET /api/v1/agents` once to learn why, and then
  say what to do.

### The two sides of the page

- **The tree is on the left, and the light at the top of the right side.** In a narrow window the light is above the tree. `App.svelte` puts them there, and gives both all that they need.
- **Each has a folder with its own component, words and tests:** `web/src/tree/` and `web/src/light/`. What each gets, and what they share, is in
  [the page's README](../web/README.md).
- **"Needs Terry" is yellow everywhere,** by Terry's decision of 2026-12-30. The color is in `App.svelte`.
- **A call whose source went silent says "May still need you",** and has no yellow. The page keeps its entry, since a call that went away would look answered.
- **An entry with no link says "Cannot be opened here",** and where its agent runs.
- **A notice of the page MUST NOT move what somebody may be about to click.** That of a lost connection lies over the end of the window. One notice does not keep to this yet: that a machine does
  not report stands above the tree and pushes its rows down (seen on 2026-12-30, on `#0053`).
- **What the page has to notice by itself, such as silence, MUST run on `everySecond` of `web/src/seconds.ts`.** Chrome runs the timers of a page that nobody sees once a minute (tried on 2026-12-30 with
  Chromium 161). A worker's go on.
- **A link of an agent and a link of a card have different rules,** both in `web/src/words.ts`. localswim's boards are at `http://127.0.0.1`, which a card's link MAY use and an agent's MUST NOT.
- **The page may show its own images,** as files. The policy refuses an image inside of a `data:` address, so Vite is told to make none.

## The program

`crates/opsfloor` puts the parts together. The order in which it starts them is in [its code](../crates/opsfloor/src/main.rs), with the reasons.

- **The page's files are inside the program.** `web/dist` is what Cargo puts in, so the page has to be built first. `npm start` and `npm run check` do that. A
  program that was built without the page says so, and does not start.
- **It serves the page's files, and nothing else outside of `/api`.** Every other path is an empty 404. The page has no paths of its own.
- **A new kind of file on the page** MUST get its type in `crates/opsfloor/src/page.rs`. Until then, the program does not start and names the file.
- **The end takes up to 1.5 seconds.** The open pages have half a second, and then their connections are dropped, since a page never leaves by itself. The
  sources then have a second. One that hangs is left behind.
- **`Ending::wait`** waits for that, and MUST be called after the router and all of its connections are gone.

## The fake source

`opsfloor_core::fake` has made-up agents and cards, for tests and for the page.

- **`FakeSource::scripted`** does a list of steps, and **`FakeSource::directed`** does what a test tells it: report, wait, go silent.
- **`story()`** is the demo of sprint 02, told by three sources in 115 seconds, always the same. It has two labs, a tree of four levels, both kinds of call and one that is both, a card that nobody
  signed, one signed by a stranger, HTML in two titles, a silent source of agents, then a silent source of cards, and an agent that nobody can tell about. Its table of moments, with the light at each, is
  [in the code](../crates/opsfloor-core/src/fake.rs), and a test holds it.
- **`record()`** runs any sources with a clock that takes no time, and gives every event that a page would have got. A test of a real source MAY
  use it for what the source finds at its start. A test of a change that the system reports, such as a file that is written, MUST use the real
  clock and a `Floor` instead: the clock of `record()` jumps ahead while the notice is still on its way.
- **`web/src/api/fake-events.ts`** is that story as the page gets it, each event with its moment. So the page can be built before the API is there.
  Its only `snapshot` is the empty one at the start. The page's own tests make fuller ones, in `web/tests/made-up.ts`.

## Generated files

`npm run generate` makes three files from the Rust types. Nobody SHOULD change them by hand, and the check fails when they are old.

| File | What it is |
|---|---|
| `api/openapi.json` | The API's description |
| `web/src/api/types.ts` | The page's types, made from that description |
| `web/src/api/fake-events.ts` | The story of the fake source |

- **When two branches both changed a shared type, these files collide.** Take either side, and run `npm run generate`.

## Commands

| Command | What it does |
|---|---|
| `npm start` | Builds OpsFloor and starts it ([README](../README.md#start-it)) |
| `npm run setup` | Sets up a fresh clone, and turns the hook on |
| `npm run check` | Runs every check. On a person's computer it also formats. `npm run check -- --list` names them |
| `npm run generate` | Makes the generated files |

- **`npm run check -- rust`** runs only the checks whose name begins with `rust`, for between two edits. It does not stand for the whole run.
- **While the page is worked on,** `npm run dev` in `web/` passes on what it asks of `/api` to `127.0.0.1:8822`. `OPSFLOOR_API_PORT` names another port.
  The guard has no switch for that: Vite's proxy sends the program's own address as `Host`, and Vite itself MUST refuse a stranger's name.
- **A new kind of file** fails the check until `tools/files.ts` knows it and it has its linter and formatter
  ([ADR 0010](adr/0010-strict-but-sane-linting.md)). What lies in a folder named `recordings` is left as it is.
- **Tests join by themselves:** those of a crate by `cargo test`, those of the page by the script `test` in `web/package.json`.

They need Node, `uv`, and `rustup`. The versions are in `.node-version` and `rust-toolchain.toml`.
