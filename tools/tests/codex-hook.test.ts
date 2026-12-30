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
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { setImmediate, setTimeout as sleep } from "node:timers/promises";
import { placeIn, type Settings, startBesideHook } from "../codex-hook.ts";
import { need, type Options, root, run } from "../run.ts";
import { Repository } from "./repository.ts";

const isWindows = process.platform === "win32";
const github = "https://github.com/SixbucksSolutions/opsfloor.git";
const built = Promise.resolve("opsfloor");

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
  const setUp = `$ErrorActionPreference = 'Stop'; Set-Variable HOME '${folder}' -Force; function Set-Clipboard { param([Parameter(ValueFromPipeline)]$Text) process { $Text } }; function cargo { New-Item -ItemType Directory -Force target\\by-hand\\release | Out-Null; Copy-Item ..\\made.exe target\\by-hand\\release\\opsfloor-codex-hook.exe; Write-Output ($args -join '|'); $global:LASTEXITCODE = 0 };`;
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

/** Starts, waits for the hook without a limit, and gives the one line that was said about it. */
async function start(more: Settings = {}): Promise<string | undefined> {
  const said: string[] = [];
  const ended = await startBesideHook(built, async (program) => program, {
    repository: repository.folder,
    home,
    build: async () => made,
    waitsFor: 1_000_000,
    say: (line) => {
      said.push(line);
    },
    ...more,
  });
  assert.equal(ended, "opsfloor");
  assert.ok(said.length <= 1, said.join("\n"));
  // A person reads it
  assert.match(said[0] ?? "Nothing", /^[A-Z][^\n]+$/u);
  return said[0];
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

  it("Does not wait for a build that hangs, and ends it with OpsFloor", async () => {
    const said: string[] = [];
    let stopped: AbortSignal | undefined;
    const isBuilding = Promise.withResolvers<string>();
    const hangs = async ({ signal }: Options): Promise<string> => {
      stopped = signal;
      isBuilding.resolve("opsfloor");
      return Promise.withResolvers<string>().promise;
    };
    const ended = await startBesideHook(
      isBuilding.promise,
      async () => stopped?.aborted,
      {
        repository: repository.folder,
        home,
        build: hangs,
        waitsFor: 1,
        say: (line) => {
          said.push(line);
        },
      },
    );
    assert.equal(ended, false);
    assert.equal(stopped?.aborted, true);
    assert.equal(said.length, 1);
    assert.match(said[0] ?? "", /takes longer/u);
    assertThere("old");
  });

  it("Says nothing more of the hook after Ctrl+C, which ends its build too", async () => {
    const said: string[] = [];
    const build = Promise.withResolvers<string>();
    const isBuilding = Promise.withResolvers<string>();
    await startBesideHook(
      isBuilding.promise,
      async () => {
        process.emit("SIGINT");
        build.reject(new Error("Cargo ended with 1"));
        // Long enough for everything that is ready to go on
        await setImmediate();
      },
      {
        repository: repository.folder,
        home,
        build: async () => {
          isBuilding.resolve("opsfloor");
          return build.promise;
        },
        waitsFor: 1,
        say: (line) => {
          said.push(line);
        },
      },
    );
    assert.equal(said.length, 1, said.join("\n"));
    assert.match(said[0] ?? "", /takes longer/u);
    assertThere("old");
  });

  it("Does not happen when OpsFloor cannot be built, and nothing changes then", async () => {
    const failed = Promise.reject(new Error("The page could not be built"));
    await assert.rejects(
      startBesideHook(failed, async () => assert.fail("It started"), {
        repository: repository.folder,
        home,
        build: async () => made,
      }),
      /The page could not be built/u,
    );
    assertThere("old");
  });
});

const setVariable = (name: string, value: string | undefined): void => {
  if (value === undefined) {
    // oxlint-disable-next-line typescript/no-dynamic-delete -- An environment variable is taken away in no other way
    delete process.env[name];
  } else {
    process.env[name] = value;
  }
};

/** Runs something with these in the environment, and without what the person who runs the test has there for Cargo's folders. */
async function withFolders<Given>(
  folders: Readonly<Record<string, string>>,
  work: () => Promise<Given>,
): Promise<Given> {
  const names = ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"];
  const own = names.map((name) => [name, process.env[name]] as const);
  for (const name of names) {
    setVariable(name, folders[name]);
  }
  try {
    return await work();
  } finally {
    for (const [name, value] of own) {
      setVariable(name, value);
    }
  }
}

