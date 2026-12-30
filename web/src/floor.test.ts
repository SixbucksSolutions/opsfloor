import { describe, expect, it } from "vitest";
import {
  agent,
  call,
  laptop,
  light,
  silentLaptop,
  storyUntil,
} from "../tests/made-up.ts";
import type { Agent, Event, Light } from "./api/types.ts";
import {
  after,
  callersOf,
  emptyFloor,
  type Floor,
  seesEverything,
} from "./floor.ts";

function snapshotWith(now: Light, ...agents: readonly Agent[]): Event {
  return {
    type: "snapshot",
    agents,
    sites: [laptop()],
    light: now,
    drill: false,
  };
}

const snapshot = (...agents: readonly Agent[]): Event =>
  snapshotWith(light(), ...agents);

/** The light when these call. */
const calling = (...ids: readonly string[]): Light =>
  light({ calls: ids.map((id) => call(id)) });
const news = (now: Light): Event => ({ type: "light", light: now });

function afterAll(...events: readonly Event[]): Floor {
  let floor = emptyFloor;
  for (const event of events) {
    floor = after(floor, event);
  }
  return floor;
}

const doing = ({ agents }: Floor): unknown[] =>
  [...agents.values()].map(({ status, waiting_for: need }) => [status, need]);

const ids = ({ agents }: Floor): string[] => [...agents.keys()];
const callIds = ({ light: { calls } }: Floor): string[] => [...calls.keys()];

describe("The floor", () => {
  it("Orders what it does not know yet by project and title", () => {
    const floor = afterAll(
      snapshot(
        agent("a", { project: "Lighthouse", title: "Zebra" }),
        agent("b", { project: "Lighthouse", title: "Ant" }),
        agent("c", { project: "Harbor", title: "Mole" }),
      ),
    );
    expect(ids(floor)).toStrictEqual(["c", "b", "a"]);
  });

  it("Takes the others from a snapshot in which one title is no text", () => {
    const broken = Object.assign(agent("a"), { title: { toString: 1 } });
    const floor = afterAll(snapshot(agent("b"), broken, agent("c")));
    expect(ids(floor).toSorted()).toStrictEqual(["a", "b", "c"]);
  });

  it("Keeps an agent where it is, whatever changes about it", () => {
    const floor = afterAll(
      snapshot(agent("a"), agent("b")),
      { type: "agent", agent: agent("c", { title: "Aardvark" }) },
      { type: "agent", agent: agent("a", { title: "Zebra" }) },
    );
    expect(ids(floor)).toStrictEqual(["a", "b", "c"]);
    expect(floor.agents.get("a")?.title).toBe("Zebra");
  });

  it("Takes from a new snapshot who is there, and keeps the order", () => {
    const floor = afterAll(
      snapshot(agent("a"), agent("b"), agent("c")),
      { type: "agent_left", id: "a" },
      { type: "agent", agent: agent("a") },
      snapshot(agent("0"), agent("a"), agent("c")),
    );
    expect(ids(floor)).toStrictEqual(["c", "a", "0"]);
  });

  it("Changes a machine, and nothing at a heartbeat", () => {
    const silent = laptop({ reporting: false });
    const floor = afterAll(snapshot(), { type: "site", site: silent });
    expect([...floor.sites.values()]).toStrictEqual([silent]);
    expect(
      after(floor, { type: "heartbeat", at: "2026-01-01T12:00:15Z" }),
    ).toBe(floor);
  });

  it("Makes what a newer OpsFloor says into what this page knows", () => {
    const agents = [
      Object.assign(agent("a"), { status: "waiting", waiting_for: "payment" }),
      Object.assign(agent("b"), { status: "dreaming" }),
    ];
    const wanted = [
      ["waiting", "other"],
      ["unknown", null],
    ];
    const single = afterAll(
      ...agents.map((one): Event => ({ type: "agent", agent: one })),
    );
    const whole = afterAll(snapshot(...agents));
    expect(doing(single)).toStrictEqual(wanted);
    expect(doing(whole)).toStrictEqual(wanted);
  });
});

