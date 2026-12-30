// Keeps the program up to date that Codex runs before it asks for permission. Terry puts it at its place, and docs/codex-hook.md says how.
//
// RFC 2119 keywords; the capitals are load-bearing. Codex trusts what stands at that place and never checks it again. So what
// nobody has reviewed MUST NOT get there, and neither MUST anything else while Terry has no program there.
import { existsSync, lstatSync, readdirSync, readFileSync } from "node:fs";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import path from "node:path";
import { performance } from "node:perf_hooks";
import process from "node:process";
import { setTimeout as sleep } from "node:timers/promises";
import { builtProgram } from "./cargo.ts";
import { isRunning } from "./install.ts";
import { type Options, type Result, root, run } from "./run.ts";

const cargoName = "opsfloor-codex-hook";
const fileName = process.platform === "win32" ? `${cargoName}.exe` : cargoName;

/** Only there does `main` hold what a reviewer has passed. */
const reviewed =
  /^(?:https:\/\/|ssh:\/\/git@|git@)github\.com[/:]SixbucksSolutions\/opsfloor(?:\.git)?\/?$/iu;

/** How long it tries to replace a program that Codex runs right now. A run takes some milliseconds, and 3 seconds when it hangs. */
const triesFor = 1000;

/**
 * How long OpsFloor waits for this when OpsFloor itself is built. A start in which nothing changed never waits. The first build can take longer, and
 * then goes on beside OpsFloor: it needs 12 seconds of one processor on the development host, and a laptop can be slower (measured on 2026-12-30).
 */
const waitsFor = 3000;

/** After this time, nobody holds the lock of the source folder anymore. git needs it for less than a second. */
const lockedFor = 30_000;

/** What Ctrl+C and a closed window send, to every program in the window. */
const stops = ["SIGINT", "SIGHUP", "SIGBREAK"] as const;

export interface Settings {
  readonly repository?: string;
  /** The person's home folder. */
  readonly home?: string;
  /** Builds the program of a commit, and says where it is. */
  readonly build?: (options: Options, commit: string) => Promise<string>;
  readonly waitsFor?: number;
  /** Tells the person. */
  readonly say?: (line: string) => void;
}

/** Where the program stands. It is the same place for every version, since Codex ties its trust to it. */
export function placeIn(home: string): string {
  return path.join(home, ".opsfloor", "bin", fileName);
}

/** What stands there, or `undefined` when there is no program. A link is none: somebody made it for a reason. */
function standing(place: string): Buffer | undefined {
  return lstatSync(place, { throwIfNoEntry: false })?.isFile() === true
    ? readFileSync(place)
    : undefined;
}

/** What git says of a checkout: the commit that it stands on, or why its code is not known to be reviewed. */
async function look(
  options: Options,
): Promise<{ commit: string } | { why: string }> {
  const git = async (...words: readonly string[]): Promise<Result> =>
    run("git", words, options);
  const [about, changes, origin, onGitHub] = await Promise.all([
    git(
      "rev-parse",
      "--path-format=absolute",
      "--show-prefix",
      "--git-dir",
      "--git-common-dir",
      "HEAD",
      "--symbolic-full-name",
      "HEAD",
    ),
    // A person's own settings can hide files that nobody has committed
    git("status", "--porcelain", "--untracked-files=all"),
    git("remote", "get-url", "origin"),
    git("merge-base", "--is-ancestor", "HEAD", "refs/remotes/origin/main"),
  ]);
  if (about.status !== 0 || changes.status !== 0) {
    return { why: "git cannot say what this folder holds" };
  }
  const [inside, own, common, commit = "", branch] = about.stdout
    .toString()
    .split(/\r?\n/u);
  if (inside !== "") {
    return { why: "this folder is only a part of another repository" };
  }
  if (own !== common) {
    return { why: "this checkout is a worktree" };
  }
  if (branch !== "refs/heads/main") {
    return { why: "this checkout is not on main" };
  }
  if (changes.stdout.length > 0) {
    return { why: "this checkout has changes that are not committed" };
  }
  if (!reviewed.test(origin.stdout.toString().trim())) {
    return { why: "this checkout does not come from OpsFloor's GitHub" };
  }
  if (onGitHub.status !== 0) {
    return { why: "main has commits here that are not on GitHub's main" };
  }
  return { commit };
}