const saying = (words: string): string =>
  `fn main() { println!("${words}"); }\n`;
const crate = (folder: string, name: string, main: string): void => {
  repository.write(
    `${folder}/Cargo.toml`,
    `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2024"\n`,
  );
  repository.write(`${folder}/src/main.rs`, main);
};
const reviewedNow = async (): Promise<void> => {
  await need("cargo", ["generate-lockfile", "--offline"], {
    cwd: repository.folder,
  });
  await repository.git("add", "--all");
  await commit();
  await repository.git("update-ref", "refs/remotes/origin/main", "HEAD");
};
const buildIn = async (folder: string, name: string): Promise<void> => {
  const words = ["build", "--release", "--locked", "--package", name];
  await need("cargo", words, { cwd: folder });
};
const runsAs = async (): Promise<string> =>
  (await need(place, [])).toString().trim();
/** Without this in the settings, the real one builds. */
const real = (): Settings => ({ repository: repository.folder, home });

/** Starts with the real build, waits for it without a limit, and gives what was said. */
async function startReal(opsFloor: Promise<string> = built): Promise<string> {
  const said: string[] = [];
  await startBesideHook(opsFloor, async () => 0, {
    ...real(),
    waitsFor: 1_000_000,
    say: (line) => {
      said.push(line);
    },
  });
  return said.join("\n");
}

/** Lets the build of the hook say that it started, and wait for a file. It waits for a minute at the most, also when the test is long gone. */
const waitsInBuild = (): { started: string; goOn: string } => {
  const started = path.join(home, "started");
  const goOn = path.join(home, "go-on");
  repository.write(
    "crates/opsfloor-codex-hook/build.rs",
    `fn main() {
      std::fs::write(${JSON.stringify(started)}, "").unwrap();
      for _ in 0..6000 {
        if std::path::Path::new(${JSON.stringify(goOn)}).exists() {
          break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
      }
    }\n`,
  );
  return { started, goOn };
};

/** Waits until something holds. The limit is only for a failure, which would otherwise never end. */
const waiting =
  (tooLong = AbortSignal.timeout(60_000)) =>
  async (holds: () => boolean): Promise<void> => {
    while (!holds()) {
      tooLong.throwIfAborted();
      await sleep(10);
    }
  };

/** A branch in another checkout builds its hook into a folder that main could use too. */
async function staysReviewed(shared: string): Promise<void> {
  await reviewedNow();
  const other = repository.copy();
  try {
    other.write("crates/opsfloor-codex-hook/src/main.rs", saying("branch"));
    const folder = path.join(repository.folder, "target");
    await withFolders({ [shared]: folder }, async () =>
      buildIn(other.folder, "opsfloor-codex-hook"),
    );
    // The first is told to build into main's own folder. The second is a setting of the person, which holds for both.
    const forBoth = shared === "CARGO_BUILD_BUILD_DIR";
    const said = await withFolders(
      forBoth ? { [shared]: folder } : {},
      async () => startReal(),
    );
    assert.match(said, /^Replaced /u);
    assert.equal(await runsAs(), "main");
  } finally {
    other.remove();
  }
}

