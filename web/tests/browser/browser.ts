// The browser of the tests: Playwright's Chrome without a window, at the version that belongs to playwright-core in the lock file.
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { type Browser, chromium } from "playwright-core";

const web = path.resolve(import.meta.dirname, "../..");

/**
 * Downloads the browser from its maker's server, unless it is there. It goes into node_modules, so each checkout has the version of its lock
 * file, and nothing lands in the home folder.
 */
export function download(): void {
  const { status, error } = spawnSync(
    process.execPath,
    [
      path.join(web, "node_modules/playwright-core/cli.js"),
      "install",
      "chromium-headless-shell",
    ],
    { stdio: "inherit" },
  );
  if (status !== 0) {
    throw new Error(
      `The browser could not be downloaded: ${error?.message ?? `status ${status}`}`,
    );
  }
}

/** Starts it. OPSFLOOR_BROWSER_LIBRARIES names the folder that `install-libraries.sh --into` made, if the computer itself lacks them. */
export async function launch(): Promise<Browser> {
  const { env } = process;
  const libraries = env["OPSFLOOR_BROWSER_LIBRARIES"] ?? "";
  return chromium.launch({
    env:
      libraries === ""
        ? env
        : {
            ...env,
            LD_LIBRARY_PATH: path.join(libraries, "lib"),
            FONTCONFIG_FILE: path.join(libraries, "fonts.conf"),
          },
  });
}
