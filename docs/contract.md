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
| `crates/opsfloor-api` | The API, and the clock of the floor | `#0008` |
| `crates/opsfloor-guard` | The guard before the API | `#0050` |
| `crates/opsfloor` | The program that puts all of it together | `#0051` |
| `web/` | The page | `#0049` |
| `tools/`, `.githooks/`, and the settings at the root | The commands, the checks and the hook | `#0046` |

- **A story SHOULD change only its own place.** A new crate joins the workspace by its folder alone.
- **A library that a story needs is in the root's `Cargo.toml` already, at an exact version.** Each empty crate names those that its story can be
  seen to need. The story removes that block, and what it did not use. That changes `Cargo.lock`, which is committed with it.
- **An exemption from a rule stands beside the code that it is for,** and not in the root's list.
- **A change of `opsfloor-core` while others build on it** goes to the architect first.

## From a source to the page

1. **A source reports** what it knows: everything at its start, then each agent that changed or is gone, and a heartbeat at least every 15 seconds.
2. **The floor keeps** what each source said, makes one agent of it, and says what is different now.
3. **The API owns the floor.** The program makes the sources and gives them to `opsfloor_api::start(sources: Vec<Box<dyn Source>>) -> (axum::Router, Ending)`.
   The API runs them, hands in their reports, and sends each event to every open page.
4. **The page gets everything first,** on each connection, and then each change. So a page that comes back needs nothing from before.

## Two sources, one agent

A Claude session is seen by two sources, and each field has one owner:

| Source | States |
|---|---|
| `opsfloor-claude-sessions` | Of a session: its status and what it waits for, `folder`, `open_url` |
| `opsfloor-claude-details` | Of a session: `project`, `title`, `model`, `effort`, `commands`. Of a subagent: everything, its status and `folder` too |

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

`opsfloor_core::fake` has made-up agents, for tests and for the page.

- **`FakeSource::scripted`** does a list of steps, and **`FakeSource::directed`** does what a test tells it: report, wait, go silent.
- **`story()`** is one story told by two sources, always the same. It has two labs, a subagent, an agent that waits, one that comes and leaves,
  HTML in a title, and a source that goes silent. Its table of moments is in the code.
- **`record()`** runs any sources with a clock that takes no time, and gives every event that a page would have got. A test of a real source MAY
  use it for what the source finds at its start. A test of a change that the system reports, such as a file that is written, MUST use the real
  clock and a `Floor` instead: the clock of `record()` jumps ahead while the notice is still on its way.
- **`web/src/api/fake-events.ts`** is that story as the page gets it, each event with its moment. So the page can be built before the API is there.
  Its only `snapshot` is the empty one at the start, and nobody in it waits for an `answer`. The page's story makes those two for its own tests.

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
