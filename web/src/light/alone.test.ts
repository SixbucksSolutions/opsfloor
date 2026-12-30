import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { onceAlone, patience } from "./alone.ts";

describe("When nobody is about to click", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("Is once nobody has touched the page for a while", () => {
    let times = 0;
    const then = (): void => {
      times += 1;
    };
    const stop = onceAlone(document.createElement("div"), then);
    vi.advanceTimersByTime(patience - 1);
    globalThis.dispatchEvent(new Event("pointermove"));
    vi.advanceTimersByTime(patience - 1);
    expect(times).toBe(0);
    vi.advanceTimersByTime(1);
    expect(times).toBe(1);
    stop();
  });

  it("Is not while the pointer rests on the list, however long", () => {
    const list = document.createElement("div");
    const matches = vi.spyOn(list, "matches").mockReturnValue(true);
    let times = 0;
    const then = (): void => {
      times += 1;
    };
    const stop = onceAlone(list, then);
    vi.advanceTimersByTime(patience * 5);
    expect(times).toBe(0);
    matches.mockReturnValue(false);
    vi.advanceTimersByTime(patience);
    expect(times).toBe(1);
    stop();
  });

  it("Never comes after it was ended", () => {
    let times = 0;
    const then = (): void => {
      times += 1;
    };
    onceAlone(document.createElement("div"), then)();
    globalThis.dispatchEvent(new Event("pointermove"));
    vi.advanceTimersByTime(patience * 2);
    expect(times).toBe(0);
  });
});
