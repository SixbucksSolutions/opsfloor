import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Folds } from "./folds.svelte.ts";

const key = "opsfloor.folded";

const kept = (): unknown => JSON.parse(localStorage.getItem(key) ?? "null");

/** What the page remembers after it is loaded once more. */
function afterReload(...ids: readonly string[]): boolean[] {
  const folds = new Folds();
  return ids.map((id) => folds.has(id));
}

describe("What is folded", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.useFakeTimers({ now: new Date("2026-01-01T12:00:00Z") });
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("Stays folded after a reload, and open after it was opened", () => {
    const folds = new Folds();
    expect(folds.has("a")).toBe(false);
    folds.set("a", true);
    folds.set("b", true);
    folds.set("b", false);
    expect(folds.has("a")).toBe(true);
    expect(afterReload("a", "b")).toStrictEqual([true, false]);
  });

  it("Forgets an agent 90 days after it was last in the list, and never one that is in it", () => {
    const folds = new Folds();
    folds.set("gone", true);
    folds.set("here", true);
    vi.setSystemTime(new Date("2026-04-01T12:00:00Z"));
    new Folds().saw(["here", "never folded"]);
    expect(kept()).toStrictEqual({ here: "2026-04-01", gone: "2026-01-01" });
    vi.setSystemTime(new Date("2026-04-02T12:00:00Z"));
    new Folds().saw(["here"]);
    expect(kept()).toStrictEqual({ here: "2026-04-02" });
  });

  it("Keeps no more than a thousand, and forgets those first that nobody has seen for the longest time", () => {
    const many = Array.from({ length: 1000 }, (_, place) => `old-${place}`);
    const all = new Map([
      ...many.map((id) => [id, "2025-12-31"] as const),
      ["old-7", "2025-12-30"],
    ]);
    localStorage.setItem(key, JSON.stringify(Object.fromEntries(all)));
    new Folds().set("new", true);
    expect(localStorage.getItem(key)?.match(/old|new/gu)).toHaveLength(1000);
    expect(afterReload("new", "old-6", "old-7")).toStrictEqual([
      true,
      true,
      false,
    ]);
  });

  it.for(["", "{", "null", "7", '"a"', '["a"]', '{"a":7,"b":"soon","c":null}'])(
    "Begins with nothing folded when the browser has kept nonsense: %s",
    (nonsense) => {
      localStorage.setItem(key, nonsense);
      const folds = new Folds();
      expect(["0", "a", "b", "c"].map((id) => folds.has(id))).toStrictEqual([
        false,
        false,
        false,
        false,
      ]);
      folds.set("a", true);
      expect(kept()).toStrictEqual({ a: "2026-01-01" });
    },
  );

  it("Remembers for as long as the page is open when the storage is full", () => {
    const folds = new Folds();
    folds.set("before", true);
    vi.stubGlobal("localStorage", {
      getItem: () => '{"before":"2026-01-01"}',
      setItem: () => {
        throw new DOMException("Full", "QuotaExceededError");
      },
    });
    folds.set("a", true);
    folds.set("b", true);
    folds.set("before", false);
    expect(["a", "b", "before"].map((id) => folds.has(id))).toStrictEqual([
      true,
      true,
      false,
    ]);
  });

  it("Remembers for as long as the page is open when the storage is blocked", () => {
    vi.spyOn(globalThis, "localStorage", "get").mockImplementation(() => {
      throw new DOMException("Blocked", "SecurityError");
    });
    const folds = new Folds();
    folds.set("a", true);
    folds.set("b", true);
    folds.set("b", false);
    folds.saw(["a"]);
    expect([folds.has("a"), folds.has("b")]).toStrictEqual([true, false]);
  });

  it("Does what a person does in another tab, and takes nothing back from it", () => {
    const [one, other] = [new Folds(), new Folds()];
    const end = one.follow();
    other.set("a", true);
    globalThis.dispatchEvent(new StorageEvent("storage", { key }));
    expect(one.has("a")).toBe(true);
    // This tab has not heard of it yet.
    one.set("b", true);
    other.set("c", true);
    expect(afterReload("a", "b", "c")).toStrictEqual([true, true, true]);
    end();
    globalThis.dispatchEvent(new StorageEvent("storage", { key }));
    expect(one.has("c")).toBe(false);
  });
});
