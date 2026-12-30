import { describe, expect, it } from "vitest";
import { agent, call, card } from "../../tests/made-up.ts";
import type { Agent } from "../api/types.ts";
import { callerOf, headings, summaryOf, titleOf, whatOf } from "./words.ts";

describe("What the light says", () => {
  it("Has other words for each state", () => {
    expect(new Set(Object.values(headings)).size).toBe(3);
  });

  it("Says that there may be more calls when it cannot see everything", () => {
    expect(summaryOf("on", 1, true)).toBe("1 call waits for you.");
    expect(summaryOf("on", 2, true)).toBe("2 calls wait for you.");
    expect(summaryOf("on", 2, false)).toBe(
      "2 calls wait for you, and there may be more.",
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
      { name: "Agent not known, since nobody signed the card", isKnown: false },
      { name: "Agent not known, since it is not in the list", isKnown: false },
      { name: "Agent not known, since it is not in the list", isKnown: false },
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
