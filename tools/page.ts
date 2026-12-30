// Builds the page into web/dist, from where Cargo puts it into the program.
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
} from "node:fs";
import path from "node:path";
import { npmCommand } from "./install.ts";
import { type Result, root, run } from "./run.ts";

const web = path.join(root, "web");

/** What is in a folder and all below it. It is the same for two builds of the same page, whenever they were made. */
function contents(folder: string): string {
  if (!existsSync(folder)) {
    return "";
  }
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name));
  return JSON.stringify(
    files
      .toSorted()
      .map((file) => [
        path.relative(folder, file),
        readFileSync(file, "base64"),
      ]),
  );
}

/**
 * Builds the page. What is in web/dist already is touched only when it differs. So Cargo has nothing to do when the page is the same, and on
 * Windows a second start does not try to replace the program that runs.
 */
export async function buildPage(): Promise<Result> {
  // Beside web/dist, since a folder can be moved only on the same disk. Git and the checks leave node_modules alone.
  const place = path.join(web, "node_modules/.opsfloor-page");
  mkdirSync(place, { recursive: true });
  const folder = mkdtempSync(path.join(place, "build-"));
  try {
    const [program, ...words] = npmCommand();
    const made = path.join(folder, "dist");
    const built = await run(
      program,
      [
        ...words,
        "run",
        "--silent",
        "build",
        "--",
        "--outDir",
        made,
        "--emptyOutDir",
        "--bypass-lock",
      ],
      { cwd: web },
    );
    const dist = path.join(web, "dist");
    if (built.status === 0 && contents(made) !== contents(dist)) {
      rmSync(dist, { recursive: true, force: true });
      renameSync(made, dist);
    }
    return built;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
