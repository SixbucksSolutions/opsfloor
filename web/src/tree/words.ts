// What only the tree says.
import type { Agent, Status } from "../api/types.ts";
import { needWords, type Words } from "../words.ts";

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
