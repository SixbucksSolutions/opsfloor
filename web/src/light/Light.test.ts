import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import {
  agent,
  call,
  card,
  light,
  silentLaptop,
  storyUntil,
  subagent,
} from "../../tests/made-up.ts";
import type { Event, Light as SentLight } from "../api/types.ts";
import { after, emptyFloor, type Floor } from "../floor.ts";
import type { Link } from "../live.svelte.ts";
import Light from "./Light.svelte";
import { headings, tabTitle } from "./words.ts";

const connected: Link = { state: "live", back: undefined };
const lost: Link = { state: "lost", news: undefined, reason: undefined };

/** Draws the light alone, and gives its element. */
function draw(floor: Floor, link: Link = connected): HTMLElement {
  const target = document.createElement("div");
  const part = mount(Light, {
    target,
    props: { floor, link, isOld: link.state === "lost", today: "2026-01-01" },
  });
  onTestFinished(async () => {
    await unmount(part);
  });
  flushSync();
  const shown = target.querySelector<HTMLElement>("[data-light]");
  if (shown === null) {
    throw new Error("There is no light");
  }
  return shown;
}

function afterAll(events: readonly Event[]): Floor {
  let floor = emptyFloor;
  for (const event of events) {
    floor = after(floor, event);
  }
  return floor;
}

const floorWith = (now: SentLight): Floor =>
  afterAll([
    { type: "agent", agent: agent("a", { title: "Lamp dev lead" }) },
    { type: "light", light: now },
  ]);

/** Its text, as a person reads it. */
const textOf = (element: Element | null): string =>
  (element?.textContent ?? "").replaceAll(/\s+/gu, " ").trim();

const linksOf = (element: Element): (string | null)[][] =>
  [...element.querySelectorAll("a")].map((one) => [
    textOf(one),
    one.getAttribute("href"),
  ]);

const listOf = (element: Element): string[] =>
  [...element.querySelectorAll("li")].map((one) => textOf(one));

