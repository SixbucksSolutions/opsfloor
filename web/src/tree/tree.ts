// Puts each agent under the one that started it.
import type { Agent, AgentId } from "../api/types.ts";

/** An agent, and those that stand under it. */
export interface Branch {
  readonly agent: Agent;
  readonly children: readonly Branch[];
  /** Whether something started it that is not in the list. */
  readonly lacksParent: boolean;
}

type Agents = ReadonlyMap<AgentId, Agent>;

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
 * The agents as a tree, each exactly once and in the order of the map.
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
  const branches = (id?: AgentId): Branch[] =>
    (under.get(id) ?? []).map((agent) => ({
      agent,
      children: branches(agent.id),
      lacksParent: agent.parent !== null && !agents.has(agent.parent),
    }));
  return branches();
}
