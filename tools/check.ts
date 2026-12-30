// Runs every check of the repository: `npm run check`. It MUST pass before every push, and GitHub runs the same.
//
//     npm run check                      Every check
//     npm run check -- rust web-lint     Those with this name, or whose name begins with this word
//     npm run check -- --list            Their names
//
// On a person's computer it first puts every file into the team's format. With CI set in the environment it changes nothing,
// and a wrong format fails.
//
// Why TypeScript that Node runs by itself: it needs no build, so the hook works when the Rust code does not compile. It is not
// Python, since Terry's order of languages has that below TypeScript (AGENTS.md).
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { type Answer, type Check, checks } from "./checks.ts";
import { everyFile, type File } from "./files.ts";
import { type Formatter, formatText, formatters } from "./format.ts";
import { allTools, install } from "./install.ts";
import { each, nodeNotice, root } from "./run.ts";

interface Verdict {
  readonly name: string;
  /** `Skipped` has nothing to look at. `Not run` could not run on this computer, so nobody knows what it would have said. */
  readonly verdict: "Failed" | "Not run" | "Passed" | "Skipped";
}

function seconds(since: number): string {
  return `${((performance.now() - since) / 1000).toFixed(1)} s`;
}

/** What an answer comes to. Only a person's computer may lack what a check needs. */
export function verdictOf(
  { status, skipped }: Answer,
  onGitHub: boolean,
): Verdict["verdict"] {
  if (status === 0) {
    return "Passed";
  }
  return skipped !== undefined && !onGitHub ? "Not run" : "Failed";
}

/** Runs one check and prints its line, with what it said when it failed. */
async function report(
  name: string,
  work: () => Promise<Answer>,
): Promise<Verdict> {
  const start = performance.now();
  const answer = await work().catch((error: unknown) => ({
    status: 1,
    output: `The check itself broke: ${error instanceof Error ? (error.stack ?? error.message) : String(error)}\n`,
  }));
  const verdict = verdictOf(answer, isCi(process.env["CI"]));
  // One call, so that the lines of two checks that end together do not mix.
  const said =
    verdict === "Passed"
      ? ""
      : `${answer.output.trimEnd() || "It said nothing."}\n\n`;
  process.stdout.write(
    `${verdict.padEnd(8)} ${name.padEnd(16)} ${seconds(start).padStart(7)}\n${said}`,
  );
  return { name, verdict };
}

function skip(name: string): Verdict {
  process.stdout.write(
    `Skipped  ${name.padEnd(16)} No file of its kind is in the repository\n`,
  );
  return { name, verdict: "Skipped" };
}

/** One formatter over all of its files. `write` is false on GitHub, where a wrong format is a failure. */
async function format(
  formatter: Formatter,
  files: readonly string[],
  write: boolean,
): Promise<Answer> {
  const lines = await each(files, async (name) => {
    const file = path.join(root, name);
    const text = readFileSync(file);
    try {
      const formatted = await formatText(formatter, name, text);
      if (formatted.equals(text)) {
        return "";
      }
      if (write) {
        writeFileSync(file, formatted);
        process.stdout.write(`Formatted: ${name}\n`);
        return "";
      }
      return `${name} is not in the team's format. The hook or \`npm run check\` on your computer sets it.\n`;
    } catch (error) {
      return `${name}: ${error instanceof Error ? error.message : String(error)}\n`;
    }
  });
  const output = lines.join("");
  return { status: output === "" ? 0 : 1, output };
}

function named(
  files: readonly File[],
  { languages }: Pick<Check, "languages">,
): string[] {
  return files
    .filter(
      ({ language }) =>
        languages === undefined || languages.some((one) => one === language),
    )
    .map(({ name }) => name);
}

/** The checks with these names. A word stands for each check whose name begins with it: `rust` for all of Rust's. */
export function selected(
  all: readonly string[],
  words: readonly string[],
): Set<string> {
  const unknown = words.filter(
    (word) => !all.some((name) => isMeant(name, word)),
  );
  if (unknown.length > 0) {
    throw new RangeError(
      `No check has this name: ${unknown.join(", ")}. The names are: ${all.join(", ")}`,
    );
  }
  const chosen = new Set(
    words.length === 0
      ? all
      : all.filter((name) => words.some((word) => isMeant(name, word))),
  );
  // The program has the page inside, and its tests look at it.
  if (chosen.has("rust-test")) {
    chosen.add("web-build");
  }
  return chosen;
}

