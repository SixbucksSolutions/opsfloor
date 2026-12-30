import { describe, expect, it } from "vitest";
import { agent, call, card, laptop } from "../../tests/made-up.ts";
import type { Agent } from "../api/types.ts";
import {
  callWords,
  callerOf,
  headings,
  placeOf,
  summaryOf,
  tabTitle,
  titleOf,
  whatOf,
} from "./words.ts";

describe("What the light says", () => {
  it("Has other words for each state", () => {
    expect(new Set(Object.values(headings)).size).toBe(3);
  });

  it("Says that there may be more calls when it cannot see everything", () => {
    expect(summaryOf("on", 1, true, false)).toBe("1 call waits for you.");
    expect(summaryOf("on", 2, true, false)).toBe("2 calls wait for you.");
    expect(summaryOf("on", 2, false, false)).toBe(
      "2 calls wait for you, and there may be more.",
    );
  });

  it("Does not say that it sees everything while it would miss prompts", () => {
    const said = (["calm", "on", "unknown"] as const).map((state) =>
      [false, true].map((misses) => summaryOf(state, 1, true, false, misses)),
    );
    expect(said).toStrictEqual([
      [
        "OpsFloor sees everything that it watches.",
        "As far as OpsFloor can see.",
      ],
      ["1 call waits for you.", "1 call waits for you."],
      ["Somebody may need you.", "Somebody may need you."],
    ]);
  });

  it("Speaks of the past once there is no news", () => {
    expect(summaryOf("unknown", 0, true, true)).toBe(
      "The news stopped. Somebody may need you.",
    );
    expect(summaryOf("unknown", 1, true, true)).toBe(
      "The news stopped. 1 call waited for you then.",
    );
  });

  it("Says where an agent runs, as far as anybody knows", () => {
    const sites = new Map([["laptop", laptop()]]);
    const harbor = { site: "laptop", folder: "/work/harbor" };
    expect(placeOf(harbor, sites)).toBe("Runs on Laptop in /work/harbor");
    expect(placeOf({ ...harbor, folder: null }, sites)).toBe("Runs on Laptop");
    expect(placeOf(harbor, new Map())).toBe("Runs on laptop in /work/harbor");
  });

  it("Begins the title of the tab with what a narrow one still shows", () => {
    expect([
      tabTitle("on", 1, true),
      tabTitle("on", 1, false),
      tabTitle("on", 12, true),
      tabTitle("calm", 0, true),
      tabTitle("unknown", 0, false),
      // On a lost page the calls are the last ones, and nobody knows whether they still wait.
      tabTitle("unknown", 3, true),
    ]).toStrictEqual([
      "1 needs you | OpsFloor",
      "1+ need you | OpsFloor",
      "12 need you | OpsFloor",
      "Nobody needs you | OpsFloor",
      "STALE | OpsFloor",
      "STALE | OpsFloor",
    ]);
  });

  it("Tells a screen reader who calls for what, and only how many when they are many", () => {
    const agents = new Map([["a", agent("a", { title: "Lamp dev lead" })]]);
    const known = call("1", { agent: "a", what: "Choose the color" });
    // A newer OpsFloor could leave out what this page counts on.
    const broken = call("2");
    Reflect.deleteProperty(broken, "card");
    expect(callWords([known, call("3")], agents)).toBe(
      "Lamp dev lead needs you: Choose the color. An agent that is not known needs you: Card #0001.",
    );
    expect(callWords([broken], agents)).toBe("A new call cannot be shown.");
    expect(callWords([known, known, known, known], agents)).toBe(
      "4 new calls.",
    );
  });

  it("Names who calls, and why it is not known when it is not", () => {
    const agents = new Map([
      ["a", agent("a", { title: "Lamp dev lead" })],
      ["untitled", agent("untitled", { title: null })],
    ]);
    const signed = "claude://resume?session=made-up";
    const names = [
      call("1", { agent: "a" }),
      call("2", { agent: "untitled" }),
      call("3"),
      call("4", { answer_url: signed }),
      // The agent has just left, and the light has not said so yet.
      call("5", { agent: "gone" }),
    ].map((one) => callerOf(one, agents));
    expect(names).toStrictEqual([
      { name: "Lamp dev lead", isKnown: true },
      { name: "An agent with no title", isKnown: true },
      { name: "Agent not known, card not signed", isKnown: false },
      { name: "Agent not known, not in the list", isKnown: false },
      { name: "Agent not known, not in the list", isKnown: false },
    ]);
  });

  it("Says for what: what was written, or the prompt, or the card's title", () => {
    const lamp = card("#0007", { title: "Make the lamp turn" });
    const written = call("1", {
      card: lamp,
      what: "Choose the color",
      waiting_for: "permission",
    });
    const prompt = call("2", { card: lamp, waiting_for: "permission" });
    const titled = call("3", { card: lamp });
    const bare = call("4", { card: null });
    expect(
      [written, prompt, titled, bare].map((one) => whatOf(one, false)),
    ).toStrictEqual([
      "Choose the color",
      "Needs permission",
      "Make the lamp turn",
      "Waiting",
    ]);
    expect(whatOf(prompt, true)).toBe("Needed permission");
  });

  it("Has a name for each agent within a sentence", () => {
    expect(titleOf(agent("a", { title: "Lamp dev lead" }))).toBe(
      "Lamp dev lead",
    );
    expect(titleOf(agent("a", { title: null }))).toBe("an agent with no title");
    const nobody = new Map<string, Agent>();
    expect(titleOf(nobody.get("gone"))).toBe(
      "an agent that is not in the list",
    );
  });
});
