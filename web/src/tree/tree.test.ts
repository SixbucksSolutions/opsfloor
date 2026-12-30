import { describe, expect, it } from "vitest";
import { agent, storyUntil, subagent } from "../../tests/made-up.ts";
import type { Agent } from "../api/types.ts";
import { after, emptyFloor } from "../floor.ts";
import { type Branch, rowsOf, treeOf } from "./tree.ts";

/** The tree in one line, such as `a(b(c) d)`. */
function drawn(branches: readonly Branch[]): string {
  return branches
    .map(({ agent: { id }, children }) =>
      children.length === 0 ? id : `${id}(${drawn(children)})`,
    )
    .join(" ");
}

function tree(...agents: readonly Agent[]): string {
  const byId = new Map(agents.map((one) => [one.id, one]));
  return drawn(treeOf(byId));
}

/** The titles in the made-up story, each as far to the right as its agent is deep. */
function titlesAt(seconds: number): string[] {
  let floor = emptyFloor;
  for (const event of storyUntil(seconds)) {
    floor = after(floor, event);
  }
  const lines = (branches: readonly Branch[], depth: number): string[] =>
    branches.flatMap(({ agent: { title }, children }) => [
      `${"  ".repeat(depth)}${title}`,
      ...lines(children, depth + 1),
    ]);
  return lines(treeOf(floor.agents), 0);
}

const lead = (number: number): Agent =>
  agent(`lead${number}`, { title: `T01 dev lead ${number}`, parent: "a" });

describe("The tree", () => {
  it("Has four levels in the made-up story", () => {
    const four = [
      "Lighthouse keeper",
      "  Lighthouse architect",
      "    Lamp dev lead",
      "      Count the lamp's steps",
    ];
    const start = titlesAt(1);
    expect(start).toStrictEqual(expect.arrayContaining(four));
    expect(start).toContain("    Read the lamp's manual");
    expect(titlesAt(113)).toStrictEqual(four);
  });

  it("Puts each agent under the one that started it, however deep, and in any order", () => {
    const agents = [
      subagent("c", "a", { parent: "b" }),
      agent("a"),
      subagent("d", "a"),
      subagent("b", "a"),
      agent("e", { parent: "c", lab: "openai" }),
    ];
    expect(tree(...agents)).toBe("a(b(c(e)) d)");
  });

  it("Puts a subagent whose parent is not in the list under its session", () => {
    const orphan = subagent("b", "a", { parent: "gone" });
    const [top] = treeOf(
      new Map([
        ["a", agent("a")],
        ["b", orphan],
      ]),
    );
    expect(top?.children).toMatchObject([
      { agent: orphan, children: [], lacksParent: true },
    ]);
    expect(top?.lacksParent).toBe(false);
  });

  it("Shows an agent at the top when neither its parent nor its session is there", () => {
    expect(tree(agent("a", { parent: "gone" }))).toBe("a");
    expect(tree(subagent("b", "gone", { parent: "gone too" }))).toBe("b");
  });

  it.for([
    [
      "Two subagents that name each other",
      "s(a b)",
      agent("s"),
      subagent("a", "s", { parent: "b" }),
      subagent("b", "s", { parent: "a" }),
    ],
    ["An agent that names itself", "a", agent("a", { parent: "a" })],
    [
      "A session under its own subagent",
      "s(a)",
      agent("s", { parent: "a" }),
      subagent("a", "s"),
    ],
    [
      "A session under one of two subagents that name each other",
      "s(a b)",
      agent("s", { parent: "a" }),
      subagent("a", "s", { parent: "b" }),
      subagent("b", "s", { parent: "a" }),
    ],
    [
      "Two sessions that name each other",
      "s(a) t",
      agent("s", { parent: "t" }),
      agent("t", { parent: "s" }),
      subagent("a", "s"),
    ],
    [
      "Subagents that name each other as session too",
      "a b",
      subagent("a", "b"),
      subagent("b", "a"),
    ],
  ] as const)("Shows everybody in a circle: %s", ([, wanted, ...agents]) => {
    expect(tree(...agents)).toBe(wanted);
    // The order in which they came decides who comes first, and nothing else.
    const turned = tree(...agents.toReversed());
    expect(turned.match(/\w/gu)?.toSorted()).toStrictEqual(
      agents.map(({ id }) => id).toSorted(),
    );
    expect(turned).toHaveLength(wanted.length);
  });

  it("Orders those beside each other by title, with its numbers as numbers, however they came", () => {
    const agents = [
      ...[5, 9, 2, 10, 1].map((number) => lead(number)),
      agent("a"),
      agent("untitled", { title: null, parent: "a" }),
    ];
    expect(tree(...agents)).toBe("a(lead1 lead2 lead5 lead9 lead10 untitled)");
    expect(tree(...agents.toReversed())).toBe(tree(...agents));
  });

  it("Keeps that order whatever an agent does", () => {
    for (const status of ["working", "waiting", "ended", "unknown"] as const) {
      const news = { status, commands: 7, model: "other", seen_at: "Later" };
      expect(tree(agent("c"), agent("b", news), agent("a"))).toBe("a b c");
    }
  });

  it("Puts sessions before subagents, and at the top each project together", () => {
    expect(
      tree(
        subagent("helper", "keeper", { title: "A" }),
        agent("keeper", { title: "Keeper", project: "Lighthouse" }),
        agent("lead", { title: "Lead", parent: "keeper", project: "Harbor" }),
        agent("nowhere", { title: "A", project: null }),
        agent("other", { title: "Z", project: "Harbor" }),
        agent("architect", { title: "B", project: "Lighthouse" }),
      ),
    ).toBe("other architect keeper(lead helper) nowhere");
  });

  it("Gives every agent a row, whatever a newer OpsFloor says of it", () => {
    const strange = Object.assign(agent("a"), {
      title: 7,
      project: {},
      parent: undefined,
      session: undefined,
      ticket: { title: null },
    });
    expect(tree(agent("b"), strange)).toBe("b a");
  });

  it("Folds a branch, and says who is in it", () => {
    const agents = [
      agent("a"),
      agent("b", { parent: "a" }),
      agent("c", { parent: "b" }),
      agent("d", { parent: "a" }),
    ];
    const branches = treeOf(new Map(agents.map((one) => [one.id, one])));
    const lines = (...folded: readonly string[]): unknown[] =>
      rowsOf(branches, (id) => folded.includes(id)).map(
        ({ branch, level, place, beside, above, hidden, isFolded }) => [
          branch.agent.id,
          level,
          `${place}/${beside}`,
          above?.id,
          isFolded,
          hidden.join(" "),
        ],
      );
    expect(lines("b")).toStrictEqual([
      ["a", 1, "1/1", undefined, false, ""],
      ["b", 2, "1/2", "a", true, "c"],
      ["d", 2, "2/2", "a", false, ""],
    ]);
    // One with nobody under it has nothing to fold, and is not told as folded.
    expect(lines("a", "d")).toStrictEqual([
      ["a", 1, "1/1", undefined, true, "b c d"],
    ]);
    expect(lines("d")).toHaveLength(4);
  });
});
