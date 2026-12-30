# The page

RFC 2119 keywords; the capitals are load-bearing. For whoever works on the page. What it gets from the API is in
[docs/contract.md](../docs/contract.md).

## Work on it

| Command, in `web/` | What it does |
|---|---|
| `npm run dev` | Serves the page at `http://opsfloor.localhost:5173`, and passes on what it asks of `/api` to port 8822 |
| `npm run story` | Plays the made-up story of the fake source at port 8822, for when the program is not there |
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

- **Text from an agent MUST go into the page as `{text}`,** and a link only through `safeLink`.
- **A row MUST NOT move because of news about another one, at any width.** So a new agent comes last among its siblings, every line of a row
  has a fixed height and is there when it is empty, and a long text is cut. The whole text is in the tooltip.
- **The page MUST NOT say "Live" when it could not draw what it was told.** A mistake while drawing takes away the whole page and says so.
- **A value that the page does not know,** from a newer OpsFloor, is made into one that it knows in `src/floor.ts`.
- **What the page does not know MUST NOT look calm:** an unknown status, a machine that does not report, or a lost connection.
