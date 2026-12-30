// When the program that Codex runs is replaced, and when it is not. Everything is in throwaway folders: the checkout and the person's home.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  accessSync,
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { keepHookUpToDate, placeIn, type Settings } from "../codex-hook.ts";
import { need, type Options } from "../run.ts";
import { Repository } from "./repository.ts";

const isWindows = process.platform === "win32";
const github = "https://github.com/SixbucksSolutions/opsfloor.git";
const built = Promise.resolve();

type Build = NonNullable<Settings["build"]>;

const mustNotBuild: Build = async () => assert.fail("It was built");
const cannotBuild: Build = async () => {
  throw new Error("error: No such crate");
};

/** Runs a command of the document in a home of its own, with a Cargo that only makes the file, and a clipboard that writes to the output. */
async function powershell(
  shell: string,
  folder: string,
  words: string,
): Promise<string> {
  const setUp = `$ErrorActionPreference = 'Stop'; Set-Variable HOME '${folder}' -Force; function Set-Clipboard { param([Parameter(ValueFromPipeline)]$Text) process { $Text } }; function cargo { New-Item -ItemType Directory -Force target\\release | Out-Null; Copy-Item ..\\made.exe target\\release\\opsfloor-codex-hook.exe; $global:LASTEXITCODE = 0 };`;
  const output = await need(
    shell,
    ["-NoProfile", "-NonInteractive", "-Command", `${setUp} ${words}`],
    { cwd: folder },
  );
  return output.toString();
}

/** What each test gets a copy of. */
let template: Repository;
let repository: Repository;
let home: string;
let place: string;
/** What the build gives. */
let made: string;

before(async () => {
  template = await Repository.small();
  await template.git("remote", "add", "origin", github);
  await template.git("update-ref", "refs/remotes/origin/main", "HEAD");
});

after(() => {
  template.remove();
});

beforeEach(() => {
  repository = template.copy();
  home = mkdtempSync(path.join(tmpdir(), "opsfloor-home-"));
  place = placeIn(home);
  mkdirSync(path.dirname(place), { recursive: true });
  writeFileSync(place, "old");
  made = path.join(home, "made");
  writeFileSync(made, "new");
});

afterEach(() => {
  repository.remove();
  rmSync(home, { recursive: true, force: true, maxRetries: 5 });
});

async function start(
  more: Settings = {},
  opsFloor: Promise<unknown> = built,
): Promise<string | undefined> {
  const said = await keepHookUpToDate(opsFloor, {
    repository: repository.folder,
    home,
    build: async () => made,
    ...more,
  });
  // A person reads it
  assert.match(said ?? "Nothing", /^[A-Z][^\n]+$/u);
  return said;
}

/** What stands at the place, and that nothing else is in its folder, nor in the home. */
function assertThere(wanted: string): void {
  assert.equal(readFileSync(place, "utf8"), wanted);
  assert.deepEqual(readdirSync(path.dirname(place)), [path.basename(place)]);
  assert.deepEqual(readdirSync(home).toSorted(), [".opsfloor", "made"]);
}

const commit = async (): Promise<string> =>
  repository.git(
    "commit",
    "--quiet",
    "--no-verify",
    "--allow-empty",
    "--message",
    "More",
  );

const movesTheCheckout: Build = async () => {
  await commit();
  await repository.git("update-ref", "refs/remotes/origin/main", "HEAD");
  return made;
};

describe("The hook's program for Codex", () => {
  it("Is replaced by that of main, and a start after that has nothing to do", async () => {
    assert.match((await start()) ?? "", /^Replaced /u);
    assertThere("new");
    // Throws when nobody can run it
    accessSync(place, constants.X_OK);
    const { mtimeMs } = statSync(place);
    assert.equal(await start(), undefined);
    assert.equal(statSync(place).mtimeMs, mtimeMs);
  });

  it("Is replaced too while GitHub's main is further on", async () => {
    await commit();
    await repository.git("update-ref", "refs/remotes/origin/main", "HEAD");
    await repository.git("reset", "--quiet", "--hard", "HEAD~1");
    assert.match((await start()) ?? "", /^Replaced /u);
    assertThere("new");
  });

  it("Never gets there by itself, and nothing is built for it", async () => {
    rmSync(path.join(home, ".opsfloor"), { recursive: true });
    assert.equal(await start({ build: mustNotBuild }), undefined);
    assert.deepEqual(readdirSync(home), ["made"]);
  });

  it("Does not come back when it is taken out during the build", async () => {
    const build: Build = async () => {
      rmSync(place);
      return made;
    };
    assert.equal(await start({ build }), undefined);
    assert.deepEqual(readdirSync(path.dirname(place)), []);
  });
});

