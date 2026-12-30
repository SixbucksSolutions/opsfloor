// The pre-commit hook, in throwaway repositories: what is committed, what is left on disk, and what it says.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  chmodSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";
import { describe, it } from "node:test";
import { Repository } from "./repository.ts";

const bad = "export const  a = {b:1}\n";
const good = "export const a = { b: 1 };\n";

async function within(
  work: (repository: Repository) => Promise<void>,
): Promise<void> {
  const repository = await Repository.create();
  try {
    await work(repository);
  } catch (error) {
    // The reason is most often in what the hook said.
    throw new Error(
      `${error instanceof Error ? error.message : String(error)}\nThe hook said: ${repository.said.join("---\n") || "Nothing"}`,
      { cause: error },
    );
  } finally {
    repository.remove();
  }
}

/** One comparison of the commit and the disk, so that a failure shows which of the two is wrong, and for which file. */
async function assertBoth(
  repository: Repository,
  name: string,
  wanted: string,
): Promise<void> {
  assert.deepEqual(
    {
      name,
      committed: await repository.committed(name),
      onDisk: repository.read(name),
    },
    { name, committed: wanted, onDisk: wanted },
  );
}

/** Keeps a file from being replaced, as a virus scanner does on Windows. Gives what lets it go. */
async function hold(file: string): Promise<() => void> {
  if (process.platform !== "win32") {
    const folder = path.dirname(file);
    chmodSync(folder, 0o555);
    return () => {
      chmodSync(folder, 0o755);
    };
  }
  const script =
    "$f = [IO.File]::Open($env:HELD, 'Open', 'Read', 'Read'); 'Held'; [Console]::In.ReadLine(); $f.Close()";
  const holder = spawn(
    "powershell.exe",
    ["-NoProfile", "-NonInteractive", "-Command", script],
    { env: { ...process.env, HELD: file }, windowsHide: true },
  );
  await once(holder.stdout, "data");
  return () => {
    holder.stdin.end("\n");
  };
}

/** A file that is staged, and the lock that another program holds on the index. */
async function stagedWithLock(
  repository: Repository,
): Promise<{ lock: string }> {
  repository.write("a.ts", bad);
  await repository.git("add", "--all");
  const lock = path.join(repository.folder, ".git/index.lock");
  writeFileSync(lock, "", { flag: "wx" });
  return { lock };
}

