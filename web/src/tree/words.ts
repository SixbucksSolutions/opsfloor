// What only the tree says.
import type { Agent, Status } from "../api/types.ts";
import { needWords, timeWords, type Words } from "../words.ts";

const doing: Readonly<Record<Exclude<Status, "waiting">, Words>> = {
  working: ["Working", "Was working"],
  idle: ["Idle", "Was idle"],
  ended: ["Ended", "Ended"],
  unknown: ["Unknown", "Unknown"],
};

/** What an agent does. `isOld` is for what was true when the page last had news. */
export function statusWords(
  { status, waiting_for: need }: Pick<Agent, "status" | "waiting_for">,
  isOld: boolean,
): string {
  if (status === "waiting") {
    return needWords(need, isOld);
  }
  const [now, old] = doing[status];
  return isOld ? old : now;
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

/** How many commands run under an agent, or nothing when none does or nobody knows. */
export function commandWords(
  commands: number | null,
  isOld: boolean,
): string | undefined {
  const count = commands ?? 0;
  return count > 0
    ? `${isOld ? "Ran" : "Runs"} ${count} ${count === 1 ? "command" : "commands"}`
    : undefined;
}

/** What a folded branch has in it: how many, and how many of those need a person, or else are not known, or else work. */
export function foldedWords(
  {
    all,
    calling,
    unknown,
    working,
  }: {
    readonly all: number;
    readonly calling: number;
    readonly unknown: number;
    readonly working: number;
  },
  isOld: boolean,
): string {
  if (calling > 0) {
    const need = calling === 1 ? "needs" : "need";
    const who =
      calling === all ? `${all} folded` : `${calling} of ${all} folded`;
    return `${who} ${isOld ? "needed" : need} you`;
  }
  if (unknown > 0) {
    return `${all} folded, ${unknown} unknown`;
  }
  return working > 0 && !isOld
    ? `${all} folded, ${working} working`
    : `${all} folded`;
}

/** Some words and a moment behind them, such as `Since 3:04pm`. A moment that cannot be read is left out, and what is said without it is `alone`. */
export function momentWords(
  before: string,
  moment: string | null,
  today: string,
  alone?: string,
): string | undefined {
  return moment === null || Number.isNaN(Date.parse(moment))
    ? alone
    : `${before} ${timeWords(moment, today)}`;
}
