// What the light remembers from one piece of news to the next: the place of each call, and what a screen reader has heard.
import type { AgentId, Call, CallId, LightState } from "../api/types.ts";
import { type Floor, seesEverything } from "../floor.ts";
import { callWords, headings, summaryOf } from "./words.ts";

/**
 * Whether a call is still there. `over` is one that is gone. `unseen` is one that is gone from the news only because OpsFloor cannot see its
 * card or its agent anymore, so it may still wait.
 */
export type Presence = "here" | "over" | "unseen";

/** One entry of the list. It stays when its call is gone, so that the next one does not come under the pointer of somebody who clicks. */
export interface Place {
  readonly call: Call;
  readonly presence: Presence;
}

export interface Memory {
  readonly places: readonly Place[];
  /** What a screen reader says now, and a number that is another one each time that it has to say something. */
  readonly said: { readonly text: string; readonly turn: number };
  /** How often somebody has called who did not before. */
  readonly arrivals: number;
  /** Each call that a screen reader has heard of. */
  readonly heard: ReadonlySet<string>;
  readonly state: LightState;
  readonly seesAll: boolean;
}

export const nothingYet: Memory = {
  places: [],
  said: { text: "", turn: 0 },
  arrivals: 0,
  heard: new Set(),
  state: "unknown",
  seesAll: false,
};

/** A card that calls twice has the same ID both times, and another moment. */
const keyOf = ({ id, began_at: began }: Call): string => `${id} ${began}`;

function presenceOf(call: Call, { agents, light }: Floor): Presence {
  const caller: AgentId | null = call.agent;
  const isUnseen =
    call.card === null
      ? caller !== null && agents.get(caller)?.status === "unknown"
      : light.gaps.some(({ watched }) => watched === "cards");
  return isUnseen ? "unseen" : "over";
}

/** The entries after some news: each where it was, and a new one last. When nobody needs anybody, none is left to be moved, and all go. */
function placesAfter(before: readonly Place[], floor: Floor): Place[] {
  const { calls, state } = floor.light;
  if (state === "calm" && calls.size === 0) {
    return [];
  }
  const known = new Set<CallId>(before.map(({ call }) => call.id));
  return [
    ...before.map(({ call: old }): Place => {
      const call = calls.get(old.id);
      return call === undefined
        ? { call: old, presence: presenceOf(old, floor) }
        : { call, presence: "here" };
    }),
    ...[...calls.values()]
      .filter(({ id }) => !known.has(id))
      .map((call): Place => ({ call, presence: "here" })),
  ];
}

/** What it remembers after some news. `state` is what the light shows, which is not known on a page that has lost OpsFloor. */
export function after(
  before: Memory,
  floor: Floor,
  state: LightState,
  isOld: boolean,
): Memory {
  const seesAll = seesEverything(floor.light);
  const calls = [...floor.light.calls.values()];
  const here = new Set(
    before.places
      .filter(({ presence }) => presence === "here")
      .map(({ call }) => call.id),
  );
  const fresh = calls.filter(
    (call) => !here.has(call.id) && !before.heard.has(keyOf(call)),
  );
  const isOtherwise = state !== before.state || seesAll !== before.seesAll;
  const summary = summaryOf(state, calls.length, seesAll, isOld);
  const text =
    fresh.length > 0
      ? `${callWords(fresh, floor.agents)} ${summary}`
      : `${headings[state]}. ${summary}`;
  return {
    places: placesAfter(before.places, floor),
    said:
      fresh.length > 0 || isOtherwise
        ? { text, turn: before.said.turn + 1 }
        : before.said,
    arrivals: before.arrivals + (fresh.length > 0 ? 1 : 0),
    heard:
      calls.length > 0
        ? new Set([...before.heard, ...calls.map((call) => keyOf(call))])
        : before.heard,
    state,
    seesAll,
  };
}

/** Without the entries whose calls are over, for a moment in which nobody is about to click. */
export function tidied(memory: Memory): Memory {
  return {
    ...memory,
    places: memory.places.filter(({ presence }) => presence !== "over"),
  };
}
