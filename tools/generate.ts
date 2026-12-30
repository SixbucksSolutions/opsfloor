// Makes the files that are generated from the Rust types: the API's description, the page's types and the made-up events that
// the page is built against. `npm run generate` writes them. The check makes them too, compares, and writes nothing.
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { languageOf } from "./files.ts";
import { formatText, formatterOf } from "./format.ts";
import { install } from "./install.ts";
import { need, root } from "./run.ts";

/** Writes openapi.json and fake-events.json into a folder. */
export type Describe = (folder: string) => Promise<unknown>;

const describeRust: Describe = async (folder) =>
  need("cargo", [
    "run",
    "--quiet",
    "--locked",
    "-p",
    "opsfloor-core",
    "--example",
    "describe",
    "--",
    folder,
  ]);

const header =
  "// Generated from the Rust types by `npm run generate`. Changes made by hand are lost.\n";

const openapiTypescript =
  "tools/typescript6/node_modules/openapi-typescript/bin/cli.js";

async function pageTypes(folder: string): Promise<Buffer> {
  const types = path.join(folder, "types.ts");
  await need(process.execPath, [
    path.join(root, openapiTypescript),
    path.join(folder, "openapi.json"),
    "--output",
    types,
    // The page reads what the API sends, and changes none of it.
    "--immutable",
    // `import type { Agent } from "./api/types.ts"`, and not `components["schemas"]["Agent"]`.
    "--root-types",
    "--root-types-no-schema-prefix",
    "--root-types-keep-casing",
  ]);
  return Buffer.concat([Buffer.from(header), readFileSync(types)]);
}

/** The made-up events as TypeScript, so that TypeScript proves that they are what the types say. */
function fakeEvents(folder: string): Buffer {
  const events = readFileSync(path.join(folder, "fake-events.json"));
  return Buffer.from(`${header}
import type { Event } from "./types.ts";

/** What a page gets that is open from the start of the made-up story, and how long after the start each event comes. */
export const fakeEvents: readonly {
  readonly after_ms: number;
  readonly event: Event;
}[] = ${events.toString()};
`);
}

/** Every generated file, by its name in the repository, in the team's format. */
export async function generated(
  describe: Describe = describeRust,
): Promise<Map<string, Buffer>> {
  const folder = mkdtempSync(path.join(tmpdir(), "opsfloor-generate-"));
  try {
    await describe(folder);
    const texts = new Map([
      ["api/openapi.json", readFileSync(path.join(folder, "openapi.json"))],
      ["web/src/api/fake-events.ts", fakeEvents(folder)],
      ["web/src/api/types.ts", await pageTypes(folder)],
    ]);
    for (const [name, text] of texts) {
      const formatter = formatterOf(languageOf(name, () => text));
      if (formatter !== undefined) {
        texts.set(name, await formatText(formatter, name, text));
      }
    }
    return texts;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** The names of those that are missing or differ on disk. */
export function outdated(
  files: ReadonlyMap<string, Buffer>,
  from = root,
): string[] {
  return [...files]
    .filter(([name, text]) => !isSame(path.join(from, name), text))
    .map(([name]) => name);
}

function isSame(file: string, text: Buffer): boolean {
  try {
    return readFileSync(file).equals(text);
  } catch {
    // It is not there.
    return false;
  }
}

if (import.meta.main) {
  await install(["node", "typescript6"]);
  const files = await generated();
  const old = new Set(outdated(files));
  for (const [name, text] of files) {
    if (old.has(name)) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), text);
    }
    console.log(`${old.has(name) ? "Written" : "Unchanged"}: ${name}`);
  }
}
