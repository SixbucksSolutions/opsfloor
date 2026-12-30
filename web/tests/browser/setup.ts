// The built page in a real browser, for each file of tests here. A file that imports this one builds the page and starts a browser before its
// tests, and ends both after them.
/// <reference lib="dom" />
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import type {
  Browser,
  BrowserContextOptions,
  Locator,
  Page,
} from "playwright-core";
import { build } from "vite";
import { afterAll, beforeAll, expect, onTestFinished, vi } from "vitest";
import type { Agent, Event, Light, Site, Status } from "../../src/api/types.ts";
import { agent, light as lightOf } from "../made-up.ts";
import { type StandIn, startStandIn } from "../stand-in.ts";
import { launch } from "./browser.ts";

const web = path.resolve(import.meta.dirname, "../..");

let built: string;
let browser: Browser;

beforeAll(async () => {
  built = await mkdtemp(path.join(tmpdir(), "opsfloor-page-"));
  // As `npm run build` makes it, and not as a test would.
  vi.stubEnv("NODE_ENV", "production");
  // oxlint-disable-next-line unicorn/no-useless-undefined -- This takes the variable away, and leaving it out would not.
  vi.stubEnv("VITEST", undefined);
  try {
    await build({
      root: web,
      logLevel: "silent",
      build: { outDir: built, emptyOutDir: true },
    });
  } finally {
    vi.unstubAllEnvs();
  }
  browser = await launch();
});

afterAll(async () => {
  await browser.close();
  await rm(built, { recursive: true, force: true });
});

export interface Setup extends BrowserContextOptions {
  /** What is on the floor before the page opens. */
  readonly floor?: readonly Event[];
  /** When it is, for a test that reads or moves the clock. */
  readonly time?: string;
  /** The program says that this is a drill. */
  readonly drill?: boolean;
  /** The test cuts the connection, so the browser may log that. */
  readonly losesConnection?: boolean;
  /** The test sends what the page cannot draw, so the page may report that. */
  readonly breaks?: boolean;
  /** The test asks for what the content policy refuses, so the browser may log that. */
  readonly isRefused?: boolean;
}

export interface Opened {
  readonly page: Page;
  readonly standIn: StandIn;
  readonly address: string;
  /** The folder of the built page. */
  readonly files: string;
  /** Every address that the page asked for. */
  readonly requested: readonly string[];
  /** Stops the program for good. */
  readonly stop: () => Promise<void>;
}

export async function open({
  floor = [],
  time,
  losesConnection = false,
  breaks = false,
  drill = false,
  isRefused = false,
  ...options
}: Setup = {}): Promise<Opened> {
  const standIn = await startStandIn({ page: built, drill });
  standIn.send(...floor);
  let stopped: Promise<void> | undefined;
  const stop = async (): Promise<void> => {
    stopped ??= standIn.close();
    await stopped;
  };
  const context = await browser.newContext(options);
  const wrong: string[] = [];
  onTestFinished(async () => {
    await context.close();
    await stop();
    expect(wrong).toStrictEqual([]);
  });
  const page = await context.newPage();
  const requested: string[] = [];
  page.on("request", (request) => {
    requested.push(request.url());
  });
  page.on("pageerror", (error) => {
    if (!breaks) {
      wrong.push(`Thrown: ${error.message}`);
    }
  });
  page.on("console", (message) => {
    const text = message.text();
    const isExpected =
      (losesConnection && text.startsWith("Failed to load resource")) ||
      (isRefused && text.includes("Content"));
    if (message.type() === "error" && !isExpected) {
      wrong.push(`Console: ${text}`);
    }
  });
  await page.addInitScript(() => {
    document.addEventListener("securitypolicyviolation", (violation) => {
      console.error(
        `Content-Security-Policy refused ${violation.violatedDirective}`,
      );
    });
  });
  if (time !== undefined) {
    await page.clock.install({ time: new Date(time) });
  }
  const address = `http://opsfloor.localhost:${standIn.port}`;
  await page.goto(`${address}/`);
  await page.getByRole("banner").getByText("Live").waitFor();
  return { page, standIn, address, files: built, requested, stop };
}

export const is = (one: Agent): Event => ({ type: "agent", agent: one });
export const left = (id: string): Event => ({ type: "agent_left", id });
export const at = (site: Site): Event => ({ type: "site", site });
export const all = (agents: readonly Agent[]): Event[] =>
  agents.map((one) => is(one));
/** The news of the light for these, which is calm without any. */
export const lit = (seen: Partial<Omit<Light, "state">> = {}): Event => ({
  type: "light",
  light: lightOf(seen),
});

export const row = (page: Page, id: string): Locator =>
  page.locator(`[data-agent="${id}"]`);

/**
 * One of the two parts. A test of something in a part MUST look only there, since the other part is another story's, and may say the same words.
 */
export const part = (page: Page, name: "light" | "tree"): Locator =>
  page.locator(`main > .${name}`);

export const lost = (page: Page): Locator =>
  page.getByRole("heading", { name: "This page gets no news from OpsFloor" });

/** What a lost page says over both parts, with the reason. */
export const notice = (page: Page): Locator =>
  page.getByRole("alert").filter({ has: lost(page) });

/** What that says once the program is gone. */
export const noAnswer = (page: Page): Locator =>
  notice(page).getByText("OpsFloor does not answer.");

/** A text with HTML in it, as an agent could write it. The one in `busyFloor` is the same. */
export const markup =
  "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

/** Whether HTML in a text got into the page. The page has a title and images of its own, so this asks only for those of `markup`. */
export async function isBrokenInto(page: Page): Promise<boolean> {
  const added = page.locator('b:text-is("Not bold"), img[src="x"]');
  return (await added.count()) > 0 || (await page.title()) === "Broken into";
}

