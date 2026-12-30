import { describe, expect, it } from "vitest";
import { agent } from "../../tests/made-up.ts";
import {
  commandWords,
  foldedWords,
  modelWords,
  momentWords,
  statusWords,
} from "./words.ts";

describe("What the tree says", () => {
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

  it("Counts commands in words, and says nothing when there is none", () => {
    expect(commandWords(1, false)).toBe("Runs 1 command");
    expect(commandWords(12, false)).toBe("Runs 12 commands");
    expect(commandWords(2, true)).toBe("Ran 2 commands");
    expect(commandWords(0, false)).toBeUndefined();
    expect(commandWords(null, false)).toBeUndefined();
  });

  it("Says of a folded branch what matters most", () => {
    const nobody = { calling: 0, unknown: 0, working: 0 };
    const said = [
      nobody,
      { ...nobody, working: 3 },
      { ...nobody, unknown: 1, working: 3 },
      { calling: 1, unknown: 1, working: 3 },
      { ...nobody, calling: 2 },
      { ...nobody, calling: 5 },
    ].map((counts) => [
      foldedWords({ all: 5, ...counts }, false),
      foldedWords({ all: 5, ...counts }, true),
    ]);
    expect(said).toStrictEqual([
      ["5 folded", "5 folded"],
      ["5 folded, 3 working", "5 folded"],
      ["5 folded, 1 unknown", "5 folded, 1 unknown"],
      ["1 of 5 folded needs you", "1 of 5 folded needed you"],
      ["2 of 5 folded need you", "2 of 5 folded needed you"],
      ["5 folded need you", "5 folded needed you"],
    ]);
    expect(foldedWords({ ...nobody, all: 1, calling: 1 }, false)).toBe(
      "1 folded needs you",
    );
  });

  it("Leaves out a moment that cannot be read", () => {
    const today = "2026-01-01";
    expect(momentWords("Since", "2026-01-01T12:00:00Z", today)).toMatch(
      /^Since \d+:00[ap]m$/u,
    );
    expect(momentWords("Since", "Soon", today)).toBeUndefined();
    expect(momentWords("Since", null, today)).toBeUndefined();
    expect(momentWords("Needs you since", "", today, "Needs you")).toBe(
      "Needs you",
    );
  });

  it("Names a model with its effort, and never guesses one", () => {
    expect(modelWords({ model: "opus", effort: "high" })).toBe("opus/high");
    expect(modelWords({ model: "opus", effort: null })).toBe("opus");
    expect(modelWords({ model: null, effort: "high" })).toBe(
      "Model not known, effort high",
    );
    expect(modelWords({ model: null, effort: null })).toBe("Model not known");
  });
});
