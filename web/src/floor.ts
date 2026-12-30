// What the page knows of the floor, and how one event changes it.
import type { Agent, AgentId, Event, Site, SiteId } from "./api/types.ts";

/**
 * Both maps are in the order of the page. An entry keeps its place for as long as it is there, whatever changes about it, and a new one comes
 * last. So no row moves because of news about another one.
 */
export interface Floor {
  readonly agents: ReadonlyMap<AgentId, Agent>;
  readonly sites: ReadonlyMap<SiteId, Site>;
}

export const emptyFloor: Floor = { agents: new Map(), sites: new Map() };

/** What a snapshot has, with the known ones where they were. The others follow in an order that is the same after each reload. */
function placed<Entry extends { readonly id: string }>(
  known: ReadonlyMap<string, Entry>,
  entries: readonly Entry[],
  words: (entry: Entry) => readonly string[],
): ReadonlyMap<string, Entry> {
  const left = new Map(entries.map((entry) => [entry.id, entry]));
  const all = new Map<string, Entry>();
  for (const id of known.keys()) {
    const entry = left.get(id);
    if (entry !== undefined) {
      all.set(id, entry);
      left.delete(id);
    }
  }
  const key = (entry: Entry): string =>
    [...words(entry), entry.id].join("\u{0}");
  for (const entry of [...left.values()].toSorted((one, other) =>
    key(one).localeCompare(key(other)),
  )) {
    all.set(entry.id, entry);
  }
  return all;
}

/** The floor after an event. The one from before stays as it was. */
export function after(floor: Floor, event: Event): Floor {
  switch (event.type) {
    case "snapshot": {
      return {
        agents: placed(floor.agents, event.agents, ({ project, title }) => [
          project ?? "",
          title ?? "",
        ]),
        sites: placed(floor.sites, event.sites, ({ name }) => [name]),
      };
    }
    case "agent": {
      const { agent } = event;
      return { ...floor, agents: new Map(floor.agents).set(agent.id, agent) };
    }
    case "agent_left": {
      const agents = new Map(floor.agents);
      agents.delete(event.id);
      return { ...floor, agents };
    }
    case "site": {
      const { site } = event;
      return { ...floor, sites: new Map(floor.sites).set(site.id, site) };
    }
    case "heartbeat": {
      break;
    }
  }
  return floor;
}