describe("The light", () => {
  // Every row of the table in `crates/opsfloor-core/src/fake.rs`, in the middle of its time or right after it begins.
  // Every row of the table in `crates/opsfloor-core/src/fake.rs`, right after it begins: the state, how many call, whether there may be more, and
  // whether it says what OpsFloor cannot see.
  it.for([
    [0, "unknown", 0, false, true],
    [0.7, "unknown", 0, false, true],
    [1, "calm", 0, false, false],
    [2, "on", 1, false, false],
    [3, "on", 2, false, false],
    [4, "on", 2, false, false],
    [5, "on", 1, false, false],
    [6, "on", 3, false, false],
    [7, "on", 3, false, false],
    [8, "on", 3, false, false],
    [9, "calm", 0, false, false],
    [10, "calm", 0, false, false],
    [54, "unknown", 0, false, true],
    [56, "on", 1, true, true],
    [58, "unknown", 0, false, true],
    [60, "calm", 0, false, false],
    [103, "unknown", 0, false, true],
    [105, "on", 1, true, true],
    [107, "unknown", 0, false, true],
    [109, "calm", 0, false, false],
    [111, "unknown", 0, false, true],
    [113, "calm", 0, false, false],
  ] as const)(
    "Shows the made-up story as it is after %s s: %s",
    ([seconds, state, calls, hasMore, isBlind]) => {
      const shown = draw(afterAll(storyUntil(seconds)));
      const text = textOf(shown);
      const icon = document.querySelector('link[rel="icon"]');
      expect({
        state: shown.dataset["light"],
        heading: textOf(shown.querySelector("h2")),
        calls: shown.querySelectorAll("[data-call]").length,
        hasMore: text.includes("there may be more"),
        isBlind: text.includes("OpsFloor cannot see"),
        title: document.title,
      }).toStrictEqual({
        state,
        heading: headings[state],
        calls,
        hasMore,
        isBlind,
        title: tabTitle(state, calls, !hasMore),
      });
      expect(icon?.getAttribute("href")).toContain(`/${state}.svg`);
    },
  );

  it("Leaves the tab at not known when it is taken away", async () => {
    const target = document.createElement("div");
    const part = mount(Light, {
      target,
      props: {
        floor: floorWith(light()),
        link: connected,
        isOld: false,
        today: "2026-01-01",
      },
    });
    flushSync();
    expect(document.title).toBe("Nobody needs you | OpsFloor");
    await unmount(part);
    expect(document.title).toBe("STALE | OpsFloor");
    const icons = document.querySelectorAll('link[rel="icon"]');
    expect(icons).toHaveLength(1);
    expect(icons[0]?.getAttribute("href")).toContain("/unknown.svg");
  });

  it("Says in the tab that it is not known before anything else, so also when it cannot be drawn at all", () => {
    document.title = "Nobody needs you | OpsFloor";
    const floor = { ...floorWith(light()), light: undefined };
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- The types rule it out, and a mistake of ours would do it.
    expect(() => draw(floor as unknown as Floor)).toThrow(TypeError);
    expect(document.title).toBe("STALE | OpsFloor");
  });

  it("Leaves the title out of the card's line when it is said above it", () => {
    const now = light({ calls: [call("1")] });
    const shown = draw(floorWith(now));
    expect(textOf(shown.querySelector("[data-call] .card"))).toBe(
      "#0001 on Lighthouse",
    );
  });

  it("Says who, for what, on which card and board, and since when", () => {
    const one = call("1", {
      agent: "a",
      card: card("#0007", { title: "Make the lamp turn" }),
      what: "Choose the color",
      answer_url: "https://example.com/made-up",
      began_at: "2026-01-01T12:04:00",
    });
    const shown = draw(floorWith(light({ calls: [one] })));
    const [said] = listOf(shown);
    expect(said).toContain("Choose the color");
    expect(said).toContain("Lamp dev lead");
    expect(said).toContain("#0007 on Lighthouse, Make the lamp turn");
    expect(said).toContain("Since 12:04pm");
    expect(linksOf(shown)).toStrictEqual([
      ["Answer", "https://example.com/made-up"],
    ]);
  });

  it("Opens the card when there is no chat to answer in, and never a bad link", () => {
    // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT make a link of it.
    const bad = "javascript:alert(1)";
    const board = "http://127.0.0.1:8811/board/made-up";
    const calls = [
      call("unsigned"),
      call("badly signed", { answer_url: bad }),
      call("bad card", { card: card("#0002", { url: bad }) }),
    ];
    const linked = calls.map((one) => {
      const floor = floorWith(light({ calls: [one] }));
      return linksOf(draw(floor));
    });
    expect(linked).toStrictEqual([
      [["Open card", board]],
      [["Open card", board]],
      [],
    ]);
  });

  it("Says what OpsFloor cannot see, also when it has no source for it", () => {
    const gaps = [
      { ...silentLaptop, seen_at: "2026-01-01T12:00:00" },
      { watched: "cards", name: "Made-up boards", seen_at: null },
      { watched: "cards", name: null, seen_at: null },
    ] as const;
    const shown = draw(floorWith(light({ gaps, unclear: ["a"] })));
    expect(listOf(shown)).toStrictEqual([
      "The agents on Laptop. Last seen 12:00pm.",
      "The cards of Made-up boards. Not once since OpsFloor started.",
      "Any card, since OpsFloor reads no board.",
      "What Lamp dev lead does.",
    ]);
  });

  it.for([
    light(),
    light({ calls: [call("1")] }),
    light({ gaps: [silentLaptop] }),
  ])(
    "Says whose prompts it would miss, and stays as it is, when it is $state",
    (last) => {
      const without = draw(floorWith(last));
      const { title } = document;
      const shown = draw(floorWith({ ...last, prompts_unseen: ["a"] }));
      expect(without.querySelector("[data-missed]")).toBeNull();
      expect(textOf(shown.querySelector("[data-missed]"))).toBe(
        "OpsFloor would miss prompts in 1 chat OpsFloor's hook for Anthropic does not run in them. Lamp dev lead",
      );
      expect(shown.dataset["light"]).toBe(last.state);
      expect(textOf(shown.querySelector("h2"))).toBe(headings[last.state]);
      expect(document.title).toBe(title);
    },
  );

  it("Names a chat, and its subagents behind it", () => {
    const floor = afterAll([
      { type: "agent", agent: agent("a", { title: "Lamp dev lead" }) },
      { type: "agent", agent: subagent("b", "a", { title: "Oil it" }) },
      { type: "agent", agent: subagent("c", "a", { title: "Turn it" }) },
      { type: "light", light: light({ prompts_unseen: ["a", "b", "c"] }) },
    ]);
    const shown = draw(floor);
    expect(listOf(shown)).toStrictEqual([
      "Lamp dev lead, with Oil it, Turn it",
    ]);
  });

  it("Says nothing of prompts on a lost page, since that was before", () => {
    const shown = draw(floorWith(light({ prompts_unseen: ["a"] })), lost);
    expect(shown.querySelector("[data-missed]")).toBeNull();
  });

  it.for([light(), light({ calls: [call("a")] })])(
    "Is neither calm nor on once the page is lost, when it was $state",
    (last) => {
      const shown = draw(floorWith(last), lost);
      expect(shown.dataset["light"]).toBe("unknown");
      expect(textOf(shown)).not.toMatch(/Nobody needs you|You are needed/u);
      expect(document.title).toBe("STALE | OpsFloor");
      // Who called is still there, as the past.
      expect(shown.querySelectorAll("[data-call]")).toHaveLength(
        last.calls.length,
      );
    },
  );
});