/** Where each row is, from top to bottom. */
export const layout = async (
  page: Page,
): Promise<{ id: string | undefined; top: number; height: number }[]> =>
  page.locator("[data-agent]").evaluateAll((rows) =>
    rows.map((one) => {
      const { top, height } = one.getBoundingClientRect();
      return { id: one.dataset["agent"], top, height };
    }),
  );

/** Where something is. */
export async function placeOf(
  within: Locator,
): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await within.boundingBox();
  if (box === null) {
    throw new Error("Nobody can see it");
  }
  return box;
}

/** Waits until a person can see each of these. */
export async function see(...locators: readonly Locator[]): Promise<boolean> {
  await Promise.all(
    locators.map(async (locator) => {
      await locator.waitFor();
    }),
  );
  return true;
}

/**
 * Waits until this holds, and gives what it gives. Vitest's own limit is one second. On GitHub's Windows a test once ran out of it before the first look at
 * the page had ended. Such a look takes 0.04 seconds there, and took 0.11 at the most of 60 times (measured on 2026-12-30), with 0.002 of it in the page. So
 * the computer most likely stood still. This limit is below that of a whole test, so that a failure still says what did not hold.
 */
export const soon = async <Given>(
  holds: () => Given | Promise<Given>,
): Promise<Given> => vi.waitFor(holds, { timeout: 20_000 });

export const exactly = (within: Locator, text: string): Locator =>
  within.getByText(text, { exact: true });

/** The news that an agent now has this status. */
export function now(one: Agent, status: Status): Event {
  const isWaiting = status === "waiting";
  return is({
    ...one,
    status,
    waiting_for: isWaiting ? "permission" : null,
    waiting_since: isWaiting ? "2026-01-01T12:04:00Z" : null,
  });
}

interface Look {
  readonly fill: string;
  readonly pattern: string;
  readonly edge: string;
  readonly ink: string;
  readonly word: string;
}

/** How a row looks, in what a person notices before reading. */
export const lookOf = async (within: Locator): Promise<Look> =>
  within.evaluate((one) => {
    const style = getComputedStyle(one);
    const word = one.querySelector(".word");
    return {
      fill: style.backgroundColor,
      pattern: style.backgroundImage,
      edge: `${style.borderInlineStartStyle} ${style.borderInlineStartColor}`,
      ink: style.color,
      word: word === null ? "" : getComputedStyle(word).color,
    };
  });

/** Whether a fill is one that a person sees on this ground. */
export const stands = (fill: string | undefined, ground: string): boolean =>
  fill !== undefined && !fill.endsWith(", 0)") && fill !== ground;

/** Every text in these parts of the page with less than this contrast. It runs in the page. */
export function faintTexts({
  within = "body",
  limit = 4.5,
}: {
  within?: string;
  limit?: number;
}): string[] {
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- The page gets this one function, and nothing around it.
  const numbers = (color: string): number[] =>
    (color.match(/[\d.]+/gu) ?? []).map(Number);
  const brightness = (color: string): number => {
    const [red = 0, green = 0, blue = 0] = numbers(color).map((channel) => {
      const share = channel / 255;
      return share <= 0.04045
        ? share / 12.92
        : ((share + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  };
  const contrast = (one: string, other: string): number => {
    const [dark = 0, light = 0] = [brightness(one), brightness(other)].toSorted(
      (first, second) => first - second,
    );
    return (light + 0.05) / (dark + 0.05);
  };
  const isClear = (color: string): boolean => numbers(color)[3] === 0;
  const chain = (from: Element | null): Element[] =>
    from === null ? [] : [from, ...chain(from.parentElement)];
  /** What is behind it: the nearest fill, and each stripe of a pattern before that. */
  const behind = (element: Element): string[] => {
    const styles = chain(element).map((one) => getComputedStyle(one));
    const filled = styles.findIndex(
      ({ backgroundColor }) => !isClear(backgroundColor),
    );
    const stripes = styles
      .slice(0, filled + 1)
      .flatMap(
        ({ backgroundImage }) =>
          backgroundImage.match(/rgba?\([^)]*\)/gu) ?? [],
      );
    return [
      styles[filled]?.backgroundColor ?? "rgb(255, 255, 255)",
      ...stripes.filter((color) => !isClear(color)),
    ];
  };
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- The same.
  const hasText = (element: Element): boolean =>
    [...element.childNodes].some(
      (node) =>
        node.nodeType === Node.TEXT_NODE &&
        (node.textContent ?? "").trim() !== "",
    );
  const opacity = (element: Element): number =>
    Math.min(
      ...chain(element).map((one) => Number(getComputedStyle(one).opacity)),
    );
  return [...document.querySelectorAll(`:is(${within}), :is(${within}) *`)]
    .filter((element) => hasText(element))
    .map((element) => {
      const { color } = getComputedStyle(element);
      const least = Math.min(
        ...behind(element).map((back) => contrast(color, back)),
      );
      return { element, least: least * opacity(element) };
    })
    .filter(({ least }) => least < limit)
    .map(({ element, least }) => `${least.toFixed(1)}: ${element.textContent}`);
}

/** What the types do not allow, as a newer OpsFloor would send it. */
export const fromTheFuture = (one: Agent, news: object): Event =>
  is({ ...one, ...news });

/** Agents whose links are these. */
export function linking(name: string, urls: readonly string[]): Agent[] {
  return urls.map((url, place) => agent(`${name}-${place}`, { open_url: url }));
}

/** How much wider the page is than its window. */
export const overhang = async (page: Page): Promise<number> =>
  page.evaluate(() => {
    const { clientWidth, scrollWidth } = document.documentElement;
    return scrollWidth - clientWidth;
  });
