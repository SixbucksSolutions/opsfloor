import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import {
  agent,
  call,
  card,
  light,
  silentLaptop,
  storyUntil,
} from "../../tests/made-up.ts";
import type { Event, Light as SentLight } from "../api/types.ts";
import { after, emptyFloor, type Floor } from "../floor.ts";
import type { Link } from "../live.svelte.ts";
import Light from "./Light.svelte";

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
  it.for([
    [0.5, "unknown", "Not known", 0],
    [1, "calm", "Nobody needs you", 0],
    [6, "on", "You are needed", 3],
    [54, "unknown", "Not known", 0],
    [56, "on", "You are needed", 1],
    [111, "unknown", "Not known", 0],
    [113, "calm", "Nobody needs you", 0],
  ] as const)(
    "Shows the made-up story as it is after %s s: %s",
    ([seconds, state, heading, calls]) => {
      const shown = draw(afterAll(storyUntil(seconds)));
      expect(shown.dataset["light"]).toBe(state);
      expect(textOf(shown.querySelector("h2"))).toBe(heading);
      expect(shown.querySelectorAll("[data-call]")).toHaveLength(calls);
    },
  );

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
      "OpsFloor cannot tell what Lamp dev lead does.",
    ]);
  });

  it.for([light(), light({ calls: [call("a")] })])(
    "Is neither calm nor on once the page is lost, when it was $state",
    (last) => {
      const shown = draw(floorWith(last), lost);
      expect(shown.dataset["light"]).toBe("unknown");
      expect(textOf(shown)).not.toMatch(/Nobody needs you|You are needed/u);
      // Who called is still there, as the past.
      expect(shown.querySelectorAll("[data-call]")).toHaveLength(
        last.calls.length,
      );
    },
  );
});
