import { describe, expect, it } from "vitest";
import {
  agent,
  call,
  card,
  light,
  silentLaptop,
  storyUntil,
} from "../../tests/made-up.ts";
import { fakeEvents } from "../api/fake-events.ts";
import type { Event, Gap, Light } from "../api/types.ts";
import { type Floor, after as floorAfter, emptyFloor } from "../floor.ts";
import { after, type Memory, nothingYet, tidied } from "./places.ts";

const silentCards: Gap = {
  watched: "cards",
  name: "Made-up boards",
  seen_at: "2026-01-01T12:00:00Z",
};

interface Seen {
  readonly floor: Floor;
  readonly memory: Memory;
}

const start: Seen = { floor: emptyFloor, memory: nothingYet };

/** After one more piece of news, on a page that has its connection. */
function told({ floor: old, memory }: Seen, event: Event): Seen {
  const floor = floorAfter(old, event);
  return { floor, memory: after(memory, floor, floor.light.state, false) };
}

/** The news of the light for these, which is calm without any. */
const lit = (seen: Partial<Omit<Light, "state">> = {}): Event => ({
  type: "light",
  light: light(seen),
});

function through(events: readonly Event[], from: Seen = start): Seen {
  let seen = from;
  for (const event of events) {
    seen = told(seen, event);
  }
  return seen;
}

const placesOf = ({ memory }: Seen): string[] =>
  memory.places.map(({ call: { id }, presence }) => `${id} ${presence}`);

describe("The places of the calls", () => {
  it("Keeps the place of a call that is gone, and puts a new one last", () => {
    const seen = through([
      lit({ calls: [call("1"), call("2")] }),
      lit({ calls: [call("3"), call("2")] }),
    ]);
    expect(placesOf(seen)).toStrictEqual(["1 over", "2 here", "3 here"]);
    expect(
      tidied(seen.memory).places.map(({ call: { id } }) => id),
    ).toStrictEqual(["2", "3"]);
    const back = through(
      [lit({ calls: [call("1"), call("2"), call("3")] })],
      seen,
    );
    expect(placesOf(back)).toStrictEqual(["1 here", "2 here", "3 here"]);
  });

  it("Has nothing left when nobody needs anybody", () => {
    const seen = through([lit({ calls: [call("1")] }), lit()]);
    expect(placesOf(seen)).toStrictEqual([]);
  });

  it("Never says that a call is over when OpsFloor only cannot see it anymore", () => {
    const prompt = call("prompt", { agent: "a", card: null });
    const both = [
      { type: "agent", agent: agent("a", { status: "waiting" }) },
      lit({ calls: [call("card"), prompt] }),
    ] as const;
    const noCards = through([
      ...both,
      lit({ calls: [prompt], gaps: [silentCards] }),
    ]);
    expect(placesOf(noCards)).toStrictEqual(["card unseen", "prompt here"]);
    // It may still wait, so it stays, whoever looks.
    expect(tidied(noCards.memory).places).toHaveLength(2);
    const noAgents = through([
      ...both,
      { type: "agent", agent: agent("a", { status: "unknown" }) },
      lit({ calls: [call("card")], gaps: [silentLaptop] }),
    ]);
    expect(placesOf(noAgents)).toStrictEqual(["card here", "prompt unseen"]);
    const answered = through([lit({ gaps: [silentLaptop] })], noAgents);
    expect(placesOf(answered)).toStrictEqual(["card over", "prompt unseen"]);
  });

  it("Is the same when the same news comes twice", () => {
    const seen = through(storyUntil(56));
    const again = after(seen.memory, seen.floor, seen.floor.light.state, false);
    expect(again).toStrictEqual(seen.memory);
  });

  it("Moves no call in the whole made-up story", () => {
    let seen = start;
    for (const { event } of fakeEvents) {
      const before = seen.memory.places.map(({ call: { id } }) => id);
      seen = told(seen, event);
      const now = seen.memory.places.map(({ call: { id } }) => id);
      // Only once nobody needs anybody are they gone, and then all of them.
      expect([[], before]).toContainEqual(now.slice(0, before.length));
      const here = seen.memory.places.filter(
        ({ presence }) => presence === "here",
      );
      expect(here).toHaveLength(seen.floor.light.calls.size);
    }
  });
});

/** Everything that it hears, one after the other. */
function heard(events: readonly Event[]): string[] {
  let seen = start;
  const texts: string[] = [];
  for (const event of events) {
    const { turn } = seen.memory.said;
    seen = told(seen, event);
    if (seen.memory.said.turn !== turn) {
      texts.push(seen.memory.said.text);
    }
  }
  return texts;
}

describe("What a screen reader hears", () => {
  const first = call("1", { what: "Choose the color" });

  it("Is each new call once, and each change of the state", () => {
    const second = call("2", { what: "Oil the hinges" });
    expect(
      heard([
        lit(),
        lit({ calls: [first] }),
        // The same call with other words, and another call instead of it: the count alone would say nothing.
        lit({ calls: [{ ...first, what: "Choose a color" }] }),
        lit({ calls: [second] }),
        lit({ gaps: [silentLaptop] }),
      ]),
    ).toStrictEqual([
      "Nobody needs you. OpsFloor sees everything that it watches.",
      "An agent that is not known needs you: Choose the color. 1 call waits for you.",
      "An agent that is not known needs you: Oil the hinges. 1 call waits for you.",
      "Cannot tell. Somebody may need you.",
    ]);
  });

  it("Is a call anew only when it began anew", () => {
    const lamp = { ...first, card: card("#0007") };
    const later = { ...lamp, began_at: "2026-01-01T13:00:00Z" };
    const texts = heard([
      lit({ calls: [lamp] }),
      lit({ gaps: [silentCards] }),
      lit({ calls: [lamp] }),
      lit(),
      lit({ calls: [later] }),
    ]);
    expect(texts.map((text) => text.includes("Choose"))).toStrictEqual([
      true,
      false,
      false,
      false,
      true,
    ]);
  });
});
