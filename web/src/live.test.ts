import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  onTestFinished,
  vi,
} from "vitest";
import { agent, call, laptop, light } from "../tests/made-up.ts";
import type { Agent, LightState } from "./api/types.ts";
import { lightStateOf, Live, type Reason } from "./live.svelte.ts";

/** Stands in for the browser's `EventSource`, which happy-dom does not have. */
class Stream extends EventTarget {
  static all: Stream[] = [];
  readonly url: string;
  isClosed = false;

  constructor(url: string) {
    super();
    this.url = url;
    Stream.all.push(this);
  }

  close(): void {
    this.isClosed = true;
  }

  say(message: unknown): void {
    this.saySo(JSON.stringify(message));
  }

  saySo(data: string): void {
    this.dispatchEvent(new MessageEvent("message", { data }));
  }

  snapshot(...agents: readonly Agent[]): void {
    this.say({
      type: "snapshot",
      agents,
      sites: [laptop()],
      light: light(),
      drill: false,
    });
  }

  fail(): void {
    this.dispatchEvent(new Event("error"));
  }
}

const ask = vi.fn<typeof fetch>();
const second = 1000;

function begin(): Live {
  const live = new Live();
  onTestFinished(live.start());
  return live;
}

function newest(): Stream {
  const stream = Stream.all.at(-1);
  if (stream === undefined) {
    throw new Error("The page has not connected");
  }
  return stream;
}

const reasonOf = ({ link }: Live): Reason | undefined =>
  link.state === "lost" ? link.reason : undefined;

const shown = ({ floor, link }: Live): LightState =>
  lightStateOf(floor.light, link);

const ids = (live: Live): string[] => [...live.floor.agents.keys()];

beforeEach(() => {
  Stream.all = [];
  vi.useFakeTimers({ now: new Date(2026, 0, 1, 12) });
  vi.stubGlobal("EventSource", Stream);
  vi.stubGlobal("fetch", ask);
  ask.mockResolvedValue(Response.json([]));
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  ask.mockReset();
});

