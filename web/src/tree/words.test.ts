import { describe, expect, it } from "vitest";
import { agent } from "../../tests/made-up.ts";
import { modelWords, statusWords } from "./words.ts";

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

  it("Names a model with its effort, and never guesses one", () => {
    expect(modelWords({ model: "opus", effort: "high" })).toBe("opus/high");
    expect(modelWords({ model: "opus", effort: null })).toBe("opus");
    expect(modelWords({ model: null, effort: "high" })).toBe(
      "Model not known, effort high",
    );
    expect(modelWords({ model: null, effort: null })).toBe("Model not known");
  });
});
