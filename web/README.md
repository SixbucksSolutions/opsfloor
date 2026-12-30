# The page

RFC 2119 keywords; the capitals are load-bearing. For whoever works on the page. What it gets from the API is in
[docs/contract.md](../docs/contract.md).

## Whose is what

| Place | What it is | Whose |
|---|---|---|
| `src/tree/` | The agents in a tree, the machines that do not report, and what only the tree says | `#0010` |
| `src/light/` | The light: whether anybody needs Terry, who, and what OpsFloor cannot see | `#0009` |
| `src/logos/` | A mark for each lab and each kind of machine, ready for the tree to use | Shared |
| `src/App.svelte` | The header, the notice of a lost connection or a drill, the places of the two parts, and the colors | Shared |
| `src/floor.ts` | What the page knows, how each event changes it, and who needs a person | Shared |
| `src/live.svelte.ts` | The connection, `PartProps`, and what the light shows without a connection | Shared |
| `src/seconds.ts`, `src/seconds.worker.ts` | A clock that goes on in the background | Shared |
| `src/words.ts` | What both parts say: times, prompts, counts and links | Shared |
| `src/api/` | The types and the made-up story, both generated | Nobody's |
| `tests/browser/tree.test.ts`, `light.test.ts` | Each part in a real browser | As its part |
| `tests/browser/page.test.ts`, `setup.ts`, `tests/made-up.ts`, `tests/stand-in.ts` | The page as a whole, and what every test uses | Shared |

- **A change of a shared file MUST go to the architect first,** while others build on it. That holds for `App.svelte`, `floor.ts`, `live.svelte.ts` and
  `words.ts` above all.
- **`App.svelte` gives both parts the same four things,** the `PartProps` of `live.svelte.ts`: `floor`, `link`, `isOld` and `today`.
- **From 75rem on, the light is beside the tree, and stays in view.** In a narrower window it is above the tree. `App.svelte` and `light/Light.svelte` both
  name that width, since CSS cannot share it.
- **A row of the tree goes by the width of the tree,** with `@container`, and not by that of the window.
- **`data-light`, `data-call` and `data-agent` are for the tests** and for `watch-page.ts`. They MUST stay when the looks change, and the element with `data-agent`
  MUST have the color of its row.
- **An entry of the light that calls no longer has `data-gone` in the place of `data-call`,** with the same ID. It is there until the list closes up, so that nothing else comes under the pointer meanwhile. Where
  its source went silent, it says "May still need you".
- **`data-missed` is for the tests too.** It marks the words about the chats whose prompts OpsFloor would miss.
- **In a window so low that a call and the words below it do not both fit, all of the light scrolls,** and not only its list. Nothing moves while somebody is there. Once nobody has touched
  the page for 30 seconds and no pointer rests on the light, it goes back to its top, so that the next call has its whole number in view.
- **`src/tree/latest-models.ts` MUST be corrected when a lab ships a new version of a model.** The page leaves out the version of those in that list alone.

## Work on it

| Command, in `web/` | What it does |
|---|---|
| `npm run dev` | Serves the page at `http://opsfloor.localhost:5173`, and passes on what it asks of `/api` to port 8822 |
| `npm run story` | Plays the made-up story of the fake source at port 8822, for when the program is not there. `-- --drill` makes it a drill |
| `npm test` | The tests that need no browser |
| `npm run test:browser` | The built page in a real browser, against a server that stands in for the API |

