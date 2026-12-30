// The list of all checks. Each has a tool that starts with every finished rule on (ADR 0010), and the settings file of that tool
// says why a rule is off.
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { everyFile, type File, type Language } from "./files.ts";
import { generated, outdated } from "./generate.ts";
import { npmCommand, pythonTool, svelteTypes } from "./install.ts";
import { type Options, type Result, root, run, runOver } from "./run.ts";

/** What a check says. An empty text is success, and any other says what is wrong. */
export interface Answer extends Pick<Result, "output" | "status"> {
  /** Why the check could not run on this computer, and what to do about it. On GitHub that is a failure. */
  readonly skipped?: string;
}

export interface Check {
  readonly name: string;
  readonly what: string;
  /** It gets the files of these languages, and is skipped when there is none. Without this it gets every file. */
  readonly languages?: readonly Language[];
  /** Checks of the same lane run one after another, in the order of this list. */
  readonly lane?: string;
  readonly run: (files: readonly string[]) => Promise<Answer>;
}

/** Runs the JavaScript of a package with this Node. The `.cmd` file that npm makes on Windows would need a shell. */
async function node(
  script: string,
  words: readonly string[],
  options?: Options,
): Promise<Result> {
  return run(process.execPath, [path.join(root, script), ...words], options);
}

const inWeb = { cwd: path.join(root, "web") };

/** A script of web/package.json, so that the page's story decides alone what its build and its tests are. */
async function npmScript(
  name: string,
  more: readonly string[] = [],
): Promise<Result> {
  const [program, ...words] = npmCommand();
  return run(program, [...words, "run", "--silent", name, ...more], inWeb);
}

/** The status with which web/tests/browser/run.ts says that no browser runs here. */
const noBrowser = 75;

async function browserTests(): Promise<Answer> {
  const answer = await npmScript("test:browser");
  return answer.status === noBrowser
    ? { ...answer, skipped: answer.output }
    : answer;
}

