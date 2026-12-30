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
  Speed,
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

/**
 * Whether OpsFloor sees everybody. If not, somebody may call whom it does not know, and the page MUST say so. An agent in `prompts_unseen` is seen,
 * and only a prompt of it would not be. It does not count here, since it does not change the light, and the light names it all the same.
 */
export function seesEverything({
  gaps,
  unclear,
}: Pick<PageLight, "gaps" | "unclear">): boolean {
  return gaps.length === 0 && unclear.length === 0;
}

/**
 * In the maps, that of the calls too, an entry keeps its place for as long as it is there, whatever changes about it, and a new one comes last. So a
 * part that shows them in this order moves nothing because of news. The tree MAY put its rows into an order of its own.
 */
export interface Floor {
  readonly agents: ReadonlyMap<AgentId, Agent>;
  readonly sites: ReadonlyMap<SiteId, Site>;
  readonly light: PageLight;
  /** The light letter by letter as OpsFloor said it, from which `after` makes `light`. No part of the page shows this one. */
  readonly said: PageLight;
  /** Whether somebody can make OpsFloor's news stop on purpose. */
  readonly drill: boolean;
}

const unlit: PageLight = {
  state: "unknown",
  calls: new Map(),
  gaps: [],
  unclear: [],
  prompts_unseen: [],
};

/** What the page has before the first news. Nobody knows yet whether anybody calls, so the light is not calm. */
export const emptyFloor: Floor = {
  agents: new Map(),
  sites: new Map(),
  light: unlit,
  said: unlit,
  drill: false,
};

/**
 * The entries by what a person reads, so that their order is the same after each reload. What is no text counts as none: it costs its own row, and
 * MUST NOT cost the others theirs.
 */
function sorted<Entry extends { readonly id: string }>(
  entries: readonly Entry[],
  words: (entry: Entry) => readonly unknown[],
): readonly Entry[] {
  const key = (entry: Entry): string =>
    [...words(entry), entry.id]
      .map((word) => (typeof word === "string" ? word : ""))
      .join("\u{0}");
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
const speeds: readonly Speed[] = ["standard", "fast", "ultrafast"];
const needs: readonly WaitingFor[] = ["permission", "answer", "other"];
const lights: readonly LightState[] = ["on", "calm", "unknown"];
const watchable: readonly Watched[] = ["agents", "cards"];

/** Somebody who waits for something new still waits. */
function understoodNeed(need: WaitingFor | null): WaitingFor | null {
  return need === null ? null : (needs.find((one) => one === need) ?? "other");
}

/**
 * An agent in words that this page knows. A page that stays open while OpsFloor is updated can get new ones, and a new status is unknown to it.
 * So is a new speed, which has no word at all then.
 */
function understood(agent: Agent): Agent {
  return {
    ...agent,
    speed: speeds.find((one) => one === agent.speed) ?? null,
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
    prompts_unseen: [...new Set(light.prompts_unseen)],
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

/**
 * The light with the agents that only this page cannot tell about. OpsFloor sees everything then, and an agent is unknown here all the same, since
 * a newer OpsFloor gave it a status that this page has no word for. It may wait, so the light is not calm.
 */
function lightFor({ agents, said }: Pick<Floor, "agents" | "said">): PageLight {
  const unclear = seesEverything(said)
    ? [...agents.values()].filter(({ status }) => status === "unknown")
    : [];
  return unclear.length === 0
    ? said
    : {
        ...said,
        state: said.state === "on" ? "on" : "unknown",
        unclear: unclear.map(({ id }) => id),
        // Each agent is named once.
        prompts_unseen: said.prompts_unseen.filter(
          (id) => agents.get(id)?.status !== "unknown",
        ),
      };
}

/** The floor after an event. The one from before stays as it was. */
export function after(floor: Floor, event: Event): Floor {
  const next = changed(floor, event);
  return next === floor ? floor : { ...next, light: lightFor(next) };
}

/** The floor after an event, with the light from before it. */
function changed(floor: Floor, event: Event): Floor {
  switch (event.type) {
    case "snapshot": {
      return {
        ...floor,
        agents: placed(
          floor.agents,
          sorted(
            event.agents.map((agent) => understood(agent)),
            ({ project, title }) => [project, title],
          ),
        ),
        sites: placed(
          floor.sites,
          sorted(event.sites, ({ name }) => [name]),
        ),
        said: understoodLight(floor.said, event.light),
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
      return { ...floor, said: understoodLight(floor.said, event.light) };
    }
    case "heartbeat": {
      break;
    }
  }
  return floor;
}