- **`OPSFLOOR_API_PORT` names another port than 8822,** for `dev` and for `story`.
- **Beside the real program,** let the browser in once, with the file that OpsFloor opens
  ([how](../crates/opsfloor-guard/README.md#how-a-browser-gets-the-secret)). A cookie holds for every port of its host, so the dev server's page has it
  too. The address MUST be `opsfloor.localhost`, and not `127.0.0.1`.
- **The guard has no exception for the dev server.** The dev server puts the program's address in the place of its own one, and passes on any other
  as it is. A stranger's name is refused by Vite already. [`tests/dev-server.test.ts`](tests/dev-server.test.ts) holds this.

## The browser of the tests

- **It is Playwright's Chrome without a window,** and `playwright-core` in the lock file decides its version. The first run downloads it into
  `node_modules`, about 290 MB.

- **`npm run check` runs these tests as `web-browser`.** Where no browser can run, it says so and does not count it as passed. On GitHub that is a
  failure.

- **On Ubuntu it needs libraries that a server does not have.** [`tests/browser/install-libraries.sh`](tests/browser/install-libraries.sh)
  `--install` installs them, and asks for sudo. Without a word it only explains itself.

- **Without sudo,** it can unpack them into a folder of their own, and only the browser of the tests gets them:

  ```bash
  web/tests/browser/install-libraries.sh --into /dev/shm/browser-libraries
  export OPSFLOOR_BROWSER_LIBRARIES=/dev/shm/browser-libraries
  npm run check
  ```

- **`OPSFLOOR_SCREENSHOTS=<folder> npm run test:browser`** also takes pictures of the page, with made-up agents. Those of the light go into `<folder>-light` beside it, and those of the tree into
  `<folder>-tree`. All three MUST be empty at the start, since the tests count the pictures.

- **Node on Windows cannot find `opsfloor.localhost`,** and the browser can. So a test there that needs the page's address MUST let the page fetch, with `page.evaluate`.

- **Playwright's pages always count as seen.** What Chrome does to a tab in the background cannot be tested with them.

- **`node web/tests/browser/watch-page.ts <open.html>`** says each change that the page of a running OpsFloor shows, with its time. It prints titles only
  with `--texts`, since real chats have private ones.

## What holds for every change

- **Text from an agent or a card MUST go into the page as `{text}`.** An agent's link MUST go through `safeLink`, and a card's through `cardLink`, which
  also takes `http:` to this computer.
- **Only two things are yellow,** with `--call` and `--on-call`: what needs a person, which is always full, and the caution tape of a light that cannot
  tell, which is always striped ([ADR 0004](../docs/adr/0004-needs-terry-is-an-active-signal.md)). Doubt about one agent is orange, with `--doubt`.
- **An image MUST be a file of the page.** The content policy refuses a `data:` address, so `vite.config.ts` keeps Vite from making any.
- **News about an agent MUST NOT move the row of another one, at any width.** The order of the rows, the place of a new one, and what a row does with a long
  text are for the tree to say. `floor.agents` keeps each agent at its place and puts a new one last, and the tree MAY order its rows otherwise.
- **News MUST NOT move a call that somebody is about to click,** and the light MUST NOT move a row: above the tree its height is fixed.
- **What cannot be drawn MUST say so, and MUST NOT look calm.** How much it costs depends on where the mistake is:
  - **In one row:** that row alone MAY say that it cannot be shown, and the header still says "Live". Who calls comes from the API, and not from the row.
  - **In one call:** that entry MAY say so, and the light MUST NOT look calm.
  - **Anywhere else:** `App.svelte` takes the whole page away and says so, and nothing says "Live". This is what a part gets that catches nothing itself.
- **The light sets the title and the icon of the tab, and `index.html` stays as it is.** When the light is taken away, it MUST set both back to not known. An
  icon is imported from the light's own folder, so that the page asks for it under `/assets/`.
- **A test of one part MUST look only in that part,** with `part(page, "tree")` or `part(page, "light")`, or in the header. A test in a shared file MUST NOT rest on
  the words of a part, or on a row that the tree could fold away.
- **A value that the page does not know,** from a newer OpsFloor, is made into one that it knows in `src/floor.ts`. An agent whose status is new is `unknown`, and the
  light then names it in `unclear` and is not calm.
- **What the page does not know MUST NOT look calm:** an unknown status, a machine that does not report, an agent that nobody
  can read, or a lost connection. `lightStateOf` says what the light shows, and `seesEverything` whether there may be more calls.