function isMeant(name: string, word: string): boolean {
  return name === word || name.startsWith(`${word}-`);
}

/** Whether this runs on GitHub, or for somebody who asks for the same. */
export function isCi(value: string | undefined): boolean {
  return (
    value !== undefined && !["", "0", "false"].includes(value.toLowerCase())
  );
}

/** Runs the checks of one lane, one after another. */
async function runLane(
  lane: readonly Check[],
  files: readonly File[],
): Promise<Verdict[]> {
  const done: Verdict[] = [];
  for (const check of lane) {
    const own = named(files, check);
    done.push(
      own.length === 0
        ? skip(check.name)
        : await report(check.name, async () => check.run(own)),
    );
  }
  return done;
}

async function runAll(chosen: ReadonlySet<string>): Promise<Verdict[]> {
  const files = await everyFile();
  const write = !isCi(process.env["CI"]);
  const formats = formatters.map((formatter) => ({
    name: formatter.check,
    what: "",
    languages: formatter.languages,
    run: async (own: readonly string[]): Promise<Answer> =>
      format(formatter, own, write),
  }));
  const isChosen = ({ name }: Check): boolean => chosen.has(name);
  const start = async (some: readonly Check[]): Promise<Verdict[]> => {
    const lanes = Map.groupBy(
      some.filter((check) => isChosen(check)),
      ({ lane, name }) => lane ?? name,
    );
    const done = await Promise.all(
      [...lanes.values()].map(async (lane) => runLane(lane, files)),
    );
    return done.flat();
  };
  const { first = [], others = [] } = Object.groupBy(checks, ({ isFirst }) =>
    isFirst === true ? "first" : "others",
  );
  if (write) {
    // Nothing reads a file while a formatter writes it.
    return [
      ...(await start(formats)),
      ...(await start(first)),
      ...(await start(others)),
    ];
  }
  return [...(await start(first)), ...(await start([...formats, ...others]))];
}

const descriptions: readonly (readonly [string, string])[] = [
  ...formatters.map(
    ({ check, languages }) =>
      [check, `The format of ${languages.join(", ")}`] as const,
  ),
  ...checks.map(({ name, what }) => [name, what] as const),
];

async function main(words: readonly string[]): Promise<number> {
  if (words.includes("--list")) {
    for (const [name, what] of descriptions) {
      console.log(`${name.padEnd(16)} ${what}`);
    }
    return 0;
  }
  const start = performance.now();
  const chosen = selected(
    descriptions.map(([name]) => name),
    words,
  );
  const notice = nodeNotice();
  if (notice !== undefined) {
    console.log(notice);
  }
  const installed = await install(allTools);
  if (installed.length > 0) {
    console.log(
      `Installed ${installed.toSorted().join(", ")} (${seconds(start)})`,
    );
  }
  const verdicts = await runAll(chosen);
  const having = (wanted: Verdict["verdict"]): string[] =>
    verdicts
      .filter(({ verdict }) => verdict === wanted)
      .map(({ name }) => name);
  const failed = having("Failed");
  const notRun = having("Not run");
  const ran = failed.length + having("Passed").length;
  const but =
    notRun.length === 0
      ? ""
      : `. NOT RUN on this computer, see above: ${notRun.join(", ")}`;
  console.log(
    failed.length === 0
      ? `Passed: ${notRun.length === 0 ? "All " : ""}${ran} checks (${seconds(start)})${but}`
      : `Failed: ${failed.length} of ${ran} checks (${seconds(start)}): ${failed.join(", ")}${but}`,
  );
  return failed.length === 0 ? 0 : 1;
}

if (import.meta.main) {
  try {
    process.exitCode = await main(process.argv.slice(2));
  } catch (error) {
    console.error(
      `Failed: ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exitCode = 1;
  }
}
