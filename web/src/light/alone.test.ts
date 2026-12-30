import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { patience, whenAlone } from "./alone.ts";

describe("When nobody is about to click", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("Is each time that nobody has touched the page for a while", () => {
    let times = 0;
    const stop = whenAlone(() => {
      times += 1;
    });
    vi.advanceTimersByTime(patience - 1);
    globalThis.dispatchEvent(new Event("pointermove"));
    vi.advanceTimersByTime(patience - 1);
    expect(times).toBe(0);
    vi.advanceTimersByTime(1);
    expect(times).toBe(1);
    vi.advanceTimersByTime(patience);
    expect(times).toBe(2);
    stop();
  });

  it("Never comes after it was ended", () => {
    let times = 0;
    const stop = whenAlone(() => {
      times += 1;
    });
    stop();
    globalThis.dispatchEvent(new Event("pointermove"));
    vi.advanceTimersByTime(patience * 2);
    expect(times).toBe(0);
  });
});
