import { describe, expect, it } from "vitest";
import { piecesOf } from "./pieces.ts";

/** Each title with what stays in brackets. */
function drawn(...titles: readonly string[]): string[] {
  return piecesOf(titles).map((pieces) =>
    pieces.map(({ text, stays }) => (stays ? `[${text}]` : text)).join(""),
  );
}

describe("The pieces of a title", () => {
  it("Keeps the word that tells one from the others", () => {
    expect(
      drawn(
        "Lighthouse v1.20 T01 dev lead 1",
        "Lighthouse v1.20 T01 dev lead 10",
        "Lighthouse v1.20 T01 dev lead 9",
      ),
    ).toStrictEqual([
      "Lighthouse v1.20 T01 dev lead [1]",
      "Lighthouse v1.20 T01 dev lead [10]",
      "Lighthouse v1.20 T01 dev lead [9]",
    ]);
    expect(
      drawn("Sprint02 T01-S01 dev lead", "Sprint02 T01-S02 dev lead"),
    ).toStrictEqual([
      "Sprint02 T01-[S01] dev lead",
      "Sprint02 T01-[S02] dev lead",
    ]);
    expect(
      drawn("E_Sprint02-T01-S01: Lamp", "E_Sprint02-T02-S01: Lamp"),
    ).toStrictEqual([
      "E_Sprint02-[T01]-S01: Lamp",
      "E_Sprint02-[T02]-S01: Lamp",
    ]);
  });

  it("Keeps the number of a long word, and all of a short one", () => {
    expect(
      drawn("E_Sprint01-T01: Lamp", "E_Sprint12-T01: Lamp", "E_Sprint12-T02"),
    ).toStrictEqual([
      "E_Sprint[01]-T01: Lamp",
      "E_Sprint[12][-][T01]: Lamp",
      "E_Sprint[12][-][T02]",
    ]);
  });

  it("Keeps every word that tells one from some of the others", () => {
    expect(
      drawn(
        "Turn the northern lamp of lighthouse 1",
        "Turn the northern lamp of lighthouse 2",
        "Turn the southern lamp of lighthouse 1",
        "Paint",
      ),
    ).toStrictEqual([
      "[Turn] the [northern] lamp of lighthouse [1]",
      "[Turn] the [northern] lamp of lighthouse [2]",
      "[Turn] the [southern] lamp of lighthouse 1",
      "[Paint]",
    ]);
  });

  it("Cuts one that is alone at its end, as all that are the same", () => {
    expect(drawn("Lamp dev lead")).toStrictEqual(["Lamp dev lead"]);
    expect(drawn("Dev lead", "Dev lead")).toStrictEqual([
      "Dev lead",
      "Dev lead",
    ]);
    expect(drawn("", "")).toStrictEqual(["", ""]);
    expect(drawn()).toStrictEqual([]);
  });

  it("Tells one apart that is the beginning of another one", () => {
    expect(drawn("Turn the lamp", "Turn the lamp off")).toStrictEqual([
      "Turn the [lamp]",
      "Turn the [lamp off]",
    ]);
  });

  it("Keeps only what is around the difference in an endless word", () => {
    const [first] = drawn(
      `${"a".repeat(1000)}x${"b".repeat(1000)}`,
      `${"a".repeat(1000)}y${"b".repeat(1000)}`,
    );
    expect(first).toBe(
      `${"a".repeat(976)}[${"a".repeat(24)}x${"b".repeat(23)}]${"b".repeat(977)}`,
    );
  });

  it("Loses nothing but doubled spaces, whatever the titles are", () => {
    const titles = [
      "  Two\n lines\tand  a tab ",
      "Two lines",
      "👩‍🚀 Fly",
      "👩‍🔬 Look",
      "A",
      "A",
      " ",
    ];
    expect(
      piecesOf(titles).map((pieces) => pieces.map(({ text }) => text).join("")),
    ).toStrictEqual([
      "Two lines and a tab",
      "Two lines",
      "👩‍🚀 Fly",
      "👩‍🔬 Look",
      "A",
      "A",
      "",
    ]);
  });
});