describe("The light on the floor", () => {
  it("Is not known before the first news", () => {
    expect(emptyFloor.light.state).toBe("unknown");
    expect(emptyFloor.drill).toBe(false);
  });

  // The table in crates/opsfloor-core/src/fake.rs. The last column is whether there may be more calls.
  it.for([
    [0, "unknown", 0, true],
    [0.5, "unknown", 0, true],
    [1, "calm", 0, false],
    [2, "on", 1, false],
    [3, "on", 2, false],
    [4, "on", 2, false],
    [5, "on", 1, false],
    [6, "on", 3, false],
    [7, "on", 3, false],
    [8, "on", 3, false],
    [9, "calm", 0, false],
    [10, "calm", 0, false],
    [54, "unknown", 0, true],
    [56, "on", 1, true],
    [58, "unknown", 0, true],
    [60, "calm", 0, false],
    [103, "unknown", 0, true],
    [105, "on", 1, true],
    [107, "unknown", 0, true],
    [109, "calm", 0, false],
    [111, "unknown", 0, true],
    [113, "calm", 0, false],
  ] as const)(
    "Is right %s s into the made-up story: %s, %i calls, maybe more: %s",
    ([seconds, state, calls, maybeMore]) => {
      const now = afterAll(...storyUntil(seconds)).light;
      expect([now.state, now.calls.size, !seesEverything(now)]).toStrictEqual([
        state,
        calls,
        maybeMore,
      ]);
    },
  );

  it("Names an agent that nobody can read although its source reports", () => {
    const { agents, light: now } = afterAll(...storyUntil(111));
    expect(now.gaps).toStrictEqual([]);
    expect(now.unclear.map((id) => agents.get(id)?.title)).toStrictEqual([
      "Lighthouse keeper",
    ]);
  });

  it("Names an agent whose prompts nobody would notice, and changes no state for it", () => {
    for (const [seconds, state] of [
      [1, "calm"],
      [2, "on"],
      [54, "unknown"],
    ] as const) {
      const { agents, light: now } = afterAll(...storyUntil(seconds));
      expect(now.state).toBe(state);
      expect(
        now.prompts_unseen.map((id) => agents.get(id)?.title),
      ).toStrictEqual(["Count the lamp's steps"]);
    }
    const { light: now } = afterAll(...storyUntil(9));
    expect(now).toMatchObject({ state: "calm", prompts_unseen: [] });
    expect(seesEverything(light({ prompts_unseen: ["a"] }))).toBe(true);
  });

  it("Has each speed, and none for a word that it does not know", () => {
    const { agents } = afterAll(...storyUntil(7));
    const speeds = new Set([...agents.values()].map(({ speed }) => speed));
    expect(speeds).toStrictEqual(
      new Set(["standard", "fast", "ultrafast", null]),
    );
    const strange = Object.assign(agent("a"), { speed: "warp" });
    expect(afterAll(snapshot(strange)).agents.get("a")?.speed).toBeNull();
  });

  describe("When an agent does what only this page has no word for", () => {
    const strange = Object.assign(agent("b"), { status: "dreaming" });
    const calm = afterAll(snapshot(agent("a"), agent("b")));
    const unsure = after(calm, { type: "agent", agent: strange });

    it("Is not calm, and names the agent", () => {
      expect(calm.light.state).toBe("calm");
      expect(unsure.light).toMatchObject({ state: "unknown", unclear: ["b"] });
      expect(seesEverything(unsure.light)).toBe(false);
    });

    it("Says the same to a page that loads then", () => {
      const loaded = afterAll(snapshot(agent("a"), strange));
      expect(loaded.light).toStrictEqual(unsure.light);
    });

    // OpsFloor says nothing new about its light then.
    it.for<Event>([
      { type: "agent", agent: agent("b") },
      { type: "agent_left", id: "b" },
    ])("Is calm again when that is over, by the news $type", (over) => {
      expect(after(unsure, over).light).toStrictEqual(calm.light);
    });

    it("Names it once, also when nobody would notice its prompts", () => {
      const { light: now } = after(
        unsure,
        news(light({ prompts_unseen: ["a", "b"] })),
      );
      expect(now).toMatchObject({ unclear: ["b"], prompts_unseen: ["a"] });
    });

    it("Is on when somebody calls, and there may be more", () => {
      const { light: now } = after(unsure, news(calling("1")));
      expect(now).toMatchObject({ state: "on", unclear: ["b"] });
    });
  });

  it("Names no agent whose machine is silent, since the gap stands for it", () => {
    const { light: now } = afterAll(
      snapshotWith(
        light({ gaps: [silentLaptop] }),
        agent("a", { status: "unknown" }),
      ),
    );
    expect(now).toMatchObject({ state: "unknown", unclear: [] });
  });

  it("Keeps a call where it is, through news and through a new snapshot", () => {
    const floor = afterAll(
      snapshotWith(calling("b", "a")),
      // One that has waited longer than the others is known only now.
      news(calling("new", "a", "b")),
    );
    expect(callIds(floor)).toStrictEqual(["b", "a", "new"]);
    const later = after(floor, snapshotWith(calling("newer", "new", "a")));
    expect(callIds(later)).toStrictEqual(["a", "new", "newer"]);
    // One that is answered and calls again is a new one.
    const without = after(later, news(calling("new")));
    const again = after(without, news(calling("a", "new")));
    expect(callIds(again)).toStrictEqual(["new", "a"]);
  });

  it("Takes what is new about a call that it knows", () => {
    const written = call("a", { what: "Allow it" });
    const floor = afterAll(
      news(calling("a")),
      news(light({ calls: [written] })),
    );
    expect(floor.light.calls.get("a")?.what).toBe("Allow it");
  });

  it("Makes what a newer OpsFloor says of the light into what this page knows", () => {
    const strange = Object.assign(light(), {
      state: "blinking",
      calls: [Object.assign(call("a"), { waiting_for: "payment" })],
      gaps: [{ ...silentLaptop, watched: "phones" }, silentLaptop],
    });
    const floor = afterAll(news(strange));
    expect(floor.light.state).toBe("unknown");
    expect(floor.light.calls.get("a")?.waiting_for).toBe("other");
    expect(floor.light.gaps.map(({ watched }) => watched)).toStrictEqual([
      "other",
      "agents",
    ]);
  });

  it("Says which agents need a person, those that only have a card too", () => {
    const calls = [
      call("one", { agent: "idle" }),
      call("nobody"),
      call("two", { agent: "idle" }),
    ];
    const floor = afterAll(
      snapshotWith(
        light({ calls }),
        agent("idle"),
        agent("quiet"),
        // The news of its call has not come yet.
        agent("waits", { status: "waiting" }),
      ),
    );
    const callers = [...callersOf(floor)].map(([id, its]) => [
      id,
      its.map((one) => one.id),
    ]);
    expect(callers).toStrictEqual([
      ["waits", []],
      ["idle", ["one", "two"]],
    ]);
  });

  it("Says that it is a drill until another program says otherwise", () => {
    const drill: Event = {
      type: "snapshot",
      agents: [],
      sites: [],
      light: light(),
      drill: true,
    };
    const floor = afterAll(drill, news(light()));
    expect(floor.drill).toBe(true);
    expect(after(floor, snapshot()).drill).toBe(false);
  });
});
