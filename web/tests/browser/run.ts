// Runs the tests of the page in a real browser: `npm run test:browser`.
//
// It ends with 75 when no browser can run here, so that `npm run check` can say that the tests were skipped, and why.
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";

// Playwright reads it when it is imported. 0 stands for its own folder in node_modules.
process.env["PLAYWRIGHT_BROWSERS_PATH"] = "0";
const { download, launch } = await import("./browser.ts");

const web = path.resolve(import.meta.dirname, "../..");

function whyNot(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  const missing = /error while loading shared libraries: .*/u.exec(text)?.[0];
  return missing === undefined
    ? text
    : `${missing}\nThis installs what it needs: web/tests/browser/install-libraries.sh --install`;
}

/** Gives what is in the way of a browser, or nothing. */
async function obstacle(): Promise<string | undefined> {
  try {
    download();
    const browser = await launch();
    await browser.close();
    return undefined;
  } catch (error) {
    return whyNot(error);
  }
}

function runTests(): number {
  const { status } = spawnSync(
    process.execPath,
    [
      path.join(web, "node_modules/vitest/vitest.mjs"),
      "run",
      "--config",
      "tests/browser/vitest.config.ts",
      ...process.argv.slice(2),
    ],
    { cwd: web, stdio: "inherit" },
  );
  return status ?? 1;
}

const found = await obstacle();
if (found === undefined) {
  process.exitCode = runTests();
} else {
  console.log(`No browser runs here: ${found}`);
  process.exitCode = 75;
}
