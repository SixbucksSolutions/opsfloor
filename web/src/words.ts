// How the page says things to a person, for every part of it. What only one part says is in the `words.ts` of its folder.
import type { Agent, AgentId, Status, WaitingFor } from "./api/types.ts";

/** What to call something now, and once the page has no news anymore. */
export type Words = readonly [now: string, old: string];

const needing: Readonly<Record<WaitingFor, Words>> = {
  permission: ["Needs permission", "Needed permission"],
  answer: ["Needs an answer", "Needed an answer"],
  other: ["Waiting", "Was waiting"],
};

/** What an agent at a prompt needs. `isOld` is for what was true when the page last had news. */
export function needWords(need: WaitingFor | null, isOld: boolean): string {
  const [now, old] = needing[need ?? "other"];
  return isOld ? old : now;
}

const order: readonly Status[] = [
  "waiting",
  "working",
  "idle",
  "unknown",
  "ended",
];

/**
 * How many agents do what, those that need a person first. One of `callers`, which `callersOf` gives, counts as waiting whatever it does, as its
 * row looks. A status that no agent has is left out.
 */
export function countsOf(
  agents: Iterable<Agent>,
  callers: ReadonlyMap<AgentId, unknown>,
): { readonly status: Status; readonly count: number }[] {
  const groups = Map.groupBy(agents, ({ id, status }) =>
    callers.has(id) ? "waiting" : status,
  );
  return order
    .map((status) => ({ status, count: groups.get(status)?.length ?? 0 }))
    .filter(({ count }) => count > 0);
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
 * of this page. So the page follows only what begins with one of these, and another lab's app needs its own one here. Those that an agent signs with
 * are in `docs/signing-a-card.md`.
 */
export function safeLink(url: string | null): string | undefined {
  return url !== null &&
    /^(?:claude:\/\/|codex:\/\/threads\/|https:\/\/)/u.test(url)
    ? url
    : undefined;
}

/** The names that a browser keeps on this computer, beside those that end in `.localhost`. */
const here: ReadonlySet<string> = new Set(["127.0.0.1", "localhost", "[::1]"]);

/**
 * The link that opens a card, or nothing. A board can be on this computer, as localswim's is, and has no `https:` then. `http:` to any other
 * computer is refused. The browser's own reading of the address decides, since `http://127.0.0.1@example.com` only begins like one of ours.
 */
export function cardLink(url: string | null): string | undefined {
  if (url === null || !url.startsWith("http://")) {
    return safeLink(url);
  }
  const host = URL.parse(url)?.hostname ?? "";
  return here.has(host) || host.endsWith(".localhost") ? url : undefined;
}

/** Where a link opens. A website gets a tab of its own, so that this page stays. An app opens beside the browser, and needs none. */
export function targetOf(link: string): "_blank" | undefined {
  return /^https?:/u.test(link) ? "_blank" : undefined;
}
