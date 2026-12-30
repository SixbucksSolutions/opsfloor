// The name of a model as Terry writes it: `Opus` for the latest one, and `Opus 5.5` for any other. It is read from the lab's own name for it, in the
// same way for every lab.
import type { Agent } from "../api/types.ts";
import { latestModels } from "./latest-models.ts";

interface Model {
  /** What all names of the lab begin with, such as `claude` or `gpt`. */
  readonly brand: string;
  readonly family: string;
  readonly version: string;
}

/** Without the size of the context at the end, as in `[1m]`. Any other word in brackets can be another model, so it stays. */
const withoutSize = (name: string): string =>
  name.toLowerCase().replace(/\[\d+[km]\]$/u, "");

const aFamily = "(?<family>[a-z]+)";
/** No part of it has three digits or begins with a 0, as those of a date can. */
const aVersion = String.raw`(?<version>[1-9]\d?(?:\.\d{1,2})*(?:-(?:0|[1-9]\d?))?)`;
const shapes = [`${aFamily}-${aVersion}`, `${aVersion}-${aFamily}`].map(
  (rest) => new RegExp(`^(?<brand>[a-z]+)-${rest}$`, "u"),
);

/**
 * The parts of a name such as `claude-opus-5-6` or `gpt-6.3-astra`, or nothing when it is not made of these three alone. A word more, as in
 * `gpt-6-astra-mini`, can be another model, so nobody guesses, and a date with dashes is as good as such a word. The date of a build in eight digits
 * and the size of the context are no other model.
 */
function partsOf(name: string): Model | undefined {
  const bare = withoutSize(name).replace(/-\d{8}$/u, "");
  const found = shapes
    .map((shape) => shape.exec(bare))
    .find((match) => match !== null);
  const parts: Readonly<Record<string, string | undefined>> =
    found?.groups ?? {};
  const { brand, family, version } = parts;
  return brand === undefined || family === undefined || version === undefined
    ? undefined
    : { brand, family, version: version.replace("-", ".") };
}

/** Whether a version came after another one. 5.10 came after 5.9, and 5.0 is the same as 5. */
function isNewer(version: string, other: string): boolean {
  const theirs = other.split(".").map(Number);
  const ours = version.split(".").map(Number);
  const length = Math.max(ours.length, theirs.length);
  const steps = Array.from(
    { length },
    (_, place) => (ours[place] ?? 0) - (theirs[place] ?? 0),
  );
  return (steps.find((step) => step !== 0) ?? 0) > 0;
}

const keyOf = (lab: string, family: string): string => `${lab} ${family}`;

const listed = [...latestModels].flatMap(([lab, names]) =>
  names.flatMap((name) => {
    const parts = partsOf(name);
    return parts === undefined ? [] : [{ lab, ...parts }];
  }),
);
const brands: ReadonlySet<string> = new Set(
  listed.map(({ lab, brand }) => keyOf(lab, brand)),
);

/** The newest version of each family that the page knows of. */
export type Newest = ReadonlyMap<string, string>;

/** Before the page has seen any agent. */
export const listedNewest: Newest = new Map(
  listed.map(({ lab, family, version }) => [keyOf(lab, family), version]),
);

/**
 * What the page knows after it has seen these agents too. When one of them is newer than the list, the list is old, and its version is not the latest
 * anymore. That stays so when the agent has left.
 */
export function newestWith(
  before: Newest,
  agents: Iterable<Pick<Agent, "lab" | "model">>,
): Newest {
  const newest = new Map(before);
  for (const { lab, model } of agents) {
    const parts = typeof model === "string" ? partsOf(model) : undefined;
    if (parts !== undefined && brands.has(keyOf(lab, parts.brand))) {
      const key = keyOf(lab, parts.family);
      const known = newest.get(key);
      if (known === undefined || isNewer(parts.version, known)) {
        newest.set(key, parts.version);
      }
    }
  }
  return newest;
}

const capital = (family: string): string =>
  family.charAt(0).toUpperCase() + family.slice(1);

/**
 * The short name of a model, or nothing when the page cannot tell its family and version, and has to show the lab's own name for it. A family alone,
 * as somebody can ask for a model, says no version, and leaving it out would say that it is the latest: that is `Opus ?`.
 */
export function shortName(
  lab: string,
  model: string,
  newest: Newest,
): string | undefined {
  const alone = withoutSize(model);
  if (listedNewest.has(keyOf(lab, alone))) {
    return `${capital(alone)} ?`;
  }
  const parts = partsOf(model);
  if (parts === undefined || !brands.has(keyOf(lab, parts.brand))) {
    return undefined;
  }
  const { family, version } = parts;
  const key = keyOf(lab, family);
  const isLatest =
    version === listedNewest.get(key) && version === newest.get(key);
  return isLatest ? capital(family) : `${capital(family)} ${version}`;
}