describe("The hook", { concurrency: true }, () => {
  it("Formats each language in the commit and on disk", async () => {
    await within(async (repository) => {
      const texts = [
        ["a.ts", bad, good],
        ["a.rs", "fn  main( ){}\n", "fn main() {}\n"],
        ["a.svelte", "<p   >{ a }</p>\n", "<p>{a}</p>\n"],
        ["a.json", '{"a":1}\n', '{ "a": 1 }\n'],
        ["a.yaml", "a:   1\n", "a: 1\n"],
        ["a.md", "# A\n\n\n\nText\n", "# A\n\nText\n"],
        ["a.toml", "a=1\n", "a = 1\n"],
        [
          "a.sh",
          "#!/bin/sh\nif true; then\n  true\nfi\n",
          "#!/bin/sh\nif true; then\n\ttrue\nfi\n",
        ],
        ["a.py", "a=1\n", "a = 1\n"],
        ["a.sql", "select a  from t;\n", "select a from t;\n"],
      ] as const;
      for (const [name, text] of texts) {
        repository.write(name, text);
      }
      await repository.git("add", "--all");
      const said = await repository.commit();
      for (const [name, , wanted] of texts) {
        await assertBoth(repository, name, wanted);
        assert.match(said, new RegExp(`^Formatted: ${name}$`, "mu"));
      }
      assert.equal(await repository.status(), "");
    });
  });

  it("Leaves alone what is not staged", async () => {
    await within(async (repository) => {
      repository.write("half.ts", bad);
      await repository.git("add", "half.ts");
      const onDisk = `${bad}export const  later=2\n`;
      repository.write("half.ts", onDisk);
      repository.write("other.ts", bad);
      const said = await repository.commit();
      assert.equal(await repository.committed("half.ts"), good);
      assert.equal(repository.read("half.ts"), onDisk);
      assert.equal(repository.read("other.ts"), bad);
      assert.equal(await repository.status(), " M half.ts\n?? other.ts\n");
      assert.match(said, /what is staged alone/u);
    });
  });

  it("Commits a file that does not parse as it is, and says so", async () => {
    await within(async (repository) => {
      repository.write("broken.ts", "export const = ;\n");
      repository.write("fine.ts", bad);
      await repository.git("add", "--all");
      const said = await repository.commit();
      assert.equal(
        await repository.committed("broken.ts"),
        "export const = ;\n",
      );
      assert.equal(await repository.committed("fine.ts"), good);
      assert.match(
        said,
        /^Committed as it is, since it was not formatted: broken\.ts: /mu,
      );
    });
  });

  it("Formats the commit when a file on disk is held, and says so", async () => {
    await within(async (repository) => {
      repository.write("held/a.ts", bad);
      repository.write("free.ts", bad);
      await repository.git("add", "--all");
      const release = await hold(path.join(repository.folder, "held/a.ts"));
      try {
        const said = await repository.commit("held/a.ts");
        assert.equal(await repository.committed("held/a.ts"), good);
        assert.equal(repository.read("held/a.ts"), bad);
        assert.match(
          said,
          /^Formatted: held\/a\.ts \(.* could not be written: /mu,
        );
        // The new text is not left behind as a staged change.
        assert.equal(await repository.status(), "A  free.ts\n M held/a.ts\n");
      } finally {
        release();
      }
    });
  });

  it("Waits for a file that is held for a moment", async () => {
    await within(async (repository) => {
      repository.write("held/a.ts", bad);
      repository.write("free.ts", bad);
      await repository.git("add", "--all");
      const release = await hold(path.join(repository.folder, "held/a.ts"));
      const letGo = setTimeout(release, 700);
      try {
        await repository.commit();
      } finally {
        clearTimeout(letGo);
        release();
      }
      await assertBoth(repository, "held/a.ts", good);
      await assertBoth(repository, "free.ts", good);
      assert.equal(await repository.status(), "");
    });
  });

  it("Waits when another program holds the index for a moment", async () => {
    await within(async (repository) => {
      const { lock } = await stagedWithLock(repository);
      const letGo = setTimeout(() => {
        rmSync(lock);
      }, 700);
      try {
        await repository.runHook();
      } finally {
        clearTimeout(letGo);
        rmSync(lock, { force: true });
      }
      assert.equal(await repository.staged("a.ts"), good);
      assert.equal(repository.read("a.ts"), good);
    });
  });

  it("Says so when another program keeps the index", async () => {
    await within(async (repository) => {
      const { lock } = await stagedWithLock(repository);
      const said = await repository.runHook();
      rmSync(lock);
      assert.match(
        said,
        /^Committed as it is, since it could not be staged: a\.ts: .*index\.lock/mu,
      );
      assert.equal(await repository.staged("a.ts"), bad);
      assert.equal(repository.read("a.ts"), bad);
    });
  });

  it("Commits a file that is not UTF-8 as it is, and says so", async () => {
    await within(async (repository) => {
      const latin1 = Buffer.from('export const  a = "caf\u00E9"\n', "latin1");
      const file = path.join(repository.folder, "a.ts");
      writeFileSync(file, latin1);
      await repository.git("add", "--all");
      const said = await repository.commit();
      assert.match(said, /was not formatted: a\.ts: It is not UTF-8$/mu);
      assert.deepEqual(readFileSync(file), latin1);
      assert.equal(await repository.status(), "");
    });
  });

  it(
    "Keeps the mode of a file on disk",
    { skip: process.platform === "win32" && "Windows has no such modes" },
    async () => {
      await within(async (repository) => {
        const file = path.join(repository.folder, "a.ts");
        repository.write("a.ts", bad);
        await repository.git("add", "--all");
        chmodSync(file, 0o775);
        await repository.commit();
        await assertBoth(repository, "a.ts", good);
        assert.equal(statSync(file).mode % 0o1_0000, 0o775);
        assert.equal(await repository.status(), " M a.ts\n");
      });
    },
  );

  it("Writes a text that several files share once", async () => {
    await within(async (repository) => {
      const names = ["a.ts", "b.ts", "c.ts", "d.ts"];
      for (const name of names) {
        repository.write(name, bad);
      }
      await repository.git("add", "--all");
      // Git notes there each program of its own that starts.
      const trace = path.join(repository.folder, ".git/trace");
      const { output } = await repository.tryGit(
        ["commit", "--quiet", "--message", "Test"],
        { env: { GIT_TRACE: trace } },
      );
      repository.said.push(output);
      for (const name of names) {
        await assertBoth(repository, name, good);
      }
      const writes = readFileSync(trace, "utf8").match(/hash-object -w/gu);
      assert.equal(writes?.length, 1);
    });
  });

  it("Takes names with spaces, quotes and other letters", async () => {
    await within(async (repository) => {
      const names = ["a file.ts", "it's.ts", "größe/日本.ts", "-n.ts"];
      for (const name of names) {
        repository.write(name, bad);
      }
      await repository.git("add", "--all");
      await repository.commit();
      for (const name of names) {
        await assertBoth(repository, name, good);
      }
      assert.equal(await repository.status(), "");
    });
  });

  it("Keeps the right to run, renames, deletions, links and submodules", async () => {
    await within(async (repository) => {
      const script = "#!/bin/sh\nif true; then\n  true\nfi\n";
      repository.write("run.sh", script);
      repository.write("old.ts", good);
      repository.write("gone.ts", good);
      await repository.git("add", "--all");
      await repository.git("update-index", "--chmod=+x", "run.sh");
      if (process.platform !== "win32") {
        chmodSync(path.join(repository.folder, "run.sh"), 0o755);
        symlinkSync("new.ts", path.join(repository.folder, "link.ts"));
        await repository.git("add", "link.ts");
      }
      await repository.commit();
      await repository.git("mv", "old.ts", "new.ts");
      repository.write("new.ts", `${good}${bad.replace("a", "c")}`);
      await repository.git("rm", "--quiet", "gone.ts");
      const inner = path.join(repository.folder, "inner");
      mkdirSync(inner);
      await repository.git("init", "--quiet", "inner");
      await repository.git(
        "-C",
        "inner",
        "commit",
        "--quiet",
        "--allow-empty",
        "--message",
        "Inner",
      );
      const head = (
        await repository.git("-C", "inner", "rev-parse", "HEAD")
      ).trim();
      await repository.git(
        "update-index",
        "--add",
        "--cacheinfo",
        `160000,${head},inner`,
      );
      await repository.git("add", "new.ts");
      await repository.commit();
      const tree = await repository.git("ls-tree", "HEAD");
      assert.match(tree, /^100755 blob \w+\trun\.sh$/mu);
      assert.match(tree, /^160000 commit \w+\tinner$/mu);
      assert.doesNotMatch(tree, /gone\.ts|old\.ts/u);
      assert.equal(
        await repository.committed("new.ts"),
        `${good}${good.replace("a", "c")}`,
      );
      assert.equal(await repository.status(), "");
    });
  });

  it("Leaves a recording and the ends of line of a Windows file alone", async () => {
    await within(async (repository) => {
      repository.write("crates/x/recordings/a.json", '{"a":1}');
      repository.write("run.cmd", "@echo  off\r\n");
      await repository.git("add", "--all");
      assert.equal(await repository.commit(), "");
      assert.equal(
        await repository.committed("crates/x/recordings/a.json"),
        '{"a":1}',
      );
      assert.equal(repository.read("run.cmd"), "@echo  off\r\n");
    });
  });

  it("Works in a worktree, and writes nothing in the first one", async () => {
    await within(async (repository) => {
      const other = await repository.worktree();
      other.write("a.ts", bad);
      await other.git("add", "a.ts");
      await other.commit();
      await assertBoth(other, "a.ts", good);
      assert.equal(await other.status(), "");
      assert.equal(await repository.status(), "");
    });
  });

  it("Leaves nothing staged after a commit of all or of one file", async () => {
    await within(async (repository) => {
      repository.write("a.ts", good);
      repository.write("b.ts", good);
      await repository.git("add", "--all");
      await repository.commit();
      repository.write("a.ts", bad.replace("1", "2"));
      await repository.commit("--all");
      assert.equal(await repository.committed("a.ts"), good.replace("1", "2"));
      assert.equal(await repository.status(), "");
      repository.write("a.ts", bad);
      repository.write("b.ts", bad.replace("1", "3"));
      await repository.git("add", "b.ts");
      await repository.commit("a.ts");
      assert.equal(await repository.committed("a.ts"), good);
      // The other staged file is still staged, just as it was.
      assert.equal(await repository.status(), "M  b.ts\n");
    });
  });

  it("Lets the commit through when its tools cannot be installed", async () => {
    const repository = await Repository.create(false);
    try {
      repository.write("a.ts", bad);
      await repository.git("add", "a.ts");
      const env = {
        // Nothing listens there, and an empty cache has nothing to give.
        npm_config_registry: "http://127.0.0.1:9",
        npm_config_cache: path.join(repository.folder, "../cache"),
        npm_config_fetch_retries: "0",
      };
      const { output, status } = await repository.tryGit(
        ["commit", "--message", "Test"],
        { env },
      );
      assert.equal(status, 0);
      assert.equal(await repository.committed("a.ts"), bad);
      assert.match(output, /its formatter could not be installed: a\.ts/u);
    } finally {
      repository.remove();
    }
  });
});
