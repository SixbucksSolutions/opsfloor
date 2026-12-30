// What the light remembers from one piece of news to the next: the place of each call, and what a screen reader has heard.
import type { Call, CallId, LightState } from "../api/types.ts";
import { type Floor, seesEverything } from "../floor.ts";
import { firstMissedWords, missedIn } from "./missed.ts";
import { callWords, headings, summaryOf } from "./words.ts";

/**
 * Whether a call is still there. `over` is one that is gone. `unseen` is one that is gone from the news only because OpsFloor cannot see its
 * card or its agent anymore, so it may still wait.
 */
export type Presence = "here" | "over" | "unseen";

/** What a call has ever rested on, since OpsFloor has to see all of it to know that the call is over. */
interface Grounds {
  readonly card: boolean;
  /** An agent at a prompt. */
  readonly prompt: boolean;
  /** What a person calls the machine of that agent, if the page knew it. */
  readonly machine: string | undefined;
}

/** One entry of the list. It stays when its call is gone, so that the next one does not come under the pointer of somebody who clicks. */
export interface Place {
  readonly call: Call;
  readonly presence: Presence;
  readonly grounds: Grounds;
}

export interface Memory {
  readonly places: readonly Place[];
  /** What a screen reader says now, and a number that is another one each time that it has to say something. */
  readonly said: { readonly text: string; readonly turn: number };
  /** How often somebody has called who did not before. */
  readonly arrivals: number;
  /** Each call that a screen reader has heard of. */
  readonly heard: ReadonlySet<string>;
  /** Whether a screen reader has heard of a chat whose prompts nobody would notice. Such chats come and go with each turn, so it hears of them once. */
  readonly hasHeardOfMissed: boolean;
  readonly state: LightState;
  readonly seesAll: boolean;
}

export const nothingYet: Memory = {
  places: [],
  said: { text: "", turn: 0 },
  arrivals: 0,
  heard: new Set(),
  hasHeardOfMissed: false,
  state: "unknown",
  seesAll: false,
};

/** A card that calls twice has the same ID both times, and another moment. */
const keyOf = ({ id, began_at: began }: Call): string => `${id} ${began}`;

/** What a call rests on now, and what it rested on before. */
function groundsOf(
  call: Call,
  { agents, sites }: Floor,
  before?: Grounds,
): Grounds {
  const caller = call.agent === null ? undefined : agents.get(call.agent);
  const site = caller === undefined ? undefined : sites.get(caller.site);
  return {
    card: call.card !== null || (before?.card ?? false),
    prompt:
      call.card === null ||
      call.waiting_for !== null ||
      caller?.status === "waiting" ||
      (before?.prompt ?? false),
    machine: site?.name ?? before?.machine,
  };
}

/**
 * Whether a call that is gone is over. It is not known when anything is silent that it ever rested on, whichever of the two went first. What is
 * known to be over stays over, whatever falls silent later.
 */
function presenceOf(
  { call: { agent }, grounds, presence }: Place,
  { agents, light }: Floor,
): Presence {
  if (presence === "over") {
    return "over";
  }
  const { card, prompt, machine } = grounds;
  const status = agent === null ? undefined : agents.get(agent)?.status;
  // What an agent does now says that it is past its prompt, whatever else on its machine is silent.
  const isPast =
    status !== undefined && status !== "unknown" && status !== "waiting";
  const isPrompt = prompt && !isPast;
  const isUnseen =
    (isPrompt && status === "unknown") ||
    light.gaps.some(({ watched, name }) => {
      if (watched === "cards") {
        return card;
      }
      if (watched === "other") {
        return card || isPrompt;
      }
      // Another machine that is silent says nothing about this one.
      const isElsewhere =
        name !== null && machine !== undefined && name !== machine;
      return isPrompt && !isElsewhere;
    });
  return isUnseen ? "unseen" : "over";
}

/** The entries after some news: each where it was, and a new one last. */
function placesAfter(before: readonly Place[], floor: Floor): Place[] {
  const { calls } = floor.light;
  const known = new Set<CallId>(before.map(({ call }) => call.id));
  return [
    ...before.map((place): Place => {
      const call = calls.get(place.call.id);
      if (call === undefined) {
        return { ...place, presence: presenceOf(place, floor) };
      }
      // One that was over calls anew.
      const last = place.presence === "over" ? undefined : place.grounds;
      return { call, presence: "here", grounds: groundsOf(call, floor, last) };
    }),
    ...[...calls.values()]
      .filter(({ id }) => !known.has(id))
      .map((call): Place => ({
        call,
        presence: "here",
        grounds: groundsOf(call, floor),
      })),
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
  // What it could not notice when the last news came says nothing about now.
  const missed = isOld ? [] : missedIn(floor);
  const misses = missed.length > 0;
  const isFirstMissed = misses && !before.hasHeardOfMissed;
  const summary = summaryOf(state, calls.length, seesAll, isOld, misses);
  const isNews = fresh.length > 0 || isOtherwise;
  const news =
    fresh.length > 0
      ? `${callWords(fresh, floor.agents)} ${summary}`
      : `${headings[state]}. ${summary}`;
  const text = [
    ...(isNews ? [news] : []),
    ...(isFirstMissed ? [firstMissedWords(missed)] : []),
  ].join(" ");
  return {
    places: placesAfter(before.places, floor),
    said:
      isNews || isFirstMissed
        ? { text, turn: before.said.turn + 1 }
        : before.said,
    arrivals: before.arrivals + (fresh.length > 0 ? 1 : 0),
    heard:
      calls.length > 0
        ? new Set([...before.heard, ...calls.map((call) => keyOf(call))])
        : before.heard,
    hasHeardOfMissed: before.hasHeardOfMissed || misses,
    state,
    seesAll,
  };
}

/** Without the entries whose calls are over. The first ones stay as they are, for a pointer that rests on the last of them. */
export function tidied(memory: Memory, kept = 0): Memory {
  const places = memory.places.filter(
    ({ presence }, place) => place < kept || presence !== "over",
  );
  return places.length === memory.places.length
    ? memory
    : { ...memory, places };
}
