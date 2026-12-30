import { describe, expect, it } from "vitest";
import { agent, storyUntil, subagent } from "../../tests/made-up.ts";
import type { Agent } from "../api/types.ts";
import { after, emptyFloor } from "../floor.ts";
import { type Branch, treeOf } from "./tree.ts";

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
    expect(tree(...agents)).toBe("a(d b(c(e)))");
  });

  it("Puts a subagent whose parent is not in the list under its session", () => {
    const orphan = subagent("b", "a", { parent: "gone" });
    const [top] = treeOf(
      new Map([
        ["a", agent("a")],
        ["b", orphan],
      ]),
    );
    expect(top?.children).toStrictEqual([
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
});
