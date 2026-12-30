import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Stillness } from "./stillness.svelte.ts";

describe("Whether the rows stay where they are", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("They stay until the pointer has not moved for 4 seconds", () => {
    const stillness = new Stillness();
    expect(stillness.isHeld).toBe(false);
    stillness.hold();
    vi.advanceTimersByTime(3000);
    stillness.hold();
    vi.advanceTimersByTime(3900);
    expect(stillness.isHeld).toBe(true);
    vi.advanceTimersByTime(200);
    expect(stillness.isHeld).toBe(false);
  });

  it("They stay for 10 seconds at the most, however much the pointer moves", () => {
    const stillness = new Stillness();
    for (let moves = 0; moves < 100; moves += 1) {
      stillness.hold();
      expect(stillness.isHeld).toBe(true);
      vi.advanceTimersByTime(100);
    }
    expect(stillness.isHeld).toBe(false);
  });

  it("They are free as soon as the pointer leaves, and once nobody listens", () => {
    const element = document.createElement("div");
    const stillness = new Stillness();
    const end = stillness.over(element);
    element.dispatchEvent(new Event("pointermove"));
    expect(stillness.isHeld).toBe(true);
    element.dispatchEvent(new Event("pointerleave"));
    expect(stillness.isHeld).toBe(false);
    element.dispatchEvent(new Event("pointerdown"));
    expect(stillness.isHeld).toBe(true);
    end();
    expect(stillness.isHeld).toBe(false);
    element.dispatchEvent(new Event("pointermove"));
    expect(stillness.isHeld).toBe(false);
  });
});
