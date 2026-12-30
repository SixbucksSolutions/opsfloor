# The tree

RFC 2119 keywords; the capitals are load-bearing. For whoever works on the left side of the page. What holds for the whole page is in
[the page's README](../../README.md).

## What is where

| File | What it does |
|---|---|
| `tree.ts` | Puts each agent under the one that started it, orders those beside each other, and makes rows of it |
| `pieces.ts`, `CutText.svelte` | Cut a title where it says the same as its neighbors |
| `folds.svelte.ts` | Remembers what a person has folded |
| `stillness.svelte.ts` | Says when no row may move, because somebody points at the tree |
| `unroll.ts` | Opens and closes the rows of a branch over 250 ms |
| `Tree.svelte` | The list, the keyboard, and the machines that do not report |
| `AgentRow.svelte` | A row's place, its color and its branch |
| `AgentCells.svelte`, `Unshown.svelte` | What a row says, and what stands there when that cannot be drawn |
| `models.ts` | Makes the short name of a model out of the lab's own one, in the same way for every lab |
| `latest-models.ts` | The latest model of each family. This is what somebody corrects when a new version ships |
| `../speed/` | The marks for Fast and Ultrafast, and the words for each speed |
| `story.test.ts` | The tree at every moment of the made-up story, open and folded |

## What a row shows

- **Yellow** is a row that needs a person, or a folded branch that has such a row in it. The folded one says how many.
- **A folded branch says how many are in it,** and then what matters most: who needs a person, or else who is unknown, or else who works. One that hides
  somebody unknown has the dashed edge of doubt, so that it does not look calm.
- **Working is bold, with a green edge. Idle is neither.** News alone changes nothing else, and nothing moves or blinks because of it.
- **The project is there only when it is not that of the row above it in the tree,** since it is nearly always the same.
- **A title is cut in what its neighbors have too,** a card's title as well. Each word that tells it from one beside it stays, or of a long word the number, and each
  cut has its "…".
- **A model is named as Terry writes it:** `Opus/high`, and `Sonnet 5.5/medium` when it is not the latest. The lab's own name is in the tooltip, and a screen
  reader gets it as the cell's description, without the effort and the speed that the row has said already.
- **No version means the latest, so the page MUST NOT leave one out unless it is in `latest-models.ts`.** A newer one than that list has its version, and as soon as the page has seen it,
  the one in the list has its version too, until the page is loaded again. `Opus ?` is a model whose version nobody knows, such as a subagent's before its first answer.
- **A name that is not made of a brand, a family and a version alone is shown as the lab writes it.** With a word more it can be another model, and so it can with a date that has
  dashes. Only a date in eight digits and the size of the context, such as `[1m]`, are left out.
- **One bolt is Fast, and two are Ultrafast.** Standard has no mark. A speed that nobody knows has the words "Speed not known", or "Speed ?" where these have no room, since it MUST NOT
  look like standard. The room for the mark is always there, so that no name moves when it comes.
- **From 1600 pixels on, a model's name MUST NOT be cut.** The lab's own name can be long, and goes on in the second line.
- **What a folded branch says stands under its status,** and never in the line of its name, which would lose its end to it.
- **Nothing MAY rest on how wide a letter is,** since each machine has its own fonts. `tree.test.ts` in `tests/browser` reads what is really in view, at many
  widths, with wider and narrower letters. A new layout SHOULD be tried there, right before and after each width at which it changes.
- **The count of commands is in words and opens nothing,** since the API has no more than the count. A row that waits, in a window that is very narrow, has it in the tooltip alone.

## The order

- **At the top** the agents of one project stand together, in the order of the projects' names.
- **Under one agent** the sessions come first, and then the subagents, which come and go. Each group is in the order of the titles, where 10 comes after 9.
- **What an agent does MUST NOT change the order.** A new title does.

## What is folded

- **A branch that nobody has folded is open,** a new one too.
- **It is kept by the ID of the agent at its top,** in the browser's `localStorage`, under `opsfloor.folded`. So it holds after a reload, and when the agent leaves and
  comes back. A session has a new ID after `/clear`, and its branch is then new.
- **An agent that nobody has seen for 90 days is forgotten.** One that is in the list never is. At most 1000 are kept.
- **When the storage is full, blocked or holds nonsense,** the tree still folds, and forgets it with the next reload.
- **Two tabs share it.**

## What moves, and when

- **While the pointer moves over the tree, and for 4 seconds after that, every row stays where it is,** for 10 seconds at the most. What a row says is still from the last
  news, and so is what a folded branch says of those in it, somebody new too. One that has left says "Ended", and one that is new comes afterwards. The light and the header have it at once.
- **Only a fold or an unfold by a person is animated,** over 250 ms, and not for who wants less motion. Terry, 2026-12-30: "do a 200-300 ms animation when expanding or collapsing". A
  row that comes or goes by news, by a reload or by a fold in another tab does so at once, and there the arrow alone turns.
- **What is true is there at the start of it.** The folded row says at once who needs a person, and a row that is closing is `inert`: it takes no click and no focus, and a screen reader
  does not have it. Code that looks for a row MUST leave out `[inert]`.
- **The list is flat,** and `aria-level` says how deep a row is. So a row that gets another place keeps its element, and the keyboard its place.
- **When the row with the focus leaves,** the next one gets the focus, or else the one before. When its branch is folded in another tab, the folded row gets it.

## The keyboard

| Key | What it does |
|---|---|
| Up, Down, Home, End | Go from row to row |
| Right | Opens a folded branch, or goes to the first row in an open one |
| Left | Folds an open branch, or goes to the row above in the tree |
| Enter | Opens the agent's chat, as "Open" does |
| Tab | Goes on to the links |
