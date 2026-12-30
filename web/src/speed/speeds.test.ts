import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import type { Speed } from "../api/types.ts";
import SpeedMark from "./SpeedMark.svelte";
import { speedWords } from "./speeds.ts";

function drawn(speed: Speed | null): Element | null {
  const target = document.createElement("div");
  const mark = mount(SpeedMark, { target, props: { speed } });
  onTestFinished(async () => unmount(mark));
  flushSync();
  return target.firstElementChild;
}

describe("The mark of a speed", () => {
  it("Has a drawing and a name of its own for each speed above standard", () => {
    const marks = (["fast", "ultrafast"] as const).map((speed) => drawn(speed));
    expect(marks.map((mark) => mark?.getAttribute("role"))).toStrictEqual([
      "img",
      "img",
    ]);
    expect(
      marks.map((mark) => mark?.querySelector("title")?.textContent),
    ).toStrictEqual(["Fast", "Ultrafast"]);
    const shapes = marks.map((mark) =>
      mark?.querySelector("path")?.getAttribute("d"),
    );
    expect(new Set(shapes).size).toBe(2);
  });

  it("Is not there for standard speed, nor for one that nobody knows", () => {
    expect(drawn("standard")).toBeNull();
    expect(drawn(null)).toBeNull();
  });

  it("Is told in words, and an unknown one never as standard", () => {
    expect(speedWords("standard")).toBe("Standard speed");
    expect(speedWords(null)).toBe("Speed not known");
  });
});