type Prepare = () => Promise<Settings>;

describe("Code that nobody may have reviewed", () => {
  const cases: Readonly<Record<string, readonly [RegExp, Prepare]>> = {
    "In a worktree": [
      /a worktree/u,
      async (): Promise<Settings> => ({
        repository: (await repository.worktree(false)).folder,
      }),
    ],
    "On another branch": [
      /not on main/u,
      async (): Promise<Settings> => {
        await repository.git("switch", "--quiet", "--create", "other");
        return {};
      },
    ],
    "On no branch": [
      /not on main/u,
      async (): Promise<Settings> => {
        await repository.git("switch", "--quiet", "--detach");
        return {};
      },
    ],
    "With a change that is not committed": [
      /not committed/u,
      async (): Promise<Settings> => {
        repository.write("tools/some.ts", "// Changed\n");
        return {};
      },
    ],
    "With a new file that git was told not to show": [
      /not committed/u,
      async (): Promise<Settings> => {
        await repository.git("config", "status.showUntrackedFiles", "no");
        repository.write("crates/new/build.rs", "fn main() {}\n");
        return {};
      },
    ],
    "With a commit that is not on GitHub's main": [
      /not on GitHub's main/u,
      async (): Promise<Settings> => {
        await commit();
        return {};
      },
    ],
    "Without any word of GitHub's main": [
      /not on GitHub's main/u,
      async (): Promise<Settings> => {
        await repository.git("update-ref", "-d", "refs/remotes/origin/main");
        return {};
      },
    ],
    "In a copy of another checkout": [
      /does not come from/u,
      async (): Promise<Settings> => {
        await repository.git("remote", "set-url", "origin", "../opsfloor");
        return {};
      },
    ],
    "From somebody else's GitHub": [
      /does not come from/u,
      async (): Promise<Settings> => {
        const other = github.replace("SixbucksSolutions", "somebody");
        await repository.git("remote", "set-url", "origin", other);
        return {};
      },
    ],
    "In a folder of another repository": [
      /only a part/u,
      async (): Promise<Settings> => ({
        repository: path.join(repository.folder, "tools"),
      }),
    ],
    "In a folder without git": [
      /git cannot say/u,
      async (): Promise<Settings> => ({ repository: home }),
    ],
  };
  for (const [name, [why, prepare]] of Object.entries(cases)) {
    it(`${name} is not even built`, async () => {
      const settings = await prepare();
      const said = (await start({ ...settings, build: mustNotBuild })) ?? "";
      assert.match(said, /stays as it is/u);
      assert.match(said, why);
      assertThere("old");
    });
  }

  it("Can come into the checkout during the build", async () => {
    assert.match(
      (await start({ build: movesTheCheckout })) ?? "",
      /changed during the build/u,
    );
    assertThere("old");
  });
});

describe("OpsFloor's start", () => {
  it("Goes on when the hook cannot be built", async () => {
    const said = await start({ build: cannotBuild });
    assert.match(said ?? "", /No such crate/u);
    assertThere("old");
  });

  it("Does not wait for a build that hangs, and stops it", async () => {
    let stopped: AbortSignal | undefined;
    const opsFloor = Promise.withResolvers<unknown>();
    const build = async ({ signal }: Options): Promise<string> => {
      stopped = signal;
      opsFloor.resolve("Built");
      // It never ends
      return Promise.withResolvers<string>().promise;
    };
    const said = await start({ build, waitsFor: 1 }, opsFloor.promise);
    assert.match(said ?? "", /too long/u);
    assert.equal(stopped?.aborted, true);
    assertThere("old");
  });

  it("Changes nothing when OpsFloor itself cannot be built", async () => {
    const failed = Promise.reject(new Error("The page could not be built"));
    assert.equal(await start({}, failed), undefined);
    assertThere("old");
  });
});