describe("The real build", () => {
  beforeEach(() => {
    copyFileSync(
      path.join(root, "rust-toolchain.toml"),
      path.join(repository.folder, "rust-toolchain.toml"),
    );
    repository.write(".gitignore", "target/\n");
    repository.write(
      "Cargo.toml",
      '[workspace]\nmembers = ["crates/*"]\nresolver = "3"\n',
    );
    crate("crates/opsfloor-codex-hook", "opsfloor-codex-hook", saying("main"));
  });

  for (const shared of ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"]) {
    it(`Never takes what a branch in another checkout made, with a shared ${shared}`, async () => {
      await staysReviewed(shared);
    });
  }

  it("Is of main also when somebody goes to a branch and back meanwhile", async () => {
    const { started, goOn } = waitsInBuild();
    await reviewedNow();
    await repository.git("switch", "--quiet", "--create", "branch");
    repository.write(
      "crates/opsfloor-codex-hook/src/main.rs",
      saying("branch"),
    );
    await repository.git("add", "--all");
    await commit();
    await repository.git("switch", "--quiet", "main");
    const program = path.basename(place);
    const isBuilt = (): boolean =>
      ["target/for-codex/build", "target/for-codex", "target"].some((folder) =>
        existsSync(path.join(repository.folder, folder, "release", program)),
      );
    const until = waiting();
    // The hook is looked at once more after this, and by then the checkout is back
    const visit = async (): Promise<string> => {
      await until(() => existsSync(started));
      await repository.git("switch", "--quiet", "branch");
      writeFileSync(goOn, "");
      await until(isBuilt);
      await repository.git("switch", "--quiet", "main");
      return "opsfloor";
    };
    try {
      const said = await withFolders({}, async () => startReal(visit()));
      assert.match(said, /^Replaced /u);
    } finally {
      writeFileSync(goOn, "");
    }
    assert.equal(await runsAs(), "main");
  });

  it("Takes nothing that is not in the commit", async () => {
    const hook = "crates/opsfloor-codex-hook";
    const seen = 'if cfg!(seen) { "something else" } else { "main" }';
    repository.write(
      `${hook}/src/main.rs`,
      `fn main() { println!("{}", ${seen}); }\n`,
    );
    // git says nothing of these settings, and Cargo would take them from above the source
    repository.write(".gitignore", "target/\n.cargo/\n");
    await reviewedNow();
    repository.write(
      ".cargo/config.toml",
      '[build]\nrustflags = ["--cfg", "seen"]\n',
    );
    // Somebody left these where the source goes
    const left = `target/for-codex/source/${hook}`;
    repository.write(
      `${left}/build.rs`,
      'fn main() { println!("cargo::rustc-cfg=seen"); }\n',
    );
    repository.write(`${left}/src/main.rs`, saying("something else"));
    await withFolders({}, async () => startReal());
    assert.equal(await runsAs(), "main");
    assert.equal(
      existsSync(path.join(repository.folder, left, "build.rs")),
      false,
    );
    assert.equal(await repository.status(), "");
  });

  it("Is not held up for good by what a stopped start left locked", async () => {
    await reviewedNow();
    const lock = "target/for-codex/source-index.lock";
    repository.write(lock, "");
    const longAgo = new Date(Date.now() - 60_000);
    utimesSync(path.join(repository.folder, lock), longAgo, longAgo);
    await withFolders({}, async () => startReal());
    assert.equal(await runsAs(), "main");
  });

  it("Can hang without holding up OpsFloor's own, and goes on beside it", async () => {
    const { started, goOn } = waitsInBuild();
    crate("crates/opsfloor", "opsfloor", saying("OpsFloor"));
    await reviewedNow();
    const tooLong = AbortSignal.timeout(60_000);
    const until = waiting(tooLong);
    const opsFloor = async (): Promise<string> => {
      await until(() => existsSync(started));
      const { status } = await run(
        "cargo",
        ["build", "--release", "--locked", "--package", "opsfloor"],
        { cwd: repository.folder, signal: tooLong },
      );
      assert.equal(status, 0, "OpsFloor's build waited for the hook's");
      return "opsfloor";
    };
    const said: string[] = [];
    try {
      await withFolders({}, async () =>
        startBesideHook(
          opsFloor(),
          async () => {
            assert.equal(said.length, 1);
            assert.match(said[0] ?? "", /takes longer/u);
            writeFileSync(goOn, "");
            await until(() => said.length > 1);
          },
          {
            ...real(),
            waitsFor: 1,
            say: (line) => {
              said.push(line);
            },
          },
        ),
      );
    } finally {
      writeFileSync(goOn, "");
    }
    assert.match(said[1] ?? "", /^Replaced /u);
    assert.equal(await runsAs(), "main");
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
    // As Cargo gets it: the quotes around the folder are TOML's
    assert.match(
      await says(command("cargo build")),
      /--target-dir\|target\/by-hand\|--config\|build\.build-dir='target\/by-hand'/u,
    );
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
    const check = command("JSON.parse");
    assert.match(await says(check), /^The file is fine/u);
    const broken = {
      "A comma too many": whole.replace(/\}\s*$/u, ",}"),
      "A comment": `// Mine\n${whole}`,
      "Single quotes": whole.replaceAll('"', "'"),
      Nothing: "",
    };
    for (const [name, words] of Object.entries(broken)) {
      writeFileSync(file, words);
      assert.match(await says(check), /^The file is not fine: ./u, name);
    }
    rmSync(file);
    assert.match(await says(check), /^The file is not fine: ENOENT/u);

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
