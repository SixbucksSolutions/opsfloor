// How the page says things to a person.
import type { Agent, Status, WaitingFor } from "./api/types.ts";

/** What to call a status now, and once the page has no news anymore. */
type Words = readonly [now: string, old: string];

const doing: Readonly<Record<Exclude<Status, "waiting">, Words>> = {
  working: ["Working", "Was working"],
  idle: ["Idle", "Was idle"],
  ended: ["Ended", "Ended"],
  unknown: ["Unknown", "Unknown"],
};

const needing: Readonly<Record<WaitingFor, Words>> = {
  permission: ["Needs permission", "Needed permission"],
  answer: ["Needs an answer", "Needed an answer"],
  other: ["Waiting", "Was waiting"],
};

/** What an agent does. `isOld` is for what was true when the page last had news. */
export function statusWords(
  { status, waiting_for: need }: Pick<Agent, "status" | "waiting_for">,
  isOld: boolean,
): string {
  const [now, old] =
    status === "waiting" ? needing[need ?? "other"] : doing[status];
  return isOld ? old : now;
}

const order: readonly Status[] = [
  "waiting",
  "working",
  "idle",
  "unknown",
  "ended",
];

/** How many agents do what, those that wait first. A status that no agent has is left out. */
export function countsOf(
  agents: Iterable<Agent>,
): { readonly status: Status; readonly count: number }[] {
  const groups = Map.groupBy(agents, ({ status }) => status);
  return order
    .map((status) => ({ status, count: groups.get(status)?.length ?? 0 }))
    .filter(({ count }) => count > 0);
}

/** A newer OpsFloor could leave out a model or an effort. That is the same as one that is not known. */
export function modelWords({
  model,
  effort,
}: Pick<Agent, "effort" | "model">): string {
  const hasEffort = typeof effort === "string";
  if (typeof model !== "string") {
    return hasEffort ? `Model not known, effort ${effort}` : "Model not known";
  }
  return hasEffort ? `${model}/${effort}` : model;
}

function two(value: number): string {
  return String(value).padStart(2, "0");
}

/** The day, as YYYY-MM-DD in the time zone of this computer. */
export function dayOf(date: Date): string {
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** A moment, as `3:04pm` in the time zone of this computer. One of another day than `today` has its day in front. */
export function timeWords(moment: Date | string, today: string): string {
  const date = new Date(moment);
  const hours = date.getHours();
  const time = `${hours % 12 || 12}:${two(date.getMinutes())}${hours < 12 ? "am" : "pm"}`;
  const day = dayOf(date);
  return day === today ? time : `${day} ${time}`;
}

/**
 * The link that opens an agent in its own app, or nothing. The text comes from an agent's records, and `javascript:` in it would run as a part
 * of this page. So the page follows only what begins with one of these, and another lab's app needs its own one here.
 */
export function safeLink(url: string | null): string | undefined {
  return url !== null && /^(?:claude|https):\/\//u.test(url) ? url : undefined;
}
