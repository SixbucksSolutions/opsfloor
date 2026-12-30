// Starts other programs. Nothing here goes through a shell, so a name with a space or a quote in it is safe, and Windows
// needs no `.cmd` file.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import path from "node:path";
import process from "node:process";

/** The folder of the repository, or of the worktree that this file is in. */
export const root = path.dirname(import.meta.dirname);

/** What to say when another version of Node runs this than the team's and GitHub's. Mostly it works, so it is no failure. */
export function nodeNotice(
  has = process.versions.node,
  wanted = readFileSync(path.join(root, ".node-version"), "utf8").trim(),
): string | undefined {
  return has === wanted
    ? undefined
    : `Node ${has} runs this, and the team's version is ${wanted} (.node-version). A result can differ from GitHub's.`;
}

/** Windows takes a command of 32,767 characters. */
const longestCommand = 24_000;

export interface Result {
  /** 0 is success. A program that could not be started gives -1. */
  readonly status: number;
  readonly stdout: Buffer;
  /** What it wrote to both of its outputs, in the order in which it came. */
  readonly output: string;
}

export interface Options {
  readonly cwd?: string;
  readonly env?: Readonly<Record<string, string>>;
  readonly input?: Uint8Array;
  /** Stops the program. */
  readonly signal?: AbortSignal;
}

/** Colors would be noise in a log, and Python on Windows does not write UTF-8 by itself. */
function environment(
  more: Readonly<Record<string, string>> = {},
): NodeJS.ProcessEnv {
  const { FORCE_COLOR: _color, ...env } = process.env;
  return { ...env, NO_COLOR: "1", PYTHONUTF8: "1", ...more };
}

/** Runs a program to its end. It does not throw when the program fails. */
export async function run(
  program: string,
  words: readonly string[],
  { cwd = root, env, input, signal }: Options = {},
): Promise<Result> {
  const { promise, resolve } = Promise.withResolvers<Result>();
  const child = spawn(program, words, {
    cwd,
    env: environment(env),
    windowsHide: true,
    ...(signal && { signal }),
  });
  signal?.addEventListener("abort", () => {
    // What it started itself can go on for a while, and would hold these open. Nobody here waits for that.
    child.stdout.destroy();
    child.stderr.destroy();
  });
  const all: Buffer[] = [];
  const out: Buffer[] = [];
  child.stdout.on("data", (part: Buffer) => {
    all.push(part);
    out.push(part);
  });
  child.stderr.on("data", (part: Buffer) => {
    all.push(part);
  });
  const end = (status: number, more = ""): void => {
    resolve({
      status,
      stdout: Buffer.concat(out),
      output: Buffer.concat(all).toString() + more,
    });
  };
  child.on("error", (error) => {
    end(-1, `Could not start ${program}: ${error.message}\n`);
  });
  child.on("close", (status, stoppedBy) => {
    end(status ?? 1, stoppedBy === null ? "" : `Stopped by ${stoppedBy}\n`);
  });
  // A program that ends before it has read everything is no fault of ours. Its status says what happened.
  child.stdin.on("error", () => {
    // Nothing to do.
  });
  child.stdin.end(input);
  return promise;
}

/** Runs a program that has to succeed, and gives what it wrote. */
export async function need(
  program: string,
  words: readonly string[],
  options: Options = {},
): Promise<Buffer> {
  const { output, status, stdout } = await run(program, words, options);
  if (status !== 0) {
    throw new Error(
      `${program} ${words[0] ?? ""} ended with ${status}: ${output.trim()}`,
    );
  }
  return stdout;
}

/** Divides a long list of files into parts that each fit into one command. */
export function parts(
  files: readonly string[],
  longest = longestCommand,
): string[][] {
  const found: string[][] = [];
  let length = Infinity;
  for (const file of files) {
    // 3 for two quotes and a space.
    length += file.length + 3;
    if (length > longest) {
      found.push([]);
      length = file.length + 3;
    }
    found.at(-1)?.push(file);
  }
  return found;
}

/** Runs a program over files, in as many parts as it takes. The first part that fails gives the status. */
export async function runOver(
  program: string,
  words: readonly string[],
  files: readonly string[],
  options?: Options,
): Promise<Result> {
  const results = await Promise.all(
    parts(files).map(async (part) =>
      run(program, [...words, ...part], options),
    ),
  );
  return {
    status: results.find(({ status }) => status !== 0)?.status ?? 0,
    stdout: Buffer.concat(results.map(({ stdout }) => stdout)),
    output: results.map(({ output }) => output).join(""),
  };
}

/** Does something with each entry of a list, with as many at the same time as the machine has processors. */
export async function each<In, Out>(
  list: readonly In[],
  work: (entry: In) => Promise<Out>,
): Promise<Out[]> {
  const found: Out[] = [];
  // The workers share one iterator, so each entry is taken once.
  const left = list.entries();
  const worker = async (): Promise<void> => {
    for (const [index, entry] of left) {
      found[index] = await work(entry);
    }
  };
  await Promise.all(Array.from({ length: availableParallelism() }, worker));
  return found;
}
