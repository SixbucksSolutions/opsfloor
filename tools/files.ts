// Says which files the repository has, and which language each of them is in. A new language gets its line here, and its
// linter and its formatter in the same pull request (ADR 0010).
import { closeSync, lstatSync, openSync, readSync } from "node:fs";
import path from "node:path";
import { need, root } from "./run.ts";

export type Language =
  | "css"
  | "html"
  | "json"
  | "markdown"
  | "python"
  | "rust"
  | "shell"
  | "sql"
  | "svelte"
  | "toml"
  | "typescript"
  | "yaml";

export interface File {
  /** From the root of the repository, with `/` on Windows too. */
  readonly name: string;
  /** `none` is no language, or a file that a tool writes. `unknown` is what no check here can read. */
  readonly language: Language | "none" | "unknown";
}

const byEnding: Readonly<Record<string, Language | "none">> = {
  ".bash": "shell",
  ".cjs": "typescript",
  ".css": "css",
  ".cts": "typescript",
  ".html": "html",
  ".js": "typescript",
  ".json": "json",
  ".jsonc": "json",
  ".md": "markdown",
  ".mjs": "typescript",
  ".mts": "typescript",
  ".py": "python",
  ".pyi": "python",
  ".rs": "rust",
  ".sh": "shell",
  ".sql": "sql",
  ".svelte": "svelte",
  ".toml": "toml",
  ".ts": "typescript",
  ".yaml": "yaml",
  ".yml": "yaml",
  // Data, pictures and texts. A file with a zero byte in it is no language either, when its ending is not in this list.
  ".csv": "none",
  ".jsonl": "none",
  ".lock": "none",
  ".snap": "none",
  ".svg": "none",
  ".txt": "none",
};

const byName: Readonly<Record<string, "none">> = {
  ".editorconfig": "none",
  ".gitattributes": "none",
  ".gitignore": "none",
  ".node-version": "none",
  ".npmrc": "none",
  ".prettierignore": "none",
  ".python-version": "none",
  ".shellcheckrc": "none",
  ".sqlfluff": "none",
  LICENSE: "none",
  // npm writes it in a format of its own.
  "package-lock.json": "none",
};

const byFirstLine: readonly (readonly [RegExp, Language])[] = [
  [/^#!.*\b(?:ba|da)?sh\b/u, "shell"],
  [/^#!.*\b(?:python|uv)/u, "python"],
  [/^#!.*\bnode\b/u, "typescript"],
];

/** Whether a file is a recording (#0047). Those are left as they were recorded, by every formatter and linter. */
export function isRecording(name: string): boolean {
  return name.split("/").slice(0, -1).includes("recordings");
}

/** The language of a file. `start` gives its first bytes, and is asked only when the name does not say enough. */
export function languageOf(
  name: string,
  start: () => Uint8Array,
): File["language"] {
  const base = path.posix.basename(name);
  const known =
    byName[base] ?? byEnding[path.posix.extname(base).toLowerCase()];
  if (known !== undefined) {
    return known;
  }
  const bytes = start();
  if (bytes.includes(0)) {
    return "none";
  }
  const text = new TextDecoder().decode(bytes);
  return byFirstLine.find(([pattern]) => pattern.test(text))?.[1] ?? "unknown";
}

function startOf(name: string): Uint8Array {
  const start = Buffer.alloc(8000);
  const file = openSync(path.join(root, name), "r");
  try {
    return start.subarray(0, readSync(file, start));
  } finally {
    closeSync(file);
  }
}

/** Whether a file is on disk, and is no link and no folder. */
export function isFile(name: string): boolean {
  const found = lstatSync(path.join(root, name), { throwIfNoEntry: false });
  return found !== undefined && found.isFile();
}

/** Every file that Git knows or would add, without recordings, links and submodules. */
export async function everyFile(): Promise<File[]> {
  const words = [
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
  ];
  const listed = await need("git", words);
  const names = new Set(listed.toString().split("\0"));
  return [...names]
    .filter((name) => name !== "" && !isRecording(name) && isFile(name))
    .toSorted()
    .map((name) => ({ name, language: languageOf(name, () => startOf(name)) }));
}