/**
 * Writes the files of a commit into a folder, and takes away what else is there. A file that is right already stays untouched, so Cargo has nothing to
 * build when nothing changed. The checkout itself and what is staged in it stay as they are.
 */
async function takeOut(
  commit: string,
  source: string,
  options: Options,
): Promise<void> {
  const index = `${source}-index`;
  const lock = `${index}.lock`;
  const git = async (...words: readonly string[]): Promise<Result> =>
    run(
      "git",
      // The watcher of git's looks at the checkout, and knows nothing of this folder
      ["-c", "core.fsmonitor=false", "--work-tree", source, ...words],
      { ...options, env: { GIT_INDEX_FILE: index } },
    );
  await mkdir(source, { recursive: true });
  const until = performance.now() + 2 * lockedFor;
  for (;;) {
    const { output, status } = await git("read-tree", "--reset", "-u", commit);
    if (status === 0) {
      break;
    }
    // Another start does the same right now, or one was stopped in the middle, and then nobody takes the lock away
    if (!output.includes(path.basename(lock)) || performance.now() > until) {
      throw new Error(output.trim().split(/\r?\n/u)[0]);
    }
    const since = lstatSync(lock, { throwIfNoEntry: false })?.mtimeMs;
    if (since !== undefined && Date.now() - since > lockedFor) {
      await rm(lock, { force: true });
    }
    await sleep(50, undefined, options);
  }
  // Cargo takes in some files by their name alone, such as a build.rs
  const { output, status } = await git("clean", "-ffdxq");
  if (status !== 0) {
    throw new Error(output.trim().split(/\r?\n/u)[0]);
  }
}

/**
 * Builds it from the commit, and not from the checkout: somebody can switch to a branch and back while Cargo reads.
 *
 * Nothing else builds in its folder. Cargo knows a crate by its place in the repository, and not by the checkout. So in a folder that two checkouts
 * share, it can take what a branch made for the code of main. A person's settings can make them share both of the folders that Cargo has, and another
 * checkout can be told to build into the `target` of this one. The folder has a lock of its own too, so OpsFloor's build never waits for this one.
 */
async function buildHook(options: Options, commit: string): Promise<string> {
  const folder = path.join(options.cwd ?? root, "target", "for-codex");
  const source = path.join(folder, "source");
  const target = path.join(folder, "build");
  await takeOut(commit, source, options);
  const settings = path.join(source, ".cargo", "config.toml");
  const rust = path.join(source, "rust-toolchain.toml");
  const version = existsSync(rust)
    ? /^channel = "(?<version>[^"]+)"/mu.exec(readFileSync(rust, "utf8"))
        ?.groups?.["version"]
    : undefined;
  const { output, status, stdout } = await run(
    "cargo",
    [
      "build",
      "--release",
      "--locked",
      "--package",
      cargoName,
      "--message-format=json-render-diagnostics",
      "--manifest-path",
      path.join(source, "Cargo.toml"),
      "--target-dir",
      target,
      "--config",
      // A text in JSON is one in TOML too, with the backslashes of Windows
      `build.build-dir=${JSON.stringify(target)}`,
      ...(existsSync(settings) ? ["--config", settings] : []),
    ],
    {
      ...options,
      // Cargo and rustup take settings from every folder above the one that they run in, and the checkout is above the source
      cwd: homedir(),
      ...(version !== undefined && { env: { RUSTUP_TOOLCHAIN: version } }),
    },
  );
  const program = builtProgram(stdout.toString());
  if (status !== 0 || program === undefined) {
    const lines = output.split(/\r?\n/u);
    const said = lines.find((line) => /^(?:error|Could not)/u.test(line));
    throw new Error(said ?? `Cargo ended with ${status}`);
  }
  return program;
}

/** Whether Windows refuses only for now: the program runs, or something has it open to look for viruses. */
function isInUse(error: unknown): boolean {
  return (
    process.platform === "win32" &&
    error instanceof Error &&
    "code" in error &&
    ["EACCES", "EBUSY", "EPERM"].includes(String(error.code))
  );
}

/** Takes away what a start left behind that was stopped in the middle. */
async function tidy(folder: string): Promise<void> {
  const left = readdirSync(folder).filter((name) => {
    const pid = /^opsfloor-codex-hook(?:\.exe)?\.(?<pid>\d+)\.new$/u.exec(name)
      ?.groups?.["pid"];
    return pid !== undefined && !isRunning(Number(pid));
  });
  await Promise.all(
    left.map(async (name) => rm(path.join(folder, name), { force: true })),
  );
}

