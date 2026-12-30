import { describe, expect, it } from "vitest";
import {
  agent,
  call,
  card,
  laptop,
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

  it("An agent that still waits has not settled its prompt", () => {
    const waits = agent("a", { status: "waiting", waiting_for: "permission" });
    const seen = through([
      { type: "site", site: laptop() },
      { type: "agent", agent: waits },
      lit({ calls: [call("1", { agent: "a", card: null })] }),
      lit({ gaps: [silentLaptop] }),
    ]);
    expect(placesOf(seen)).toStrictEqual(["1 unseen"]);
    const works = through(
      [{ type: "agent", agent: { ...waits, status: "working" } }],
      seen,
    );
    expect(placesOf(works)).toStrictEqual(["1 over"]);
  });

  it("Leaves the entries down to the one that a pointer rests on", () => {
    const calls = ["1", "2", "3", "4"].map((id) => call(id));
    const { memory } = through([
      lit({ calls }),
      lit({ calls: calls.slice(3) }),
    ]);
    const left = [0, 1, 2, 4].map((kept) =>
      tidied(memory, kept).places.map(({ call: { id } }) => id),
    );
    expect(left).toStrictEqual([
      ["4"],
      ["1", "4"],
      ["1", "2", "4"],
      ["1", "2", "3", "4"],
    ]);
  });

  describe("When something is silent that a call rested on", () => {
    const waiting = agent("a", {
      status: "waiting",
      waiting_for: "permission",
    });
    const prompt = call("1", {
      agent: "a",
      card: null,
      waiting_for: "permission",
    });
    const both = call("1", { agent: "a", waiting_for: "permission" });
    const byCard = call("1", { agent: "a" });
    const waits: readonly Event[] = [
      { type: "site", site: laptop() },
      { type: "agent", agent: waiting },
    ];
    const working: Event = {
      type: "agent",
      agent: agent("a", { status: "working" }),
    };
    const unknown: Event = {
      type: "agent",
      agent: agent("a", { status: "unknown" }),
    };
    const elsewhere: Gap = { ...silentLaptop, name: "Other" };

    it.for<[string, readonly Event[], string]>([
      [
        "A card",
        [lit({ calls: [call("1")] }), lit({ gaps: [silentCards] })],
        "unseen",
      ],
      [
        "A card, while only agents are silent",
        [lit({ calls: [call("1")] }), lit({ gaps: [silentLaptop] })],
        "over",
      ],
      [
        "A prompt",
        [lit({ calls: [prompt] }), unknown, lit({ gaps: [silentLaptop] })],
        "unseen",
      ],
      [
        "A prompt, while only cards are silent",
        [lit({ calls: [prompt] }), working, lit({ gaps: [silentCards] })],
        "over",
      ],
      [
        "A prompt, while another machine is silent",
        [lit({ calls: [prompt] }), working, lit({ gaps: [elsewhere] })],
        "over",
      ],
      [
        "A prompt of an agent that nobody can tell about",
        [lit({ calls: [prompt] }), unknown, lit({ unclear: ["a"] })],
        "unseen",
      ],
      [
        "A prompt, after a new start of OpsFloor whose sources do not report yet",
        [
          lit({ calls: [prompt] }),
          {
            type: "snapshot",
            agents: [],
            sites: [],
            light: light({
              gaps: [{ watched: "agents", name: "Laptop", seen_at: null }],
            }),
            drill: false,
          },
        ],
        "unseen",
      ],
      [
        "Both, when the cards fall silent and then the prompt is answered",
        [
          lit({ calls: [both] }),
          lit({ calls: [prompt], gaps: [silentCards] }),
          working,
          lit({ gaps: [silentCards] }),
        ],
        "unseen",
      ],
      [
        "Both, when the agents fall silent and then the card is answered",
        [
          lit({ calls: [both] }),
          unknown,
          lit({ calls: [byCard], gaps: [silentLaptop] }),
          lit({ gaps: [silentLaptop] }),
        ],
        "unseen",
      ],
    ])("%s", ([, events, presence]) => {
      const seen = through([...waits, ...events]);
      expect(placesOf(seen)).toStrictEqual([`1 ${presence}`]);
      // Once everything reports again, it is known to be over.
      const known = through([working, lit()], seen);
      expect(placesOf(known)).toStrictEqual(["1 over"]);
    });

    it("Is over once its agent does something else, although its machine is silent too", () => {
      const seen = through([
        ...waits,
        lit({ calls: [prompt] }),
        working,
        lit({ gaps: [silentLaptop] }),
      ]);
      expect(placesOf(seen)).toStrictEqual(["1 over"]);
      // The card of a call that was both is another matter.
      const two = through([
        ...waits,
        lit({ calls: [both] }),
        working,
        lit({ gaps: [silentLaptop, silentCards] }),
      ]);
      expect(placesOf(two)).toStrictEqual(["1 unseen"]);
    });

    it("Stays over when something falls silent later, until it calls anew", () => {
      const over = through([
        ...waits,
        lit({ calls: [both, call("2")] }),
        working,
        lit({ calls: [call("2")] }),
      ]);
      const silent = through(
        [
          unknown,
          lit({ calls: [call("2")], gaps: [silentLaptop, silentCards] }),
        ],
        over,
      );
      expect(placesOf(silent)).toStrictEqual(["1 over", "2 here"]);
      const anew = through(
        [
          lit({ calls: [both, call("2")] }),
          unknown,
          lit({ gaps: [silentLaptop, silentCards] }),
        ],
        silent,
      );
      expect(placesOf(anew)).toStrictEqual(["1 unseen", "2 unseen"]);
    });

    it("Never leaves the list, whoever looks", () => {
      const { memory } = through([
        lit({ calls: [call("1")] }),
        lit({ gaps: [silentCards] }),
      ]);
      expect(tidied(memory).places).toHaveLength(1);
    });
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
      expect(now.slice(0, before.length)).toStrictEqual(before);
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
      "STALE. Somebody may need you.",
    ]);
  });

  it("Is the first chat whose prompts nobody would notice, and no other one", () => {
    const lamp: Event = {
      type: "agent",
      agent: agent("a", { title: "Lamp dev lead" }),
    };
    const texts = heard([
      lit(),
      lamp,
      lit({ prompts_unseen: ["a"] }),
      lit({ prompts_unseen: ["a", "b"] }),
      lit(),
      lit({ prompts_unseen: ["b"] }),
      lit({ calls: [first], prompts_unseen: ["b"] }),
      lit({ prompts_unseen: ["b"] }),
    ]);
    expect(texts).toStrictEqual([
      "Nobody needs you. OpsFloor sees everything that it watches.",
      "OpsFloor would miss prompts in 1 chat: Lamp dev lead.",
      "An agent that is not known needs you: Choose the color. 1 call waits for you.",
      "Nobody needs you. As far as OpsFloor can see.",
    ]);
  });

  it("Is a new call before the first such chat, when both come at once", () => {
    expect(
      heard([lit({ calls: [first], prompts_unseen: ["b"] })]),
    ).toStrictEqual([
      "An agent that is not known needs you: Choose the color. 1 call waits for you. OpsFloor would miss prompts in 1 chat: An agent that is not in the list.",
    ]);
  });

  it("Is nothing of such a chat on a page that has lost OpsFloor", () => {
    const { floor } = through([lit({ prompts_unseen: ["b"] })]);
    const lost = after(nothingYet, floor, "unknown", true);
    expect(lost.hasHeardOfMissed).toBe(false);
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
