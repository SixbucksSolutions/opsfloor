import { describe, expect, it } from "vitest";
import { agent } from "../tests/made-up.ts";
import {
  countsOf,
  dayOf,
  modelWords,
  safeLink,
  statusWords,
  timeWords,
} from "./words.ts";

describe("What the page says", () => {
  it.for([
    [0, 5, "12:05am"],
    [5, 19, "5:19am"],
    [11, 59, "11:59am"],
    [12, 0, "12:00pm"],
    [15, 4, "3:04pm"],
    [23, 59, "11:59pm"],
  ] as const)(
    "Says %i:%i as a person here does: %s",
    ([hour, minute, said]) => {
      // Without a zone, so the test holds in each one.
      const moment = new Date(2026, 0, 2, hour, minute);
      expect(timeWords(moment, dayOf(moment))).toBe(said);
      expect(timeWords(moment.toISOString(), "2026-01-03")).toBe(
        `2026-01-02 ${said}`,
      );
    },
  );

  it("Says what an agent waits for", () => {
    const said = (["permission", "answer", "other", null] as const).flatMap(
      (need) => {
        const one = agent("a", { status: "waiting", waiting_for: need });
        return [statusWords(one, false), statusWords(one, true)];
      },
    );
    expect(said).toStrictEqual([
      "Needs permission",
      "Needed permission",
      "Needs an answer",
      "Needed an answer",
      "Waiting",
      "Was waiting",
      "Waiting",
      "Was waiting",
    ]);
  });

  it("Counts who waits first", () => {
    const agents = (["idle", "waiting", "ended", "idle"] as const).map(
      (status, place) => agent(String(place), { status }),
    );
    expect(countsOf(agents)).toStrictEqual([
      { status: "waiting", count: 1 },
      { status: "idle", count: 2 },
      { status: "ended", count: 1 },
    ]);
  });

  it("Names a model with its effort, and never guesses one", () => {
    expect(modelWords({ model: "opus", effort: "high" })).toBe("opus/high");
    expect(modelWords({ model: "opus", effort: null })).toBe("opus");
    expect(modelWords({ model: null, effort: "high" })).toBe(
      "Model not known, effort high",
    );
    expect(modelWords({ model: null, effort: null })).toBe("Model not known");
  });

  it("Follows only claude:// and https://", () => {
    const good = ["claude://resume?session=made-up", "https://example.com"];
    const bad = [
      // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT follow it.
      "javascript:alert(1)//https://example.com",
      "data:text/html,https://example.com",
      "http://example.com",
      " https://example.com",
      "https:example.com",
      "HTTPS://example.com",
      "\nclaude://resume",
      "",
      null,
    ];
    expect(good.map((url) => safeLink(url))).toStrictEqual(good);
    expect(bad.filter((url) => safeLink(url) !== undefined)).toStrictEqual([]);
  });
});
