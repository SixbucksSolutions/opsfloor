// Says each change that the real page shows, with its time: `node web/tests/browser/watch-page.ts <open.html> [--port <number>] [--texts]`.
//
// It is for a trial of the whole program with real chats. The browser is that of the tests, without a window and with nothing of the person's
// own. It needs OpsFloor's file open.html, whose path the program says at its start. Real chats have private titles, so it prints titles and
// projects only with --texts.
/// <reference lib="dom" />
import path from "node:path";
import process from "node:process";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

// Playwright reads it when it is imported. 0 stands for its own folder in node_modules.
process.env["PLAYWRIGHT_BROWSERS_PATH"] = "0";
const { download, launch } = await import("./browser.ts");

interface Row {
  readonly id: string;
  readonly status: string;
  /** What is no text of a chat: how deep it stands, how many commands it runs, its model. */
  readonly rest: string;
  readonly texts: string;
}

interface Shown {
  readonly header: string;
  /** The state of the light and how many call. For what they do is private. */
  readonly light: string;
  readonly rows: readonly Row[];
}

declare global {
  /** What this file puts into the page, to hear from it. */
  var opsfloorTake: (shown: Shown) => Promise<void>;
}

const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: {
    port: { type: "string", default: "8822" },
    texts: { type: "boolean", default: false },
  },
});
const [door] = positionals;
if (door === undefined) {
  throw new Error("Name the file open.html of the OpsFloor that runs");
}

const began = Date.now();
/** Each agent gets a number, since its ID is long. */
const numbers = new Map<string, number>();
let before = new Map<string, string>();
let header = "";
let light = "";

function say(text: string): void {
  const time = new Date().toLocaleTimeString("en-US", { hour12: false });
  const after = ((Date.now() - began) / 1000).toFixed(3).padStart(8);
  console.log(`${time} ${after} s  ${text}`);
}

function take(shown: Shown): void {
  if (shown.header !== header) {
    ({ header } = shown);
    say(`Header: ${header}`);
  }
  if (shown.light !== light) {
    ({ light } = shown);
    say(`Light: ${light}`);
  }
  const now = new Map<string, string>();
  for (const { id, status, rest, texts } of shown.rows) {
    const text = [status, rest, ...(values.texts ? [texts] : [])].join(", ");
    now.set(id, text);
    const number = numbers.get(id) ?? numbers.size + 1;
    numbers.set(id, number);
    if (before.get(id) !== text) {
      say(`Agent ${number}${before.has(id) ? "" : " is new"}: ${text}`);
    }
  }
  for (const id of before.keys()) {
    if (!now.has(id)) {
      say(`Agent ${numbers.get(id) ?? 0} left`);
    }
  }
  before = now;
}

download();
const browser = await launch();
const page = await browser.newPage();
await page.exposeFunction("opsfloorTake", take);
await page.addInitScript(() => {
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- This runs in the page, which gets nothing from outside of it.
  const words = (element: Element | null): string =>
    (element?.textContent ?? "").replaceAll(/\s+/gu, " ").trim();
  let last = "";
  const look = (): void => {
    const rows = [
      ...document.querySelectorAll<HTMLElement>("[data-agent]:not([inert])"),
    ].map((row) => {
      const depth = Number(row.getAttribute("aria-level") ?? "1") - 1;
      const commands = /\d+ commands?/u.exec(
        words(row.querySelector(".details")),
      );
      return {
        id: row.dataset["agent"] ?? "",
        status: words(row.querySelector(".word")),
        rest: [
          depth === 0 ? "at the top" : `${depth} deep`,
          commands?.[0] ?? "no command",
          // The words for a speed that nobody knows are there in a short form too, for the eye alone.
          words(row.querySelector(".model > bdi")),
          ...[...row.querySelectorAll(".model > .no-speed")].map((one) =>
            words(one),
          ),
        ].join(", "),
        texts: `${words(row.querySelector(".title"))}, ${words(row.querySelector(".project"))}`,
      };
    });
    const part = document.querySelector<HTMLElement>("[data-light]");
    const calls = part?.querySelectorAll("[data-call]").length ?? 0;
    const shown = {
      header: words(document.querySelector("header")),
      light: `${part?.dataset["light"] ?? "none"}, calls: ${calls}`,
      rows,
    };
    const text = JSON.stringify(shown);
    if (text !== last) {
      last = text;
      void globalThis.opsfloorTake(shown);
    }
  };
  document.addEventListener("DOMContentLoaded", () => {
    new MutationObserver(look).observe(document.body, {
      attributes: true,
      characterData: true,
      childList: true,
      subtree: true,
    });
  });
});
await page.goto(pathToFileURL(path.resolve(door)).href);
await page.waitForURL(`http://opsfloor.localhost:${values.port}/`);
say("The page is open. Ctrl+C ends this");
