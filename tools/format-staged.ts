// Puts what is staged into the team's format, and nothing else. .githooks/pre-commit starts it before each commit.
//
// It works on what Git is about to commit and not on the files on disk, so a half staged file keeps its other changes to itself.
// A file on disk is written anew only when it was the same as what is staged. When a file cannot be formatted, it is committed as
// it is, and when it cannot be written to the disk, only the commit has the format. Both are said.
import { chmodSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { setTimeout as sleep } from "node:timers/promises";
import { isFile, isRecording, languageOf } from "./files.ts";
import { type Formatter, formatText, formatterOf } from "./format.ts";
import { install } from "./install.ts";
import { each, need, parts, type Result, root, run } from "./run.ts";

interface Staged {
  readonly mode: string;
  readonly blob: string;
  readonly name: string;
}

interface Change {
  readonly before: Staged;
  readonly after: Staged;
}

interface Work extends Staged {
  readonly text: Buffer;
  readonly formatter: Formatter;
}

/** How long to wait before each try to write, in milliseconds. */
const pauses = [0, 100, 200, 400, 800];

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

/** Git makes the blobs, so another end of line is no difference. */
async function hash(...files: readonly string[]): Promise<Result> {
  return run("git", ["hash-object", "--", ...files]);
}

/** The blob that each file on disk would be, or why it cannot be read. A file that is not there is left out. */
async function readDisk(
  names: readonly string[],
): Promise<Map<string, { blob?: string; reason?: string }>> {
  const found = new Map<string, { blob?: string; reason?: string }>();
  for (const part of parts(names.filter((name) => isFile(name)))) {
    const together = await hash(...part);
    const blobs = together.stdout.toString().split("\n");
    await each([...part.entries()], async ([index, name]) => {
      // One file that cannot be read stops Git, so then each is read by itself.
      const alone = together.status === 0 ? undefined : await hash(name);
      if (alone === undefined) {
        found.set(name, { blob: blobs[index] ?? "" });
      } else if (alone.status === 0) {
        found.set(name, { blob: alone.stdout.toString().trim() });
      } else {
        found.set(name, { reason: firstLine(alone.output) });
      }
    });
  }
  return found;
}

function modeOnDisk(name: string): number | undefined {
  const found = statSync(path.join(root, name), { throwIfNoEntry: false });
  return found === undefined ? undefined : found.mode % 0o1_0000;
}

/**
 * Writes what is staged now to each file on disk that was the same as what was staged before. Gives the files that are not
 * written, and why. On Windows another program, such as a virus scanner, can hold a new file for a moment, so it tries again.
 */
async function writeDisk(
  changed: readonly Change[],
): Promise<Map<string, string>> {
  let left = changed;
  let refused = "";
  const skipped = new Map<string, string>();
  for (const pause of pauses) {
    await sleep(pause);
    const disk = await readDisk(left.map(({ before }) => before.name));
    const same: Change[] = [];
    const unread: Change[] = [];
    for (const change of left) {
      const { name } = change.before;
      const { blob, reason } = disk.get(name) ?? {};
      if (reason !== undefined) {
        unread.push(change);
        skipped.set(name, `could not be read: ${reason}`);
      } else if (blob === change.before.blob) {
        same.push(change);
      } else if (blob === change.after.blob) {
        skipped.delete(name);
      } else {
        skipped.set(name, "differs");
      }
    }
    if (same.length > 0) {
      const modes = new Map(
        same.map(({ before: { name } }) => [name, modeOnDisk(name)]),
      );
      // Git writes them, with the ends of line that .gitattributes asks for and the right to run that each one has.
      const { output, status } = await run(
        "git",
        ["checkout-index", "--force", "--index", "-z", "--stdin"],
        {
          input: Buffer.from(
            same.map(({ before }) => `${before.name}\0`).join(""),
          ),
        },
      );
      // Git makes each file anew, with the mode that is staged. A change of the mode alone is not staged, and stays.
      for (const [name, mode] of modes) {
        if (mode !== undefined && modeOnDisk(name) !== mode) {
          chmodSync(path.join(root, name), mode);
        }
      }
      refused = status === 0 ? "" : firstLine(output);
      for (const { before } of same) {
        if (status === 0) {
          skipped.delete(before.name);
        } else {
          skipped.set(before.name, `could not be written: ${refused}`);
        }
      }
    }
    // After a refusal the next round finds out which of them were written all the same.
    left = refused === "" ? unread : [...unread, ...same];
    if (left.length === 0) {
      break;
    }
  }
  return skipped;
}

/**
 * Puts new blobs into an index of Git. Another program can hold the lock of the index for a moment, as `git status` does in an editor
 * or an app, so it tries again.
 */
async function stage(
  files: readonly Staged[],
  env: Readonly<Record<string, string>> = {},
): Promise<void> {
  const input = files
    .map(({ blob, mode, name }) => `${mode} ${blob}\t${name}\0`)
    .join("");
  let reason = "";
  for (const pause of pauses) {
    await sleep(pause);
    const { output, status } = await run(
      "git",
      ["update-index", "-z", "--index-info"],
      { env, input: Buffer.from(input) },
    );
    if (status === 0) {
      return;
    }
    reason = firstLine(output);
  }
  throw new Error(reason);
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

async function writeBlob(input: Buffer): Promise<string> {
  const words = ["hash-object", "-w", "--stdin", "--no-filters"];
  return (await need("git", words, { input })).toString().trim();
}

/**
 * Gives what writes a text into Git's store, each different text once. Two programs that write the same one at the same moment get
 * in each other's way on Windows, and one of them is refused.
 */
function blobWriter(): (text: Buffer) => Promise<string> {
  const written = new Map<string, Promise<string>>();
  return async (text) => {
    const key = text.toString("latin1");
    const blob = written.get(key) ?? writeBlob(text);
    written.set(key, blob);
    return blob;
  };
}

async function main(): Promise<void> {
  const writeOnce = blobWriter();
  const work = await readWork(await staged());
  const results = await each(
    work,
    async ({ blob, formatter, mode, name, text }) => {
      try {
        const formatted = await formatText(formatter, name, text);
        if (formatted.equals(text)) {
          return [];
        }
        const written = await writeOnce(formatted);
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
  // The commit first: whatever happens on disk, what is committed has the team's format.
  try {
    await stage(after);
  } catch (error) {
    for (const { name } of after) {
      say(
        `Committed as it is, since it could not be staged: ${name}: ${firstLine(error)}`,
      );
    }
    return;
  }
  await stageInLocked(before, after);
  const skipped = await writeDisk(changed);
  for (const { name } of after) {
    const reason = skipped.get(name);
    say(
      `Formatted: ${name}${reason === undefined ? "" : ` (what is staged alone, since the file on disk ${reason})`}`,
    );
  }
}

try {
  await main();
} catch (error) {
  // The hook adds that the commit goes on.
  say(`Stopped: ${firstLine(error)}`);
  process.exitCode = 1;
}
