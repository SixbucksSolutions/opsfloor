// What the page knows of the floor, and how one event changes it.
import type {
  Agent,
  AgentId,
  Call,
  CallId,
  Event,
  Gap,
  Light,
  LightState,
  Site,
  SiteId,
  Status,
  WaitingFor,
  Watched,
} from "./api/types.ts";

/** Something that OpsFloor cannot see. A newer OpsFloor can watch what this page has no word for, and that is `other`. */
export interface PageGap extends Omit<Gap, "watched"> {
  readonly watched: Watched | "other";
}

/** The light as the news has it. What the page shows of it is for `lightStateOf` in `live.svelte.ts` to say. */
export interface PageLight extends Omit<Light, "calls" | "gaps"> {
  readonly calls: ReadonlyMap<CallId, Call>;
  readonly gaps: readonly PageGap[];
}

/** Whether OpsFloor sees everybody. If not, somebody may call whom it does not know, and the page MUST say so. */
export function seesEverything({
  gaps,
  unclear,
}: Pick<PageLight, "gaps" | "unclear">): boolean {
  return gaps.length === 0 && unclear.length === 0;
}

/**
 * The maps, that of the calls too, are in the order of the page. An entry keeps its place for as long as it is there, whatever changes about it,
 * and a new one comes last. So nothing changes places because of news about another one.
 */
export interface Floor {
  readonly agents: ReadonlyMap<AgentId, Agent>;
  readonly sites: ReadonlyMap<SiteId, Site>;
  readonly light: PageLight;
  /** Whether somebody can make OpsFloor's news stop on purpose. */
  readonly drill: boolean;
}

/** What the page has before the first news. Nobody knows yet whether anybody calls, so the light is not calm. */
export const emptyFloor: Floor = {
  agents: new Map(),
  sites: new Map(),
  light: { state: "unknown", calls: new Map(), gaps: [], unclear: [] },
  drill: false,
};

/** The entries by what a person reads, so that their order is the same after each reload. */
function sorted<Entry extends { readonly id: string }>(
  entries: readonly Entry[],
  words: (entry: Entry) => readonly string[],
): readonly Entry[] {
  const key = (entry: Entry): string =>
    [...words(entry), entry.id].join("\u{0}");
  return entries.toSorted((one, other) => key(one).localeCompare(key(other)));
}

/** What the news has, with the known ones where they were. The others follow in the order that they came in. */
function placed<Entry extends { readonly id: string }>(
  known: ReadonlyMap<string, Entry>,
  entries: readonly Entry[],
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
  for (const [id, entry] of left) {
    all.set(id, entry);
  }
  return all;
}

const statuses: readonly Status[] = [
  "working",
  "waiting",
  "idle",
  "ended",
  "unknown",
];
const needs: readonly WaitingFor[] = ["permission", "answer", "other"];
const lights: readonly LightState[] = ["on", "calm", "unknown"];
const watchable: readonly Watched[] = ["agents", "cards"];

/** Somebody who waits for something new still waits. */
function understoodNeed(need: WaitingFor | null): WaitingFor | null {
  return need === null ? null : (needs.find((one) => one === need) ?? "other");
}

/**
 * An agent in words that this page knows. A page that stays open while OpsFloor is updated can get new ones, and a new status is unknown to it.
 */
function understood(agent: Agent): Agent {
  return {
    ...agent,
    status: statuses.find((one) => one === agent.status) ?? "unknown",
    waiting_for: understoodNeed(agent.waiting_for),
  };
}

/** The light in words that this page knows, with the calls that were there before where they were. */
function understoodLight(before: PageLight, light: Light): PageLight {
  return {
    state: lights.find((one) => one === light.state) ?? "unknown",
    // OpsFloor sends the one that has waited longest first.
    calls: placed(
      before.calls,
      light.calls.map((call) => ({
        ...call,
        waiting_for: understoodNeed(call.waiting_for),
      })),
    ),
    gaps: light.gaps.map((gap) => ({
      ...gap,
      watched: watchable.find((one) => one === gap.watched) ?? "other",
    })),
    // An ID that is there twice would be drawn twice, and Svelte refuses that.
    unclear: [...new Set(light.unclear)],
  };
}

/**
 * Every agent that needs a person, each with its calls. An agent that is idle needs one too when its card calls. One that waits is here before
 * a call names it, since the news about it comes before that of the light.
 */
export function callersOf({
  agents,
  light,
}: Pick<Floor, "agents" | "light">): ReadonlyMap<AgentId, readonly Call[]> {
  const callers = new Map<AgentId, readonly Call[]>();
  for (const { id, status } of agents.values()) {
    if (status === "waiting") {
      callers.set(id, []);
    }
  }
  for (const call of light.calls.values()) {
    if (call.agent !== null) {
      callers.set(call.agent, [...(callers.get(call.agent) ?? []), call]);
    }
  }
  return callers;
}

/** The floor after an event. The one from before stays as it was. */
export function after(floor: Floor, event: Event): Floor {
  switch (event.type) {
    case "snapshot": {
      return {
        agents: placed(
          floor.agents,
          sorted(
            event.agents.map((agent) => understood(agent)),
            ({ project, title }) => [project ?? "", title ?? ""],
          ),
        ),
        sites: placed(
          floor.sites,
          sorted(event.sites, ({ name }) => [name]),
        ),
        light: understoodLight(floor.light, event.light),
        drill: event.drill,
      };
    }
    case "agent": {
      const agent = understood(event.agent);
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
    case "light": {
      return { ...floor, light: understoodLight(floor.light, event.light) };
    }
    case "heartbeat": {
      break;
    }
  }
  return floor;
}
