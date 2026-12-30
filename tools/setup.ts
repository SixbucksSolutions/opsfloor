// Sets up a fresh clone: `npm run setup`. It is safe to run again, and does then only what is left to do.
import { existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { allTools, install } from "./install.ts";
import { need, nodeNotice, root } from "./run.ts";

/** #0052 owns it. It installs the language servers, which agents use (ADR 0011). */
const languageServers = ".claude/skills/language-servers/install.py";

async function main(): Promise<void> {
  const notice = nodeNotice();
  if (notice !== undefined) {
    console.log(notice);
  }
  const installed = await install(allTools);
  console.log(
    installed.length === 0
      ? "Nothing to install: Every tool is there, at the version that the lock files name."
      : `Installed at the versions that the lock files name: ${installed.toSorted().join(", ")}.`,
  );

  await need("git", ["config", "core.hooksPath", ".githooks"]);
  console.log(
    "The hook is on: Each commit in this clone and its worktrees gets the team's format.",
  );

  if (existsSync(path.join(root, languageServers))) {
    // It says itself what it did. On Windows it installs none.
    process.stdout.write(await need("uv", ["run", languageServers]));
  } else {
    console.log(
      "No language servers yet: Their installer is not in the repository.",
    );
  }
  console.log("Done. `npm run check` runs every check.");
}

try {
  await main();
} catch (error) {
  console.error(
    `Failed: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exitCode = 1;
}