async function buildPage(): Promise<Answer> {
  // Two agents can run the check in one worktree at the same time. Vite refuses a second build, since both would write to
  // web/dist. Here each writes to a folder of its own, so the second one does no harm.
  const folder = mkdtempSync(path.join(tmpdir(), "opsfloor-page-"));
  try {
    return await npmScript("build", [
      "--",
      "--outDir",
      folder,
      "--emptyOutDir",
      "--bypass-lock",
    ]);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// Cargo lets one command at a time into a build folder. Clippy and rustdoc share what they build with each other, and nothing of
// it with the tests. So they get a folder of their own, and run beside the tests.
const target = path.resolve(root, process.env["CARGO_TARGET_DIR"] ?? "target");
const lintTarget = { env: { CARGO_TARGET_DIR: path.join(target, "lint") } };

async function svelteCheck(): Promise<Answer> {
  const types = path.join(root, svelteTypes);
  const before = readFileSync(types);
  const answer = await node(
    "web/node_modules/svelte-check/bin/svelte-check",
    ["--fail-on-warnings", "--tsconfig", "tsconfig.json"],
    inWeb,
  );
  // Other checks read this file now. That fails only once in a while, so it is said each time.
  return readFileSync(types).equals(before)
    ? answer
    : {
        status: 1,
        output: `${answer.output}svelte-check changed ${svelteTypes} while other checks read it. editSvelteTypes in tools/install.ts MUST have it done before.\n`,
      };
}

async function eslint(files: readonly string[]): Promise<Answer> {
  const folder = path.join(root, "tools/typescript6");
  return runOver(
    process.execPath,
    [
      path.join(folder, "node_modules/eslint/bin/eslint.js"),
      "--config",
      path.join(folder, "eslint.config.js"),
      "--max-warnings",
      "0",
    ],
    files,
    // Svelte's rules look for TypeScript from here and then from the page, and some break on the page's TypeScript 7. With this
    // they find version 6 first.
    { env: { NODE_PATH: path.join(folder, "node_modules") } },
  );
}

async function oxlintIn(
  cwd: string,
  files: readonly string[],
): Promise<Answer> {
  // Oxlint looks for the program that knows the types beside our package.json, and it is in tools/.
  const folder = path.join(
    root,
    "tools/node_modules/@oxlint-tsgolint",
    `${process.platform}-${process.arch}`,
  );
  const program = process.platform === "win32" ? "tsgolint.exe" : "tsgolint";
  return runOver(
    process.execPath,
    [
      path.join(root, "tools/node_modules/oxlint/bin/oxlint"),
      "--type-aware",
      "--deny-warnings",
    ],
    files,
    { cwd, env: { OXLINT_TSGOLINT_PATH: path.join(folder, program) } },
  );
}

/**
 * Oxlint takes the tsconfig.json that is nearest to a file, and refuses one with `contentMappers`. The page's has to have it, for
 * the language server. So Oxlint gets a copy of the page with another one. The names in the copy are the same, and so are those
 * in what it reports.
 */
async function oxlintPage(files: readonly string[]): Promise<Answer> {
  const folder = mkdtempSync(path.join(tmpdir(), "opsfloor-oxlint-"));
  try {
    const page = (await everyFile()).filter(({ name }) =>
      name.startsWith("web/"),
    );
    for (const { name } of page) {
      cpSync(path.join(root, name), path.join(folder, name));
    }
    cpSync(
      path.join(root, "web/tsconfig.oxlint.json"),
      path.join(folder, "web/tsconfig.json"),
    );
    cpSync(
      path.join(root, ".oxlintrc.jsonc"),
      path.join(folder, ".oxlintrc.jsonc"),
    );
    // Windows lets everybody make a junction, and a link only some.
    symlinkSync(
      path.join(root, "web/node_modules"),
      path.join(folder, "web/node_modules"),
      "junction",
    );
    return await oxlintIn(folder, files);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

async function oxlint(files: readonly string[]): Promise<Answer> {
  const page = files.filter((name) => name.startsWith("web/"));
  const rest = files.filter((name) => !name.startsWith("web/"));
  const [first, second] = await Promise.all([
    oxlintPage(page),
    oxlintIn(root, rest),
  ]);
  return {
    status: first.status || second.status,
    output: first.output + second.output,
  };
}

/** Whether a Python file is a test. pyright holds every other one to its strictest. */
const pythonTest = /(?:^|\/)(?:test[-_][^/]*|stand_in)\.py$/u;

/** The path of a file, seen from tools/.cache. */
function up(name: string): string {
  return `../../${name}`;
}

async function pyright(files: readonly string[]): Promise<Answer> {
  // pyright passes over a folder whose name begins with a dot, unless its settings name it. So it gets settings that name each
  // file, and take the rest from ours.
  const cache = path.join(root, "tools/.cache");
  const folders = new Set(files.map((name) => up(path.posix.dirname(name))));
  const settings = {
    // A program imports the files that lie beside it.
    extraPaths: [...folders],
    extends: up("pyrightconfig.json"),
    include: files.map((name) => up(name)),
    strict: files
      .filter((name) => !pythonTest.test(name))
      .map((name) => up(name)),
  };
  mkdirSync(cache, { recursive: true });
  const file = path.join(cache, "pyrightconfig.json");
  writeFileSync(file, JSON.stringify(settings));
  const words = [
    "--warnings",
    "--pythonpath",
    pythonTool("python"),
    "--project",
    file,
  ];
  const answer = await node("tools/node_modules/pyright/index.js", words);
  // It ends with 0 when it finds none of the files that it was given.
  return answer.output.includes("No source files found")
    ? { ...answer, status: 1 }
    : answer;
}

async function generatedFiles(): Promise<Answer> {
  const old = outdated(await generated());
  const output = old.map(
    (name) => `${name} is not what the Rust types say. Run: npm run generate\n`,
  );
  return { status: old.length === 0 ? 0 : 1, output: output.join("") };
}

/** Finds files in a language that nothing here checks. */
export function uncheckedLanguages(files: readonly File[]): Answer {
  const unknown = files.filter(({ language }) => language === "unknown");
  const output = unknown.map(
    ({ name }) =>
      `${name}: No check reads this kind of file. docs/adr/0010-strict-but-sane-linting.md: a new language MUST bring its linter ` +
      "and its formatter in the same pull request. If it is no language, tools/files.ts MUST say so.\n",
  );
  return { status: unknown.length === 0 ? 0 : 1, output: output.join("") };
}

export const checks: readonly Check[] = [
  {
    name: "rust-lint",
    what: "Clippy, and the compiler's own warnings",
    languages: ["rust"],
    lane: "lint",
    run: async () =>
      run(
        "cargo",
        ["clippy", "--quiet", "--workspace", "--all-targets", "--locked"],
        lintTarget,
      ),
  },
  {
    name: "rust-docs",
    what: "What rustdoc says of the documentation, private items included",
    languages: ["rust"],
    lane: "lint",
    run: async () =>
      run(
        "cargo",
        [
          "doc",
          "--quiet",
          "--workspace",
          "--no-deps",
          "--document-private-items",
          "--locked",
        ],
        lintTarget,
      ),
  },
  {
    name: "rust-test",
    what: "The tests of every crate",
    languages: ["rust"],
    lane: "test",
    run: async () =>
      run("cargo", ["test", "--quiet", "--workspace", "--locked"]),
  },
  {
    name: "generated",
    what: "Whether the generated files are what the Rust types say",
    languages: ["rust"],
    lane: "test",
    run: generatedFiles,
  },
  {
    name: "tools-types",
    what: "TypeScript 7 over tools/",
    languages: ["typescript"],
    run: async () =>
      node("tools/node_modules/typescript/bin/tsc", ["-p", "tools"]),
  },
  {
    name: "tools-test",
    what: "The tests of the hook and of this command",
    languages: ["typescript"],
    run: async () => run(process.execPath, ["--test", "tools/tests/*.test.ts"]),
  },
  {
    name: "web-types",
    what: "TypeScript 7 over web/, its Vite settings and its tests",
    languages: ["typescript"],
    run: async (): Promise<Answer> => {
      const tsc = "web/node_modules/typescript/bin/tsc";
      const [page, vite, tests] = await Promise.all([
        // The word lets TypeScript start the package that turns a Svelte file into TypeScript.
        node(tsc, ["-p", "web", "--runExternalCode"]),
        node(tsc, ["-p", "web/tsconfig.node.json", "--noEmit"]),
        node(tsc, ["-p", "web/tests"]),
      ]);
      return {
        status: page.status || vite.status || tests.status,
        output: page.output + vite.output + tests.output,
      };
    },
  },
  {
    name: "web-svelte",
    what: "svelte-check: Types, markup, accessibility and CSS of the Svelte files",
    languages: ["svelte"],
    run: svelteCheck,
  },
  {
    name: "web-lint",
    what: "ESLint over the Svelte files, with Svelte's rules and those that need types",
    languages: ["svelte"],
    run: eslint,
  },
  {
    name: "web-build",
    what: "The page's build",
    languages: ["svelte"],
    run: buildPage,
  },
  {
    name: "web-test",
    what: "The page's tests",
    languages: ["svelte"],
    run: async () => npmScript("test"),
  },
  {
    name: "web-browser",
    what: "The page's tests in a real browser, which it downloads once",
    languages: ["svelte"],
    run: browserTests,
  },
  {
    name: "typescript-lint",
    what: "Oxlint over every TypeScript file, with the rules that need types",
    languages: ["typescript"],
    run: oxlint,
  },
  {
    name: "markdown-lint",
    what: "rumdl",
    languages: ["markdown"],
    run: async (files) =>
      runOver(
        pythonTool("rumdl"),
        ["check", "--no-cache", "--deny-config-warnings"],
        files,
      ),
  },
  {
    name: "toml-lint",
    what: "Tombi",
    languages: ["toml"],
    run: async (files) =>
      runOver(
        pythonTool("tombi"),
        ["lint", "--offline", "--no-cache", "--error-on-warnings"],
        files,
      ),
  },
  {
    name: "yaml-lint",
    what: "yamllint",
    languages: ["yaml"],
    run: async (files) => runOver(pythonTool("yamllint"), ["--strict"], files),
  },
  {
    name: "shell-lint",
    what: "ShellCheck",
    languages: ["shell"],
    run: async (files) =>
      runOver(pythonTool("shellcheck"), ["--external-sources"], files),
  },
  {
    name: "python-lint",
    what: "Ruff",
    languages: ["python"],
    run: async (files) =>
      runOver(pythonTool("ruff"), ["check", "--no-cache", "--quiet"], files),
  },
  {
    name: "python-types",
    what: "pyright, at its strictest",
    languages: ["python"],
    run: pyright,
  },
  {
    name: "sql-lint",
    what: "SQLFluff, for SQLite",
    languages: ["sql"],
    run: async (files) =>
      runOver(pythonTool("sqlfluff"), ["lint", "--encoding", "utf8"], files),
  },
  {
    name: "languages",
    what: "Whether each language in the repository has a check",
    run: async () => uncheckedLanguages(await everyFile()),
  },
];
