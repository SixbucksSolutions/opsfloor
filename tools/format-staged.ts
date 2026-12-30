// Puts what is staged into the team's format, and nothing else. .githooks/pre-commit starts it before each commit.
//
// It works on what Git is about to commit and not on the files on disk, so a half staged file keeps its other changes to itself.
// A file on disk is written anew only when it was the same as what is staged. When a file cannot be formatted, it is committed as
// it is, and that is said.
import path from "node:path";
import process from "node:process";
import { isFile, isRecording, languageOf } from "./files.ts";
import { type Formatter, formatText, formatterOf } from "./format.ts";
import { install } from "./install.ts";
import { each, need, parts, run } from "./run.ts";

interface Staged {
  readonly mode: string;
  readonly blob: string;
  readonly name: string;
}

interface Work extends Staged {
  readonly text: Buffer;
  readonly formatter: Formatter;
}

/** Errors, so that `git commit` shows them and a program that reads its output is not confused. */
function say(line: string): void {
  process.stderr.write(`${line}\n`);
}

function firstLine(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  return (
    text.split("\n").find((line) => line.trim() !== "") ?? "No reason was given"
  );
}

/** What this commit adds or changes. A file that it deletes, a link and a submodule are not among it. */
async function staged(): Promise<Staged[]> {
  const head = await run("git", ["rev-parse", "--verify", "--quiet", "HEAD"]);
  // The first commit of a repository is compared with a folder that has nothing in it.
  const base =
    head.status === 0
      ? "HEAD"
      : (await need("git", ["mktree"])).toString().trim();
  const words = [
    "diff-index",
    "--cached",
    "--no-renames",
    "--diff-filter=AMT",
    "-z",
    base,
  ];
  const fields = (await need("git", words)).toString().split("\0");
  const found: Staged[] = [];
  // Each entry is `:<old mode> <new mode> <old blob> <new blob> <letter>`, and then the name.
  for (let index = 0; index + 1 < fields.length; index += 2) {
    const [, mode = "", , blob = ""] = (fields[index] ?? "").split(" ");
    const name = fields[index + 1] ?? "";
    if (mode.startsWith("100") && !isRecording(name)) {
      found.push({ mode, blob, name });
    }
  }
  return found;
}

/** Which of these are on disk just as they are staged. Git compares them, so another end of line is no difference. */
async function sameOnDisk(files: readonly Staged[]): Promise<Set<string>> {
  const present = files.filter(({ name }) => isFile(name));
  const same = new Set<string>();
  for (const part of parts(present.map(({ name }) => name))) {
    const blobs = (await need("git", ["hash-object", "--", ...part]))
      .toString()
      .split("\n");
    for (const [index, name] of part.entries()) {
      if (
        present.some((file) => file.name === name && file.blob === blobs[index])
      ) {
        same.add(name);
      }
    }
  }
  return same;
}

/** Puts new blobs into an index of Git. */
async function stage(
  files: readonly Staged[],
  env: Readonly<Record<string, string>> = {},
): Promise<void> {
  const input = files
    .map(({ blob, mode, name }) => `${mode} ${blob}\t${name}\0`)
    .join("");
  await need("git", ["update-index", "-z", "--index-info"], {
    env,
    input: Buffer.from(input),
  });
}

/**
 * `git commit <file>` commits from an index made for that alone, and keeps the real one locked until it is done. The real one
 * needs the new blobs too, or it would hold the old text as a staged change right after the commit.
 */
async function stageInLocked(
  before: readonly Staged[],
  after: readonly Staged[],
): Promise<void> {
  const own = process.env["GIT_INDEX_FILE"] ?? "";
  if (!/^next-index-\d+\.lock$/u.test(path.basename(own))) {
    return;
  }
  const env = { GIT_INDEX_FILE: path.join(path.dirname(own), "index.lock") };
  const entries = (await need("git", ["ls-files", "-z", "--stage"], { env }))
    .toString()
    .split("\0");
  const there = new Set(entries);
  const old = new Map(before.map((file) => [file.name, file]));
  const right = after.filter(({ name }) => {
    const file = old.get(name);
    return (
      file !== undefined && there.has(`${file.mode} ${file.blob} 0\t${name}`)
    );
  });
  await stage(right, env);
}

/** What there is to format, for each file with a formatter that is installed. */
async function readWork(files: readonly Staged[]): Promise<Work[]> {
  const texts = await each(files, async (file) => {
    const text = await need("git", ["cat-file", "blob", file.blob]);
    const formatter = formatterOf(
      languageOf(file.name, () => text.subarray(0, 8000)),
    );
    return formatter === undefined ? [] : [{ ...file, text, formatter }];
  });
  const work = texts.flat();
  const broken = new Map<string, string>();
  for (const tools of new Set(work.map(({ formatter }) => formatter.tools))) {
    // Only what this commit needs: the first commit in a new worktree SHOULD NOT wait for all of it.
    try {
      for (const name of await install([tools])) {
        say(
          `Installed: The formatters of ${name}, since they were missing or old`,
        );
      }
    } catch (error) {
      broken.set(tools, firstLine(error));
    }
  }
  return work.filter(({ formatter, name }) => {
    const reason = broken.get(formatter.tools);
    if (reason !== undefined) {
      say(
        `Committed as it is, since its formatter could not be installed: ${name}: ${reason}`,
      );
    }
    return reason === undefined;
  });
}

async function main(): Promise<void> {
  const work = await readWork(await staged());
  const results = await each(
    work,
    async ({ blob, formatter, mode, name, text }) => {
      try {
        const formatted = await formatText(formatter, name, text);
        if (formatted.equals(text)) {
          return [];
        }
        const words = ["hash-object", "-w", "--stdin", "--no-filters"];
        const written = (await need("git", words, { input: formatted }))
          .toString()
          .trim();
        return [
          {
            before: { blob, mode, name },
            after: { blob: written, mode, name },
          },
        ];
      } catch (error) {
        say(
          `Committed as it is, since it was not formatted: ${name}: ${firstLine(error)}`,
        );
        return [];
      }
    },
  );
  const changed = results.flat();
  if (changed.length === 0) {
    return;
  }
  const before = changed.map((change) => change.before);
  const after = changed.map((change) => change.after);
  const same = await sameOnDisk(before);
  await stage(after);
  if (same.size > 0) {
    // Git writes them, with the ends of line that .gitattributes asks for and the right to run that each one has.
    const input = Buffer.from([...same].map((name) => `${name}\0`).join(""));
    await need(
      "git",
      ["checkout-index", "--force", "--index", "-z", "--stdin"],
      { input },
    );
  }
  await stageInLocked(before, after);
  for (const { name } of after) {
    say(
      `Formatted: ${name}${same.has(name) ? "" : " (what is staged alone, since the file on disk differs)"}`,
    );
  }
}

await main();
