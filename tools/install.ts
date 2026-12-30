// Installs the tools, each at the version that a lock file here names. What is there already is left alone, so it costs next to
// nothing to ask for it before each run.
import { createHash } from "node:crypto";
import {
  existsSync,
  linkSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";
import { setTimeout as sleep } from "node:timers/promises";
import { need, root } from "./run.ts";

/** One folder of tools. */
export type Tools = "node" | "python" | "rust" | "typescript6" | "web";

interface Installation {
  /** What decides whether it is still right: when one of these files changes, it is made again. */
  readonly from: readonly string[];
  /** Where it is noted what it was made from. For npm and uv that is inside of what is installed, so both go together. */
  readonly note: string;
  readonly install: () => Promise<unknown>;
  /** Goes up when `install` itself changes, so that what is there already is made again. */
  readonly version?: number;
}

function npm(folder: string): Installation {
  return {
    from: ["package.json", "package-lock.json", ".npmrc"].map(
      (name) => `${folder}/${name}`,
    ),
    note: `${folder}/node_modules/.opsfloor-installed`,
    install: async (): Promise<unknown> => {
      const [program, ...words] = npmCommand();
      return need(program, [...words, "ci"], {
        cwd: path.join(root, folder),
      });
    },
  };
}

/** What svelte-check edits when it first runs. */
export const svelteTypes = "web/node_modules/svelte/types/index.d.ts";

/**
 * Lets svelte-check edit Svelte's types now, while nobody reads them. With TypeScript 7 it takes a declaration out of the installed
 * file, and puts a new file in its place. It does so once, when it first runs. If that were in the middle of the check, others would
 * read the file at that moment: Windows then refuses to replace it, and on Linux TypeScript loses the file that it has open.
 */
async function editSvelteTypes(): Promise<void> {
  // Inside of node_modules, since svelte-check looks for Svelte from here. It ends with an error when there is nothing to check.
  const folder = path.join(root, "web/node_modules/.opsfloor-first-run");
  mkdirSync(folder, { recursive: true });
  try {
    writeFileSync(path.join(folder, "Nothing.svelte"), "<p>Nothing</p>\n");
    writeFileSync(
      path.join(folder, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: {
          module: "esnext",
          moduleResolution: "bundler",
          noEmit: true,
          skipLibCheck: true,
        },
        contentMappers: [{ package: "@sveltejs/ts-content-mapper" }],
        include: ["*.svelte"],
      }),
    );
    const program = "web/node_modules/svelte-check/bin/svelte-check";
    await need(process.execPath, [
      path.join(root, program),
      "--workspace",
      folder,
      "--tsconfig",
      "tsconfig.json",
    ]);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

const page = npm("web");

const installations: Readonly<Record<Tools, Installation>> = {
  node: npm("tools"),
  typescript6: npm("tools/typescript6"),
  web: {
    ...page,
    install: async (): Promise<void> => {
      await page.install();
      await editSvelteTypes();
    },
    version: 2,
  },
  python: {
    from: ["tools/pyproject.toml", "tools/uv.lock"],
    note: "tools/.venv/.opsfloor-installed",
    install: async () =>
      need("uv", ["sync", "--locked", "--quiet", "--project", "tools"]),
  },
  rust: {
    from: ["rust-toolchain.toml"],
    note: "tools/.cache/rust-installed",
    // With no name, rustup takes the version and the parts that rust-toolchain.toml names.
    install: async () => need("rustup", ["toolchain", "install"]),
  },
};

export const allTools: readonly Tools[] = [
  "node",
  "python",
  "rust",
  "typescript6",
  "web",
];

/** npm as a program that needs no shell. On Windows npm is a `.cmd` file, and Node does not start one by itself. */
export function npmCommand(): [string, ...string[]] {
  const given = process.env["npm_execpath"] ?? "";
  const beside = path.dirname(process.execPath);
  const places = [
    ...(path.basename(given) === "npm-cli.js" ? [given] : []),
    path.join(beside, "node_modules/npm/bin/npm-cli.js"),
    path.join(beside, "../lib/node_modules/npm/bin/npm-cli.js"),
  ];
  const found = places.find((place) => existsSync(place));
  return found === undefined ? ["npm"] : [process.execPath, found];
}

/** A digest of what an installation is made from, and of the system, since a folder can be shared by two. */
function wanted({ from, version }: Installation): string {
  const digest = createHash("sha256").update(
    `${process.platform} ${process.arch}${version === undefined ? "" : ` ${version}`}`,
  );
  for (const file of from) {
    digest.update(readFileSync(path.join(root, file)));
  }
  return digest.digest("hex");
}

function isInstalled(installation: Installation): boolean {
  const note = path.join(root, installation.note);
  return (
    existsSync(note) && readFileSync(note, "utf8") === wanted(installation)
  );
}

export function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** Lets one process install at a time. Several agents can work in one worktree, and each runs the check. */
async function alone(work: () => Promise<void>): Promise<void> {
  const cache = path.join(root, "tools/.cache");
  const lock = path.join(cache, "install.lock");
  const mine = path.join(cache, `install.${process.pid}`);
  mkdirSync(cache, { recursive: true });
  writeFileSync(mine, String(process.pid));
  try {
    // A link is made whole or not at all, so nobody reads a lock that has no number in it yet.
    while (!link(mine, lock)) {
      if (!isRunning(Number(readLock(lock)))) {
        rmSync(lock, { force: true });
      }
      await sleep(100);
    }
    try {
      await work();
    } finally {
      rmSync(lock, { force: true });
    }
  } finally {
    rmSync(mine, { force: true });
  }
}

function link(from: string, to: string): boolean {
  try {
    linkSync(from, to);
    return true;
  } catch (error) {
    if (error instanceof Error && "code" in error && error.code === "EEXIST") {
      return false;
    }
    throw error;
  }
}

function readLock(lock: string): string {
  try {
    return readFileSync(lock, "utf8");
  } catch {
    // It was given back in this moment. The next round takes it.
    return String(process.pid);
  }
}

/** Installs what is missing or was made from other lock files. Gives what it installed. */
export async function install(tools: readonly Tools[]): Promise<Tools[]> {
  const missing = tools.filter((name) => !isInstalled(installations[name]));
  if (missing.length === 0) {
    return [];
  }
  const done: Tools[] = [];
  await alone(async () => {
    const results = await Promise.allSettled(
      missing.map(async (name) => {
        const installation = installations[name];
        // Another process can have done it while this one waited.
        if (isInstalled(installation)) {
          return;
        }
        const now = wanted(installation);
        await installation.install();
        writeFileSync(path.join(root, installation.note), now);
        done.push(name);
      }),
    );
    const failed = results.filter((result) => result.status === "rejected");
    if (failed.length > 0) {
      throw new Error(failed.map(({ reason }) => String(reason)).join("\n"));
    }
  });
  return done;
}

/** The path of a tool that uv installed. */
export function pythonTool(name: string): string {
  return process.platform === "win32"
    ? path.join(root, "tools/.venv/Scripts", `${name}.exe`)
    : path.join(root, "tools/.venv/bin", name);
}
