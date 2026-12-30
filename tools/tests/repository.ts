// Makes throwaway repositories for the tests. Each has the tools of this one, so a commit in it runs the real hook.
import {
  cpSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { need, type Options, type Result, root, run } from "../run.ts";

/** What the hook needs, apart from the tools themselves. */
const copied = [
  ".gitattributes",
  ".githooks",
  ".gitignore",
  ".node-version",
  ".prettierrc.yaml",
  ".rumdl.toml",
  ".sqlfluff",
  "package.json",
  "ruff.toml",
  "rust-toolchain.toml",
  "rustfmt.toml",
  "tombi.toml",
];

const installedTools = ["tools/node_modules", "tools/.venv", "tools/.cache"];

/** Nothing of the person's own settings, nor of a commit that these tests run in. */
const environment: Readonly<Record<string, string>> = {
  GIT_AUTHOR_NAME: "Test",
  GIT_AUTHOR_EMAIL: "test@example.invalid",
  GIT_COMMITTER_NAME: "Test",
  GIT_COMMITTER_EMAIL: "test@example.invalid",
  GIT_CONFIG_NOSYSTEM: "1",
};

export class Repository {
  readonly folder: string;
  /** What each commit here said, for a test that fails. */
  readonly said: string[] = [];
  readonly #place: string;
  readonly #env: Readonly<Record<string, string>>;

  private constructor(place: string, folder: string) {
    this.#place = place;
    this.folder = folder;
    this.#env = {
      ...environment,
      GIT_CONFIG_GLOBAL: path.join(place, "no-settings"),
    };
  }

  static #empty(): Repository {
    const place = mkdtempSync(path.join(tmpdir(), "opsfloor-test-"));
    writeFileSync(path.join(place, "no-settings"), "");
    const made = new Repository(place, path.join(place, "one"));
    mkdirSync(made.folder);
    return made;
  }

  /** One with next to nothing in it, for tests that ask only git. */
  static async small(): Promise<Repository> {
    const made = Repository.#empty();
    made.write("tools/some.ts", "export {};\n");
    // No examples of hooks, which would be most of its files
    await made.git(
      "init",
      "--quiet",
      "--initial-branch",
      "main",
      "--template=",
    );
    await made.git("add", "--all");
    await made.git("commit", "--quiet", "--message", "Start");
    return made;
  }

  /** The same again in a place of its own. That is far faster than making it, since Windows takes long to start a program. */
  copy(): Repository {
    const made = Repository.#empty();
    cpSync(this.folder, made.folder, { recursive: true });
    return made;
  }

  static async create(withTools = true): Promise<Repository> {
    const made = Repository.#empty();
    for (const name of copied) {
      cpSync(path.join(root, name), path.join(made.folder, name), {
        recursive: true,
      });
    }
    made.addTools(withTools);
    await made.git("init", "--quiet", "--initial-branch", "main");
    await made.git("add", "--all");
    await made.git("commit", "--quiet", "--message", "Start");
    await made.git("config", "core.hooksPath", ".githooks");
    return made;
  }

  /** The tools' own files, and links to what is installed here, so that nothing is installed again. */
  addTools(withTools: boolean): void {
    cpSync(path.join(root, "tools"), path.join(this.folder, "tools"), {
      recursive: true,
      filter: (from) =>
        !installedTools.includes(
          path.relative(root, from).replaceAll("\\", "/"),
        ) && path.basename(from) !== "node_modules",
    });
    if (withTools) {
      this.linkTools();
    }
  }

  linkTools(): void {
    for (const name of installedTools) {
      // A junction is what Windows lets everybody make. Other systems pass over the word.
      symlinkSync(
        path.join(root, name),
        path.join(this.folder, name),
        "junction",
      );
    }
  }

  /** The same repository, seen from another worktree. */
  async worktree(withTools = true): Promise<Repository> {
    const other = new Repository(this.#place, path.join(this.#place, "two"));
    await this.git("worktree", "add", "--quiet", other.folder);
    if (withTools) {
      other.linkTools();
    }
    return other;
  }

  async git(...words: readonly string[]): Promise<string> {
    return (
      await need("git", words, { cwd: this.folder, env: this.#env })
    ).toString();
  }

  async tryGit(
    words: readonly string[],
    options: Options = {},
  ): Promise<Result> {
    return run("git", words, {
      cwd: this.folder,
      env: { ...this.#env, ...options.env },
    });
  }

  /** Commits, and gives what the hook said. */
  async commit(...words: readonly string[]): Promise<string> {
    const { output, status } = await this.tryGit([
      "commit",
      "--quiet",
      "--message",
      "Test",
      ...words,
    ]);
    this.said.push(output);
    if (status !== 0) {
      throw new Error(`The commit failed: ${output}`);
    }
    return output;
  }

  /** Runs the hook alone, for a test that holds the index: `git commit` would refuse before it comes to the hook. */
  async runHook(): Promise<string> {
    const { output } = await run(
      process.execPath,
      [path.join(this.folder, "tools/format-staged.ts")],
      { cwd: this.folder, env: this.#env },
    );
    this.said.push(output);
    return output;
  }

  /** A file as it is staged. */
  async staged(name: string): Promise<string> {
    return this.git("show", `:${name}`);
  }

  write(name: string, text: string): void {
    const file = path.join(this.folder, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }

  read(name: string): string {
    return readFileSync(path.join(this.folder, name), "utf8");
  }

  /** A file as the last commit has it. */
  async committed(name: string): Promise<string> {
    return this.git("show", `HEAD:${name}`);
  }

  async status(): Promise<string> {
    return this.git("status", "--porcelain");
  }

  remove(): void {
    // The links go first, so that nothing can follow one and take away the tools of this repository.
    for (const name of installedTools) {
      for (const folder of ["one", "two"]) {
        const place = path.join(this.#place, folder, name);
        if (
          lstatSync(place, { throwIfNoEntry: false })?.isSymbolicLink() === true
        ) {
          unlinkSync(place);
        }
      }
    }
    try {
      rmSync(this.#place, { recursive: true, force: true, maxRetries: 5 });
    } catch (error) {
      // On Windows a program can still hold a file. It lies in the system's own folder for such files, and harms nobody.
      console.error(`Left behind: ${String(error)}`);
    }
  }
}

// Git tells a hook where the repository is. Without this, a test that a hook runs would change that repository.
for (const name of Object.keys(process.env)) {
  if (name.startsWith("GIT_")) {
    // oxlint-disable-next-line typescript/no-dynamic-delete -- An environment variable is taken away in no other way
    delete process.env[name];
  }
}