describe("On the disk", () => {
  it("A program that runs is replaced, or stays whole where the system does not let it go", async () => {
    copyFileSync(process.execPath, place);
    const old = statSync(place).size;
    const runs = spawn(place, [
      "--eval",
      "console.log('Runs'); process.stdin.resume()",
    ]);
    const ended = once(runs, "exit");
    try {
      await once(runs.stdout, "data");
      const said = (await start()) ?? "";
      if (isWindows) {
        assert.match(said, /in use right now/u);
        assert.equal(statSync(place).size, old);
        assert.deepEqual(readdirSync(path.dirname(place)), [
          path.basename(place),
        ]);
      } else {
        assert.match(said, /^Replaced /u);
        assertThere("new");
      }
    } finally {
      runs.stdin.end();
      await ended;
    }
    if (isWindows) {
      assert.match((await start()) ?? "", /^Replaced /u);
      assertThere("new");
    }
  });

  it("What a stopped start left behind goes with the next one", async () => {
    const gone = spawn(process.execPath, ["--version"]);
    await once(gone, "exit");
    writeFileSync(`${place}.${gone.pid}.new`, "half of i");
    assert.match((await start()) ?? "", /^Replaced /u);
    assertThere("new");
    // One that is at work right now keeps its file
    const parallel = `${place}.${process.ppid}.new`;
    writeFileSync(parallel, "half of i");
    assert.equal(await start(), undefined);
    assert.ok(existsSync(parallel));
  });
});

describe("The commands in docs/codex-hook.md", { skip: !isWindows }, () => {
  const text = readFileSync(
    path.join(import.meta.dirname, "../../docs/codex-hook.md"),
    "utf8",
  );
  const commands = [
    ...text.matchAll(/^ *```powershell\n(?<command>.*?)\n *```$/gmsu),
  ].map(({ groups }) => groups?.["command"]?.trim() ?? "");
  const command = (part: string, without = "no such word"): string => {
    const found = commands.filter(
      (one) => one.includes(part) && !one.includes(without),
    );
    assert.equal(found.length, 1, part);
    return found[0] ?? "";
  };

  const tryAll = async (shell: string): Promise<void> => {
    const folder = path.join(home, "somebody");
    mkdirSync(folder);
    writeFileSync(path.join(home, "made.exe"), "new");
    const says = async (words: string): Promise<string> =>
      powershell(shell, folder, words);
    const there = placeIn(folder);
    await says(command("cargo build"));
    assert.equal(readFileSync(there, "utf8"), "new");

    const entry = { type: "command", command: there, timeout: 5 };
    const group = [{ hooks: [entry] }];
    const hooks = {
      PermissionRequest: group,
      UserPromptSubmit: group,
      SubagentStart: group,
    };
    const whole = await says(command("PermissionRequest"));
    assert.deepEqual(JSON.parse(whole), { hooks });
    const alone = await says(command("Set-Clipboard", "PermissionRequest"));
    assert.deepEqual(JSON.parse(alone), group[0]);

    mkdirSync(path.join(folder, ".codex"));
    const file = path.join(folder, ".codex/hooks.json");
    writeFileSync(file, whole);
    const check = command("ConvertFrom-Json");
    assert.match(await says(check), /The file is fine/u);
    writeFileSync(file, whole.replace("[", ""));
    await assert.rejects(says(check));

    const notes = path.join(folder, ".opsfloor/codex-hook");
    mkdirSync(notes);
    writeFileSync(path.join(notes, "1.turn.note"), "");
    assert.match(await says(command("Get-ChildItem")), /1\.turn\.note/u);
    await says(command("Remove-Item"));
    assert.deepEqual(readdirSync(path.join(folder, ".opsfloor")), ["bin"]);
    assert.deepEqual(readdirSync(path.dirname(there)), []);
  };

  for (const shell of ["powershell.exe", "pwsh.exe"]) {
    it(`Do what they say in ${shell}`, async () => {
      await tryAll(shell);
    });
  }
});
