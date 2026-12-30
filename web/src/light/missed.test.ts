import { describe, expect, it } from "vitest";
import { agent, light, subagent } from "../../tests/made-up.ts";
import type { Agent } from "../api/types.ts";
import { after, emptyFloor, type Floor } from "../floor.ts";
import {
  firstMissedWords,
  missedIn,
  missedParts,
  remediesFor,
  rowsFor,
} from "./missed.ts";

/** A floor with these, on which nobody would notice the prompts of `unseen`. */
function floorOf(agents: readonly Agent[], unseen: readonly string[]): Floor {
  let floor = emptyFloor;
  for (const one of agents) {
    floor = after(floor, { type: "agent", agent: one });
  }
  return after(floor, {
    type: "light",
    light: light({ prompts_unseen: unseen }),
  });
}

const lamp = agent("lamp", { title: "Lamp dev lead", lab: "openai" });
const reader = subagent("reader", "lamp", {
  title: "Read the manual",
  lab: "openai",
});
const counter = subagent("counter", "lamp", {
  title: null,
  lab: "openai",
  // Another subagent started it, and a person still answers it in the chat.
  parent: "reader",
});

describe("The chats whose prompts OpsFloor would not notice", () => {
  it("Names a chat once, with its subagents behind it", () => {
    const floor = floorOf(
      [lamp, reader, counter],
      ["counter", "lamp", "reader"],
    );
    expect(missedIn(floor)).toStrictEqual([
      {
        id: "lamp",
        name: "Lamp dev lead",
        project: undefined,
        helpers: ["an agent with no title", "Read the manual"],
        lab: "openai",
      },
    ]);
  });

  it("Names the chat of a subagent also when the chat itself does nothing", () => {
    const [chat, ...others] = missedIn(floorOf([lamp, reader], ["reader"]));
    expect(others).toStrictEqual([]);
    expect(chat).toMatchObject({
      name: "Lamp dev lead",
      helpers: ["Read the manual"],
    });
  });

  it("Leaves out no subagent whose chat is not in the list, and nobody who has just left", () => {
    const untitled = agent("untitled", { title: null, project: "Harbor" });
    const floor = floorOf(
      [reader, counter, untitled],
      ["counter", "gone", "reader", "untitled"],
    );
    expect(missedIn(floor).map(({ name }) => name)).toStrictEqual([
      "Read the manual",
      "An agent with no title, in Lighthouse",
      "An agent with no title, in Harbor",
      "An agent that is not in the list",
    ]);
  });

  it("Tells two with the same title apart by their projects", () => {
    const same = { title: "Oil the hinges", lab: "openai" };
    const agents = [
      agent("a", { ...same, project: "Harbor" }),
      agent("b", { ...same, project: "Lighthouse" }),
      agent("c", { ...same, project: null }),
      lamp,
      agent("d", { title: null, project: "Harbor" }),
      agent("e", { title: null, project: "Harbor" }),
    ];
    const missed = missedIn(
      floorOf(
        agents,
        agents.map(({ id }) => id),
      ),
    );
    expect(missed.map(({ name, project }) => [name, project])).toStrictEqual([
      ["Oil the hinges", "Harbor"],
      ["Oil the hinges", "Lighthouse"],
      ["Oil the hinges", undefined],
      ["Lamp dev lead", undefined],
      ["An agent with no title, in Harbor", undefined],
      ["An agent with no title, in Harbor", undefined],
    ]);
  });

  it("Has them in the order of the page's agents, so that news moves none", () => {
    const agents = ["c", "a", "b"].map((id) => agent(id));
    const named = [["b", "c"], ["a", "b", "c"], ["a"]].map((unseen) =>
      missedIn(floorOf(agents, unseen)).map(({ id }) => id),
    );
    expect(named).toStrictEqual([["c", "b"], ["c", "a", "b"], ["a"]]);
  });

  it("Says how many", () => {
    expect([1, 12].map((count) => missedParts(count).join(""))).toStrictEqual([
      "OpsFloor would miss prompts in 1 chat",
      "OpsFloor would miss prompts in 12 chats",
    ]);
  });

  it("Says to a screen reader which, unless they are many", () => {
    const agents = ["1", "2", "3", "4"].map((id) => agent(id));
    const said = [2, 4].map((count) => {
      const unseen = agents.slice(0, count).map(({ id }) => id);
      return firstMissedWords(missedIn(floorOf(agents, unseen)));
    });
    expect(said).toStrictEqual([
      "OpsFloor would miss prompts in 2 chats: Agent 1, Agent 2.",
      "OpsFloor would miss prompts in 4 chats.",
    ]);
  });

  it("Leaves the last row for how many there are below, when not all fit", () => {
    expect(
      [
        [3, 3],
        [3, 12],
        [12, 3],
        [12, 11],
        [12, 0],
      ].map(([chats = 0, fitting = 0]) => rowsFor(chats, fitting)),
    ).toStrictEqual([3, 3, 2, 10, 1]);
  });
});

const remediesOf = (...labs: readonly string[]): readonly object[] => {
  const agents = labs.map((lab) => agent(lab, { lab }));
  return remediesFor(missedIn(floorOf(agents, labs)));
};

describe("What to do about them", () => {
  it("Leads to the guide for the lab", () => {
    expect(remediesOf("openai")).toStrictEqual([
      {
        lab: "openai",
        text: "to see them: docs/codex-hook.md",
        guide: {
          link: "https://github.com/SixbucksSolutions/opsfloor/blob/main/docs/codex-hook.md",
        },
      },
    ]);
  });

  it("Has a line for a lab that it knows no guide for", () => {
    expect(remediesOf("sirius")).toStrictEqual([
      {
        lab: "sirius",
        text: "OpsFloor's hook for sirius does not run there.",
        guide: undefined,
      },
    ]);
  });

  it("Says which lab it speaks of when there are two", () => {
    expect(remediesOf("openai", "sirius")).toMatchObject([
      { text: "to see those of OpenAI: docs/codex-hook.md" },
      { text: "OpsFloor's hook for sirius does not run there." },
    ]);
  });

  it("Has none when nobody knows the lab", () => {
    const missed = missedIn(floorOf([], ["gone"]));
    expect(remediesFor(missed)).toStrictEqual([]);
  });
});