/**
 * Puts the new program there in one step, so that Codex finds the old one or the new one, and never a part of one or none. Moving the old one aside
 * would work on Windows even while it runs, but then none would stand there for a moment, and a copy that runs could not be taken away.
 */
async function replace(
  place: string,
  program: Uint8Array,
): Promise<"done" | "gone" | "in use"> {
  const beside = `${place}.${process.pid}.new`;
  const until = performance.now() + triesFor;
  try {
    // To the disk itself, before it gets the name. Otherwise a computer that loses its power could keep the name and not the program.
    await writeFile(beside, program, { mode: 0o755, flush: true });
    for (;;) {
      if (standing(place) === undefined) {
        return "gone";
      }
      try {
        await rename(beside, place);
        return "done";
      } catch (error) {
        if (!isInUse(error)) {
          throw error;
        }
        if (performance.now() > until) {
          return "in use";
        }
      }
      await sleep(50);
    }
  } finally {
    // A virus scanner can hold it for a moment. The next start takes it away then.
    await rm(beside, { force: true }).catch(() => {
      // Nothing to do now
    });
  }
}

const stays = "The hook's program for Codex stays as it is";

async function bringUpToDate(
  opsFloorIsBuilt: Promise<boolean>,
  options: Required<Pick<Options, "cwd" | "signal">>,
  { home = homedir(), build = buildHook }: Settings,
): Promise<string | undefined> {
  const place = placeIn(home);
  if (standing(place) === undefined) {
    return undefined;
  }
  await tidy(path.dirname(place));
  const before = await look(options);
  if ("why" in before) {
    return `${stays}, since ${before.why}.`;
  }
  const program = readFileSync(await build(options, before.commit));
  // Without OpsFloor's own program there is no start, and then nothing else changes either
  if (!(await opsFloorIsBuilt)) {
    return undefined;
  }
  if (standing(place)?.equals(program) !== false) {
    return undefined;
  }
  // Somebody can have moved the checkout on since
  const after = await look(options);
  if (!("commit" in after) || after.commit !== before.commit) {
    return `${stays}, since this checkout changed during the build. The next start tries again.`;
  }
  options.signal.throwIfAborted();
  const done = await replace(place, program);
  return {
    done: "Replaced the hook's program for Codex with the one of main. Codex runs it from now on.",
    gone: undefined,
    "in use": `${stays}, since it is in use right now. The next start tries again.`,
  }[done];
}

async function isDone(work: Promise<unknown>): Promise<boolean> {
  try {
    await work;
    return true;
  } catch {
    // Whoever builds OpsFloor says what went wrong
    return false;
  }
}

/**
 * Starts OpsFloor when it is built, and brings the hook's program up to date beside that, if it stands at its place. It says so in one line. Whatever goes
 * wrong with the hook, OpsFloor starts. A build that takes long goes on while OpsFloor runs, and ends with it at the latest. What ends OpsFloor in its
 * window does not end this program, which waits for OpsFloor.
 */
export async function startBesideHook<Ended>(
  opsFloor: Promise<string>,
  start: (program: string) => Promise<Ended>,
  settings: Settings = {},
): Promise<Ended> {
  const { say = console.log, repository = root } = settings;
  const stop = new AbortController();
  const options = { cwd: repository, signal: stop.signal };
  const work = async (): Promise<void> => {
    let line: string | undefined;
    try {
      line = await bringUpToDate(isDone(opsFloor), options, settings);
    } catch (error) {
      line = `${stays}, since something went wrong: ${error instanceof Error ? error.message : String(error)}`;
    }
    if (line !== undefined && !stop.signal.aborted) {
      say(line);
    }
  };
  const stopHook = (): void => {
    stop.abort();
  };
  const working = work();
  try {
    const program = await opsFloor;
    const isLate = await Promise.race([
      working,
      sleep(settings.waitsFor ?? waitsFor, true, { ref: false }),
    ]);
    if (isLate === true) {
      say(
        "The hook's program for Codex takes longer. OpsFloor starts now, and a line here says later what came of it.",
      );
    }
    for (const signal of stops) {
      process.on(signal, stopHook);
    }
    return await start(program);
  } finally {
    for (const signal of stops) {
      process.off(signal, stopHook);
    }
    stop.abort();
  }
}
