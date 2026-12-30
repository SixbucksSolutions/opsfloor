import { flushSync, mount, unmount } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { storyUntil } from "../../tests/made-up.ts";
import { fakeEvents } from "../api/fake-events.ts";
import { after, emptyFloor, type Floor } from "../floor.ts";
import Tree from "./Tree.svelte";

const keeper = "4b235b6f-78df-5ee6-a84d-dc9140ddb909";
const architect = "e8b430e1-965e-5b83-8eeb-c6ffb8282ea2";

/** Its text, as a person reads it. */
const textOf = (element: Element | null): string =>
  (element?.textContent ?? "").replaceAll(/\s+/gu, " ").trim();

/** Each row in one line: `!` when it is yellow, how deep it is, its title, and what it does, with what a folded one has in it. */
function linesOf(target: Element): string[] {
  return [...target.querySelectorAll("[data-agent]")].map((row) => {
    const depth = Number(row.getAttribute("aria-level")) - 1;
    const folded = textOf(row.querySelector(".folded"));
    return [
      row.classList.contains("needs") ? "!" : " ",
      "  ".repeat(depth),
      textOf(row.querySelector(".title")),
      `: ${textOf(row.querySelector(".word"))}`,
      folded === "" ? "" : ` (${folded})`,
    ].join("");
  });
}

/** The tree at a moment of the made-up story, when somebody has folded these. */
function treeAt(seconds: number, folded: readonly string[]): string[] {
  const kept = Object.fromEntries(folded.map((id) => [id, "2026-01-01"]));
  localStorage.setItem("opsfloor.folded", JSON.stringify(kept));
  let floor: Floor = emptyFloor;
  for (const event of storyUntil(seconds)) {
    floor = after(floor, event);
  }
  const target = document.createElement("div");
  const tree = mount(Tree, {
    target,
    props: {
      floor,
      link: { state: "live", back: undefined },
      isOld: false,
      today: "2026-01-01",
    },
  });
  onTestFinished(async () => {
    await unmount(tree);
  });
  flushSync();
  return linesOf(target);
}

interface Moment {
  /** Every moment of the story at which the tree is this one, in seconds. */
  readonly at: readonly number[];
  readonly open: readonly string[];
  /** With the architect's branch folded, and with the keeper's. */
  readonly architectFolded: readonly string[];
  readonly keeperFolded: readonly string[];
}

/** The story's own table of moments is in `crates/opsfloor-core/src/fake.rs`. */
const moments: readonly Moment[] = [
  {
    at: [0],
    open: [" No title: Idle", " No title: Working", " No title: Working"],
    architectFolded: [
      " No title: Idle",
      " No title: Working",
      " No title: Working",
    ],
    keeperFolded: [
      " No title: Idle",
      " No title: Working",
      " No title: Working",
    ],
  },
  {
    at: [0.5, 1],
    open: [
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working",
      "     Lamp dev lead: Working",
      "       Count the lamp's steps: Working",
      "     Read the lamp's manual: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working (3 folded, 3 working)",
    ],
    keeperFolded: [" Lighthouse keeper: Idle (4 folded, 4 working)"],
  },
  {
    at: [2, 5, 6],
    open: [
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working",
      "!    Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
      "     Read the lamp's manual: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Working (1 of 3 folded needs you)",
    ],
    keeperFolded: ["!Lighthouse keeper: Idle (1 of 4 folded needs you)"],
  },
  {
    at: [3, 4],
    open: [
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Needs permission",
      "!    Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
      "     Read the lamp's manual: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Needs permission (1 of 3 folded needs you)",
    ],
    keeperFolded: ["!Lighthouse keeper: Idle (2 of 4 folded need you)"],
  },
  {
    at: [7],
    open: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working",
      "!    Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
      "     Read the lamp's manual: Working",
    ],
    architectFolded: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Working (1 of 3 folded needs you)",
    ],
    keeperFolded: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      "!Lighthouse keeper: Idle (1 of 4 folded needs you)",
    ],
  },
  {
    at: [8],
    open: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working",
      "!    Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Working (1 of 2 folded needs you)",
    ],
    keeperFolded: [
      " <b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">: Idle",
      "!Lighthouse keeper: Idle (1 of 3 folded needs you)",
    ],
  },
  {
    at: [9, 10, 60, 103, 107, 109, 113],
    open: [
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working",
      "     Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Idle",
      "   Lighthouse architect: Working (2 folded, 1 working)",
    ],
    keeperFolded: [" Lighthouse keeper: Idle (3 folded, 2 working)"],
  },
  {
    at: [54, 58],
    open: [
      " Lighthouse keeper: Unknown",
      "   Lighthouse architect: Unknown",
      "     Lamp dev lead: Unknown",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Unknown",
      "   Lighthouse architect: Unknown (2 folded, 1 unknown)",
    ],
    keeperFolded: [" Lighthouse keeper: Unknown (3 folded, 2 unknown)"],
  },
  {
    at: [56],
    open: [
      " Lighthouse keeper: Unknown",
      "   Lighthouse architect: Unknown",
      "!    Lamp dev lead: Unknown",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Unknown",
      "!  Lighthouse architect: Unknown (1 of 2 folded needs you)",
    ],
    keeperFolded: ["!Lighthouse keeper: Unknown (1 of 3 folded needs you)"],
  },
  {
    at: [105],
    open: [
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Needs an answer",
      "     Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Idle",
      "!  Lighthouse architect: Needs an answer (2 folded, 1 working)",
    ],
    keeperFolded: ["!Lighthouse keeper: Idle (1 of 3 folded needs you)"],
  },
  {
    at: [111],
    open: [
      " Lighthouse keeper: Unknown",
      "   Lighthouse architect: Working",
      "     Lamp dev lead: Idle",
      "       Count the lamp's steps: Working",
    ],
    architectFolded: [
      " Lighthouse keeper: Unknown",
      "   Lighthouse architect: Working (2 folded, 1 working)",
    ],
    keeperFolded: [" Lighthouse keeper: Unknown (3 folded, 2 working)"],
  },
];

describe("The tree at every moment of the made-up story", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it.for(
    moments.flatMap((moment) =>
      moment.at.map((seconds) => ({ seconds, ...moment })),
    ),
  )(
    "Is right after $seconds s, open and folded",
    ({ seconds, open, architectFolded, keeperFolded }) => {
      expect(treeAt(seconds, [])).toStrictEqual(open);
      expect(treeAt(seconds, [architect])).toStrictEqual(architectFolded);
      expect(treeAt(seconds, [keeper])).toStrictEqual(keeperFolded);
      expect(treeAt(seconds, [architect, keeper])).toStrictEqual(keeperFolded);
    },
  );

  it("Leaves out no moment at which something changes", () => {
    const told = new Set(moments.flatMap(({ at }) => at));
    const changes = fakeEvents
      .filter(({ event: { type } }) => type !== "heartbeat")
      .map(({ after_ms: moment }) => moment / 1000);
    expect([...new Set(changes)].filter((one) => !told.has(one))).toStrictEqual(
      [],
    );
  });
});
