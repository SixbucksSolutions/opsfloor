// Puts each agent under the one that started it, in an order that no news about an agent changes.
import type { Agent, AgentId } from "../api/types.ts";
import { type Piece, piecesOf } from "./pieces.ts";

/** An agent, and those that stand under it. */
export interface Branch {
  readonly agent: Agent;
  readonly children: readonly Branch[];
  /** Whether something started it that is not in the list. */
  readonly lacksParent: boolean;
  /** Its title and that of its card, each cut up so that what tells it from those beside it can stay in view. */
  readonly title: readonly Piece[];
  readonly cardTitle: readonly Piece[];
}

/** One line of the tree, from top to bottom. */
export interface Row {
  readonly branch: Branch;
  /** 1 at the top. */
  readonly level: number;
  /** Its place among those that stand beside it, from 1, and how many they are. */
  readonly place: number;
  readonly beside: number;
  /** What it stands under. */
  readonly above: Agent | undefined;
  /** Everybody under it when a person has folded it, and nobody otherwise. */
  readonly hidden: readonly AgentId[];
  readonly isFolded: boolean;
  /** Whether it is as high as a folded one, which in a narrow tree has a line more. News MUST NOT change that while the rows are held. */
  readonly isHigh: boolean;
}

type Agents = ReadonlyMap<AgentId, Agent>;

/** What is no text counts as none: it costs its own row, and MUST NOT cost the others theirs. */
function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

// It reads a number in a name as a number. The language is fixed, so that the order is the same in every browser.
const { compare } = new Intl.Collator("en", { numeric: true });

/** Compares two texts, and one that is empty comes last. */
function byText(one: string, other: string): number {
  return one === "" || other === ""
    ? Number(one === "") - Number(other === "")
    : compare(one, other);
}

/**
 * The order of those that stand beside each other: sessions before subagents, which come and go, and then by title. Nothing in it changes while an
 * agent works. The ID comes last, so that two with the same title never change places.
 */
function byName(one: Agent, other: Agent): number {
  return (
    Number(one.kind === "subagent") - Number(other.kind === "subagent") ||
    byText(text(one.title), text(other.title)) ||
    (one.id < other.id ? -1 : 1)
  );
}

/** At the top stand agents of every project, and those of one project stand together. */
function byProject(one: Agent, other: Agent): number {
  return byText(text(one.project), text(other.project)) || byName(one, other);
}

/** Where an agent can stand, the best place first. After the last one comes the top of the list. */
function places({ parent, session }: Agent, agents: Agents): AgentId[] {
  return [parent, session]
    .filter((id) => id !== null)
    .filter((id) => agents.has(id));
}

/** Every circle in which each one stands under the next. */
function circles(
  above: ReadonlyMap<AgentId, AgentId | undefined>,
): AgentId[][] {
  const found: AgentId[][] = [];
  const seen = new Set<AgentId>();
  for (const start of above.keys()) {
    const way: AgentId[] = [];
    let id: AgentId | undefined = start;
    while (id !== undefined && !seen.has(id)) {
      seen.add(id);
      way.push(id);
      id = above.get(id);
    }
    // It ended at one that was seen before. If that was on this way, the way from there on is a circle.
    const first = id === undefined ? -1 : way.indexOf(id);
    if (first !== -1) {
      found.push(way.slice(first));
    }
  }
  return found;
}

/**
 * The agents as a tree, each exactly once.
 *
 * Records can name each other as parents in a circle, and nobody in a circle would be under the top. So those in one take their next place:
 * first the sessions in it, since a session is right at the top, and only without one the subagents, which then stand under their session.
 */
export function treeOf(agents: Agents): readonly Branch[] {
  const left = new Map(
    [...agents].map(([id, agent]) => [id, places(agent, agents)]),
  );
  const above = new Map([...left].map(([id, [first]]) => [id, first]));
  let found = circles(above);
  while (found.length > 0) {
    for (const circle of found) {
      const sessions = circle.filter(
        (id) => agents.get(id)?.kind === "session",
      );
      for (const id of sessions.length > 0 ? sessions : circle) {
        left.get(id)?.shift();
        above.set(id, left.get(id)?.[0]);
      }
    }
    found = circles(above);
  }

  const under = Map.groupBy(agents.values(), ({ id }) => above.get(id));
  const branches = (id?: AgentId): Branch[] => {
    const beside = (under.get(id) ?? []).toSorted(
      id === undefined ? byProject : byName,
    );
    const titles = piecesOf(beside.map(({ title }) => text(title)));
    const cards = piecesOf(beside.map(({ ticket }) => text(ticket?.title)));
    return beside.map((agent, place) => ({
      agent,
      children: branches(agent.id),
      lacksParent:
        typeof agent.parent === "string" && !agents.has(agent.parent),
      title: titles[place] ?? [],
      cardTitle: cards[place] ?? [],
    }));
  };
  return branches();
}

/** Everybody under a branch, however deep. */
function everybodyIn({ children }: Branch): AgentId[] {
  return children.flatMap((child) => [child.agent.id, ...everybodyIn(child)]);
}

/** The lines that a person sees, when the branches of these agents are folded. */
export function rowsOf(
  branches: readonly Branch[],
  isFolded: (id: AgentId) => boolean,
  above?: Agent,
  level = 1,
): Row[] {
  return branches.flatMap((branch, place) => {
    const { agent, children } = branch;
    const folded = children.length > 0 && isFolded(agent.id);
    const row = {
      branch,
      level,
      place: place + 1,
      beside: branches.length,
      above,
      hidden: folded ? everybodyIn(branch) : [],
      isFolded: folded,
      isHigh: folded,
    };
    return folded
      ? [row]
      : [row, ...rowsOf(children, isFolded, agent, level + 1)];
  });
}

/** Every branch by the agent at its top, however deep it is. */
export function branchesById(
  branches: readonly Branch[],
): ReadonlyMap<AgentId, Branch> {
  const all = new Map<AgentId, Branch>();
  const add = (some: readonly Branch[]): void => {
    for (const branch of some) {
      all.set(branch.agent.id, branch);
      add(branch.children);
    }
  };
  add(branches);
  return all;
}

/**
 * Rows that are held where they are, with those who are in a folded branch by the newest list: somebody new in there can need a person at once. One
 * that has got another place counts where it was too, until its row comes, so that it is never missing.
 */
export function renewed(
  rows: readonly Row[],
  newest: ReadonlyMap<AgentId, Branch>,
  isFolded: (id: AgentId) => boolean,
): Row[] {
  return rows.map((row) => {
    const { id } = row.branch.agent;
    const branch = newest.get(id);
    const inside = branch === undefined ? [] : everybodyIn(branch);
    const folded = row.isFolded || (inside.length > 0 && isFolded(id));
    const known = row.hidden.filter((one) => newest.has(one));
    return {
      ...row,
      isFolded: folded,
      hidden: folded ? [...new Set([...known, ...inside])] : [],
    };
  });
}
