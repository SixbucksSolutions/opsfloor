import { describe, expect, it } from "vitest";
import { agent, laptop } from "../tests/made-up.ts";
import type { Agent, Event } from "./api/types.ts";
import { after, emptyFloor, type Floor } from "./floor.ts";

function snapshot(...agents: readonly Agent[]): Event {
  return { type: "snapshot", agents, sites: [laptop()] };
}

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
    const news = [
      Object.assign(agent("a"), { status: "waiting", waiting_for: "payment" }),
      Object.assign(agent("b"), { status: "dreaming" }),
    ];
    const wanted = [
      ["waiting", "other"],
      ["unknown", null],
    ];
    const single = afterAll(
      ...news.map((one): Event => ({ type: "agent", agent: one })),
    );
    const whole = afterAll(snapshot(...news));
    expect(doing(single)).toStrictEqual(wanted);
    expect(doing(whole)).toStrictEqual(wanted);
  });
});
