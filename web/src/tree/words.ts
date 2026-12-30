// What only the tree says.
import type { Agent, Status } from "../api/types.ts";
import { speedWords } from "../speed/speeds.ts";
import { needWords, timeWords, type Words } from "../words.ts";
import { type Newest, shortName } from "./models.ts";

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

/** A newer OpsFloor could leave out a model or an effort, and a lab could write an empty one. That is the same as one that is not known. */
const known = (text: string | null | undefined): string | undefined =>
  typeof text === "string" && text.trim() !== "" ? text : undefined;

export interface ModelWords {
  /** What the row says, such as `Opus/high`. */
  readonly said: string;
  /** How sure that is: a short name of ours, the lab's own name for want of one, or no model at all. */
  readonly form: "short" | "lab" | "missing";
  /** All that is known: the lab's own name, the effort and the speed. It is the tooltip, since the eye can lack each of them. */
  readonly whole: string;
  /** The lab's own name where the row has a short one, and otherwise empty. A screen reader gets it after what the row says, and hears nothing twice. */
  readonly own: string;
}

/** Which model an agent is, and how it runs. */
export function modelWords(
  {
    lab,
    model: anyModel,
    effort: anyEffort,
    speed,
  }: Pick<Agent, "effort" | "lab" | "model" | "speed">,
  newest: Newest,
): ModelWords {
  const model = known(anyModel);
  const effort = known(anyEffort);
  if (model === undefined) {
    const said =
      effort === undefined
        ? "Model not known"
        : `Model not known, effort ${effort}`;
    const whole = `${said}, ${speedWords(speed)}`;
    return { said, form: "missing", whole, own: "" };
  }
  const behind = effort === undefined ? "" : `/${effort}`;
  const short = shortName(lab, model, newest);
  return {
    said: `${short ?? model}${behind}`,
    form: short === undefined ? "lab" : "short",
    whole: `${model}${behind}, ${speedWords(speed)}`,
    own: short === undefined ? "" : model,
  };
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