describe("The connection", () => {
  it("Is live from the first snapshot on, and takes each change", () => {
    const live = begin();
    expect(newest().url).toBe("/api/v1/events");
    expect(live.link.state).toBe("connecting");
    newest().say({ type: "agent", agent: agent("too early") });
    expect(live.link.state).toBe("connecting");
    newest().snapshot(agent("a"));
    newest().say({ type: "agent", agent: agent("b") });
    newest().say({ type: "agent_left", id: "a" });
    expect(live.link).toStrictEqual({ state: "live", back: undefined });
    expect(ids(live)).toStrictEqual(["b"]);
  });

  it("Takes the news of the light", () => {
    const live = begin();
    expect(shown(live)).toBe("unknown");
    newest().snapshot(agent("a"));
    expect(shown(live)).toBe("calm");
    newest().say({ type: "light", light: light({ calls: [call("a")] }) });
    expect(shown(live)).toBe("on");
    expect([...live.floor.light.calls.keys()]).toStrictEqual(["a"]);
  });

  it.for([
    ["calm", light()],
    ["on", light({ calls: [call("a")] })],
  ] as const)(
    "Does not know the light once it is lost, when it was %s",
    ([state, last]) => {
      const live = begin();
      newest().snapshot();
      newest().say({ type: "light", light: last });
      expect(shown(live)).toBe(state);
      vi.advanceTimersByTime(45 * second);
      expect(live.link.state).toBe("lost");
      expect(shown(live)).toBe("unknown");
      // What was known stays, for the page to tell as the past.
      expect(live.floor.light.state).toBe(state);
      newest().snapshot();
      expect(shown(live)).toBe("calm");
    },
  );

  it("Passes over a type that it does not know, which still is news", () => {
    const live = begin();
    newest().snapshot(agent("a"));
    vi.advanceTimersByTime(40 * second);
    newest().say({ type: "from_the_future" });
    vi.advanceTimersByTime(40 * second);
    expect(live.link.state).toBe("live");
    expect(ids(live)).toStrictEqual(["a"]);
  });

  it("Is lost after 45 seconds without a message, and connects anew at once", () => {
    const live = begin();
    newest().snapshot(agent("a"));
    const first = newest();
    vi.advanceTimersByTime(44 * second);
    expect(live.link.state).toBe("live");
    vi.advanceTimersByTime(second);
    expect(live.link).toMatchObject({
      state: "lost",
      news: new Date(2026, 0, 1, 12),
      reason: { what: "OpsFloor has sent nothing for 45 seconds." },
    });
    expect([first.isClosed, newest().isClosed]).toStrictEqual([true, false]);
    // What was there stays, in gray, until there is something new.
    expect(ids(live)).toStrictEqual(["a"]);
  });

  it("Says when it came back, and takes what there is now", () => {
    const live = begin();
    newest().snapshot(agent("a"));
    vi.advanceTimersByTime(45 * second);
    newest().snapshot(agent("b"));
    expect(live.link).toStrictEqual({
      state: "live",
      back: new Date(2026, 0, 1, 12, 0, 45),
    });
    expect(ids(live)).toStrictEqual(["b"]);
  });

  it("Sees within a second that the laptop slept, with a clock that stood still", () => {
    const live = begin();
    newest().snapshot();
    // It moves the clock on the wall, and neither the timers nor the steady clock.
    vi.setSystemTime(new Date(2026, 0, 1, 20));
    vi.advanceTimersByTime(second);
    expect(live.link.state).toBe("lost");
    expect(Stream.all).toHaveLength(2);
  });

  it("Is lost when OpsFloor takes the connection and says nothing", () => {
    const live = begin();
    vi.advanceTimersByTime(45 * second);
    expect(live.link).toMatchObject({ state: "lost", news: undefined });
    vi.advanceTimersByTime(45 * second);
    expect(Stream.all).toHaveLength(3);
    expect(Stream.all.filter(({ isClosed }) => !isClosed)).toHaveLength(1);
  });

  it("Asks why after a failure, and tries again 3 seconds after the answer", async () => {
    const live = begin();
    newest().snapshot();
    const answer = Promise.withResolvers<Response>();
    ask.mockReturnValue(answer.promise);
    newest().fail();
    expect(live.link).toMatchObject({ state: "lost", reason: undefined });
    // It waits for the answer first, so that no two attempts mix.
    await vi.advanceTimersByTimeAsync(4 * second);
    expect(Stream.all).toHaveLength(1);
    answer.resolve(
      Response.json({ message: "Open OpsFloor's file." }, { status: 403 }),
    );
    await vi.advanceTimersByTimeAsync(2 * second);
    expect(reasonOf(live)).toStrictEqual({
      what: "OpsFloor refused this page (403).",
      todo: "Open OpsFloor's file.",
    });
    expect(Stream.all).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(2 * second);
    expect(Stream.all).toHaveLength(2);
  });

  it("Asks exactly once after each failure", async () => {
    begin();
    newest().fail();
    await vi.advanceTimersByTimeAsync(4 * second);
    expect(ask.mock.calls.map(([url]) => url)).toStrictEqual([
      "/api/v1/agents",
    ]);
    newest().fail();
    await vi.advanceTimersByTimeAsync(second);
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it.for([
    [
      "does not answer",
      async (): Promise<Response> => {
        throw new TypeError("Failed to fetch");
      },
      "OpsFloor does not answer.",
    ],
    [
      "answers all the same",
      async (): Promise<Response> => Response.json([]),
      "The live news broke off, but OpsFloor still answers.",
    ],
    [
      "breaks, with no word that this page knows",
      async (): Promise<Response> =>
        new Response("<p>Bad gateway</p>", { status: 502 }),
      "OpsFloor answered with an error (502).",
    ],
  ] as const)("Says why when OpsFloor %s", async ([, answer, what]) => {
    const live = begin();
    ask.mockImplementation(answer);
    newest().fail();
    await vi.advanceTimersByTimeAsync(second);
    expect(reasonOf(live)?.what).toBe(what);
    expect(reasonOf(live)?.todo).toMatch(/OpsFloor/u);
  });

  it.for([
    "No JSON",
    '{"type":"snapshot"}',
    '{"type":"snapshot","agents":[],"sites":[],"drill":false}',
  ])("Does not show as live what it cannot read: %s", (data) => {
    const live = begin();
    newest().snapshot(agent("a"));
    newest().saySo(data);
    expect(live.link).toMatchObject({
      state: "lost",
      reason: {
        what: "OpsFloor sent something that this page cannot read.",
      },
    });
    expect(ids(live)).toStrictEqual(["a"]);
    vi.advanceTimersByTime(4 * second);
    expect(Stream.all).toHaveLength(2);
  });

  it("Knows the day when midnight has passed", () => {
    const live = begin();
    expect(live.today).toBe("2026-01-01");
    vi.setSystemTime(new Date(2026, 0, 2, 0, 0, 1));
    vi.advanceTimersByTime(second);
    expect(live.today).toBe("2026-01-02");
  });

  it("Ends for good when the page does", () => {
    const live = new Live();
    const stop = live.start();
    stop();
    expect(newest().isClosed).toBe(true);
    vi.advanceTimersByTime(120 * second);
    expect(Stream.all).toHaveLength(1);
  });
});
