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
- **`data-light`, `data-call` and `data-agent` are for the tests** and for `watch-page.ts`. They MUST stay when the looks change.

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

- **`OPSFLOOR_SCREENSHOTS=<folder> npm run test:browser`** also takes pictures of the page, with made-up agents.

- **`node web/tests/browser/watch-page.ts <open.html>`** says each change that the page of a running OpsFloor shows, with its time. It prints titles only
  with `--texts`, since real chats have private ones.

## What holds for every change

- **Text from an agent or a card MUST go into the page as `{text}`.** An agent's link MUST go through `safeLink`, and a card's through `cardLink`, which
  also takes `http:` to this computer.
- **Only what needs a person is yellow,** with `--call` and `--on-call`. Doubt is orange, with `--doubt`.
- **An image MUST be a file of the page.** The content policy refuses a `data:` address, so `vite.config.ts` keeps Vite from making any.
- **A row MUST NOT move because of news about another one, at any width.** So a new agent comes last among its siblings, every line of a row
  has a fixed height and is there when it is empty, and a long text is cut. The whole text is in the tooltip. The same holds for a call in the light, and
  the light MUST NOT move a row: above the tree its height is fixed.
- **The page MUST NOT say "Live" when it could not draw what it was told.** A mistake while drawing takes away the whole page and says so.
- **A value that the page does not know,** from a newer OpsFloor, is made into one that it knows in `src/floor.ts`.
- **What the page does not know MUST NOT look calm:** an unknown status, a machine that does not report, an agent that nobody
  can read, or a lost connection. `lightStateOf` says what the light shows, and `seesEverything` whether there may be more calls.
