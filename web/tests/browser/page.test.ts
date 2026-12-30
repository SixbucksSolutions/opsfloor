// The page as a whole, built and run in a real browser against the stand-in.
// The functions that run in the page need the types of a browser, which the other tests here do not.
/// <reference lib="dom" />
import { mkdir, mkdtemp, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import type {
  Browser,
  BrowserContextOptions,
  Locator,
  Page,
} from "playwright-core";
import { build } from "vite";
import {
  afterAll,
  beforeAll,
  describe,
  expect,
  it,
  onTestFinished,
  vi,
} from "vitest";
import { fakeEvents } from "../../src/api/fake-events.ts";
import type { Agent, Event, Site, Status } from "../../src/api/types.ts";
import { agent, busyFloor, laptop, subagent } from "../made-up.ts";
import { type StandIn, startStandIn } from "../stand-in.ts";
import { launch } from "./browser.ts";

const web = path.resolve(import.meta.dirname, "../..");
const screenshots = process.env["OPSFLOOR_SCREENSHOTS"] ?? "";
const markup =
  "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

const oneLongWord = "a".repeat(300);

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

interface Setup extends BrowserContextOptions {
  /** What is on the floor before the page opens. */
  readonly floor?: readonly Event[];
  /** When it is, for a test that reads or moves the clock. */
  readonly time?: string;
  /** The test cuts the connection, so the browser may log that. */
  readonly losesConnection?: boolean;
}

interface Opened {
  readonly page: Page;
  readonly standIn: StandIn;
  readonly address: string;
  /** Every address that the page asked for. */
  readonly requested: readonly string[];
  /** Stops the program for good. */
  readonly stop: () => Promise<void>;
}

async function open({
  floor = [],
  time,
  losesConnection = false,
  ...options
}: Setup = {}): Promise<Opened> {
  const standIn = await startStandIn({ page: built });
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
    wrong.push(`Thrown: ${error.message}`);
  });
  page.on("console", (message) => {
    const text = message.text();
    const isExpected =
      losesConnection && text.startsWith("Failed to load resource");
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
  await page.getByRole("status").getByText("Live").waitFor();
  return { page, standIn, address, requested, stop };
}

const is = (one: Agent): Event => ({ type: "agent", agent: one });
const left = (id: string): Event => ({ type: "agent_left", id });
const at = (site: Site): Event => ({ type: "site", site });
const all = (agents: readonly Agent[]): Event[] => agents.map((one) => is(one));

const row = (page: Page, id: string): Locator =>
  page.locator(`[data-agent="${id}"]`);

/** The row of an agent that stands right under another one. */
const under = (page: Page, parent: string, child: string): Locator =>
  page.locator(
    `li:has(> [data-agent="${parent}"]) > ul > li > [data-agent="${child}"]`,
  );

const lost = (page: Page): Locator =>
  page.getByRole("heading", { name: "This page gets no news from OpsFloor" });

const filterOfMain = async (page: Page): Promise<string> =>
  page.getByRole("main").evaluate((main) => getComputedStyle(main).filter);

/** Where each row is, from top to bottom. */
const layout = async (
  page: Page,
): Promise<{ id: string | undefined; top: number; height: number }[]> =>
  page.locator("[data-agent]").evaluateAll((rows) =>
    rows.map((one) => {
      const { top, height } = one.getBoundingClientRect();
      return { id: one.dataset["agent"], top, height };
    }),
  );

/** Waits until a person can see each of these. */
async function see(...locators: readonly Locator[]): Promise<boolean> {
  await Promise.all(
    locators.map(async (locator) => {
      await locator.waitFor();
    }),
  );
  return true;
}

const exactly = (within: Locator, text: string): Locator =>
  within.getByText(text, { exact: true });

const markOf = async (page: Page): Promise<unknown> =>
  page.evaluate(() => Reflect.get(globalThis, "mark") as unknown);

/** A heartbeat shows nothing, so this notes it where the page reads it. It runs in the page. */
function noteHeartbeats(): void {
  const parse = JSON.parse.bind(JSON);
  JSON.parse = (text: string): unknown => {
    const message: unknown = parse(text);
    if (
      typeof message === "object" &&
      message !== null &&
      "type" in message &&
      message.type === "heartbeat"
    ) {
      Object.assign(globalThis, { heartbeats: 1 });
    }
    return message;
  };
}

/** Each of a chain of subagents started the next one. */
function chainOf(ids: readonly string[]): Agent[] {
  return ids.map((id, place) =>
    place === 0
      ? agent(id)
      : subagent(id, ids[0] ?? id, { parent: ids[place - 1] ?? id }),
  );
}

/** How many of each stand right under the one before. */
async function nesting(page: Page, ids: readonly string[]): Promise<number[]> {
  return Promise.all(
    ids
      .slice(1)
      .map(async (id, place) => under(page, ids[place] ?? id, id).count()),
  );
}

const words = {
  waiting: "Needs permission",
  working: "Working",
  idle: "Idle",
  unknown: "Unknown",
} as const;
type Shown = keyof typeof words;
const statuses: readonly Shown[] = ["waiting", "working", "idle", "unknown"];

/** The news that an agent now has this status. */
function now(one: Agent, status: Status): Event {
  const isWaiting = status === "waiting";
  return is({
    ...one,
    status,
    waiting_for: isWaiting ? "permission" : null,
    waiting_since: isWaiting ? "2026-01-01T12:04:00Z" : null,
  });
}

/** Sends many changes at once, each to the next agent and the next status. */
function stir(standIn: StandIn, agents: readonly Agent[], times: number): void {
  for (let change = 0; change < times; change += 1) {
    const one = agents[change % agents.length];
    const status = statuses[(change * 3) % statuses.length];
    if (one !== undefined && status !== undefined) {
      standIn.send(now(one, status));
    }
  }
}

async function allSay(
  page: Page,
  agents: readonly Agent[],
  word: string,
): Promise<void> {
  await vi.waitFor(async () => {
    const said = await Promise.all(
      agents.map(async ({ id }) =>
        row(page, id).locator(".word").textContent(),
      ),
    );
    expect(new Set(said)).toStrictEqual(new Set([word]));
  });
}

async function takePicture(
  name: string,
  colorScheme: "dark" | "light",
  width: number,
): Promise<void> {
  const isLost = name.startsWith("lost");
  const { page, stop } = await open({
    colorScheme,
    viewport: { width, height: 600 },
    timezoneId: "America/New_York",
    time: "2026-01-01T12:10:00Z",
    losesConnection: isLost,
    floor: [at(laptop()), ...all(busyFloor)],
  });
  await row(page, "silent").waitFor();
  if (isLost) {
    await stop();
    await page.getByText("OpsFloor does not answer.").waitFor();
  }
  await page.screenshot({
    path: path.join(screenshots, `${name}.png`),
    fullPage: true,
  });
}

const anchors = async (within: Locator): Promise<number> =>
  within.locator("a").count();

/** Agents whose links are these. */
function linking(name: string, urls: readonly string[]): Agent[] {
  return urls.map((url, place) => agent(`${name}-${place}`, { open_url: url }));
}

const isOfApi = (name: string): boolean => name.startsWith("/api/");
/** Neither the API nor a file of the page. */
const isStrange = (name: string): boolean =>
  !isOfApi(name) && name !== "/" && !name.startsWith("/assets/");

describe("The page in a browser", () => {
  it("An agent appears, changes its status and leaves with no reload", async () => {
    const { page, standIn } = await open();
    await page.evaluate(() => {
      Object.assign(globalThis, { mark: "Still the first load" });
    });
    const keeper = agent("keeper", { title: "Lamp keeper" });
    const itsRow = row(page, "keeper");
    standIn.send(is(keeper));
    await expect(see(exactly(itsRow, "Idle"))).resolves.toBe(true);
    standIn.send(is({ ...keeper, status: "working" }));
    await expect(see(exactly(itsRow, "Working"))).resolves.toBe(true);
    standIn.send(left("keeper"));
    await itsRow.waitFor({ state: "detached" });
    await expect(
      see(page.getByRole("heading", { name: "OpsFloor watches no machine" })),
    ).resolves.toBe(true);
    await expect(markOf(page)).resolves.toBe("Still the first load");
  });

  it("Text with HTML in it is shown letter by letter", async () => {
    const titled = agent("titled", {
      title: markup,
      project: markup,
      model: markup,
      effort: null,
    });
    const { page } = await open({
      floor: [
        at(laptop({ name: markup, reporting: false })),
        is(titled),
        is(agent("untitled", { title: null, folder: markup })),
      ],
    });
    const texts = async (id: string): Promise<string[]> =>
      row(page, id).locator("bdi").allTextContents();
    await row(page, "titled").waitFor();
    // Title, project and model, in the order of the row.
    await expect(texts("titled")).resolves.toStrictEqual([
      markup,
      markup,
      markup,
    ]);
    await expect(texts("untitled")).resolves.toContain(markup);
    const machine = page.getByRole("heading", { level: 2 }).locator("bdi");
    await expect(machine.textContent()).resolves.toBe(markup);
    await expect(page.locator("b, img").count()).resolves.toBe(0);
    await expect(page.title()).resolves.toBe("OpsFloor");
  });

  it("A refusal with HTML in it is shown letter by letter", async () => {
    const { page, standIn } = await open({ losesConnection: true });
    standIn.refuse(markup);
    standIn.drop();
    const message = exactly(page.getByRole("alert"), markup);
    await expect(see(message)).resolves.toBe(true);
    await expect(page.locator("b, img").count()).resolves.toBe(0);
    await expect(page.title()).resolves.toBe("OpsFloor");
  });

  it("The made-up story ends with two agents that nobody hears from", async () => {
    const { page, standIn } = await open({ time: "2026-01-01T12:01:00Z" });
    standIn.send(...fakeEvents.map(({ event }) => event));
    await page
      .getByRole("heading", { name: "Laptop does not report" })
      .waitFor();
    await page.getByText("2 unknown").waitFor();
    await expect(page.locator("[data-agent]").count()).resolves.toBe(2);
    const architect = "e8b430e1-965e-5b83-8eeb-c6ffb8282ea2";
    const lead = "e2ccb722-2e45-520a-94e6-1da1dda7e1e3";
    const first = row(page, architect);
    const second = under(page, architect, lead);
    await expect(
      see(
        exactly(first, "Lighthouse architect"),
        exactly(first, "Unknown"),
        exactly(first, "2 commands"),
        exactly(first, "opus/high"),
        exactly(second, "Lamp dev lead"),
        exactly(second, "Unknown"),
        exactly(second, "#0007"),
        exactly(second, "astra/high"),
      ),
    ).resolves.toBe(true);
    await expect(page.title()).resolves.toBe("OpsFloor");
  });

  it.for([
    ["America/New_York", "7:04am", "7:01am"],
    ["America/Los_Angeles", "4:04am", "4:01am"],
  ] as const)(
    "A row that waits says what for and since when, in %s",
    async ([timezoneId, permission, answer]) => {
      const { page } = await open({
        timezoneId,
        time: "2026-01-01T12:10:00Z",
        floor: all(busyFloor),
      });
      const first = row(page, "lead");
      const second = row(page, "harbor");
      await expect(
        see(
          exactly(first, "Needs permission"),
          exactly(first, `Since ${permission}`),
          exactly(second, "Needs an answer"),
          exactly(second, `Since ${answer}`),
        ),
      ).resolves.toBe(true);
    },
  );

  it("Waiting, working, idle and unknown rows differ in more than color", async () => {
    const { page } = await open({ floor: all(busyFloor) });
    const ids = ["lead", "architect", "counter", "silent"];
    await row(page, "silent").waitFor();
    const seen = await Promise.all(
      ids.map(async (id) => ({
        word: await row(page, id).locator(".word").textContent(),
        shape: await row(page, id).locator("svg").innerHTML(),
      })),
    );
    expect(seen.map(({ word }) => word)).toStrictEqual([
      "Needs permission",
      "Working",
      "Idle",
      "Unknown",
    ]);
    expect(new Set(seen.map(({ shape }) => shape)).size).toBe(ids.length);
  });

  it("A subagent stands under the one that started it, however deep", async () => {
    const chain = ["root", "one", "two", "three", "four", "five"];
    const orphan = subagent("orphan", "root", { parent: "gone" });
    const { page } = await open({ floor: all([...chainOf(chain), orphan]) });
    await row(page, "five").waitFor();
    await expect(nesting(page, chain)).resolves.toStrictEqual([1, 1, 1, 1, 1]);
    await expect(nesting(page, ["root", "orphan"])).resolves.toStrictEqual([1]);
  });

  it("After 45 seconds without news the page says so", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:00:00Z",
      floor: all([agent("stays")]),
    });
    await row(page, "stays").waitFor();
    standIn.mute(true);
    await page.clock.runFor(43_000);
    await expect(lost(page).count()).resolves.toBe(0);
    await expect(filterOfMain(page)).resolves.toBe("none");
    await page.clock.runFor(4000);
    await expect(see(lost(page))).resolves.toBe(true);
    await expect(filterOfMain(page)).resolves.toBe("grayscale(1)");
  });

  it("After a silence the page comes back by itself, with what there is now", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:00:00Z",
      timezoneId: "America/New_York",
      floor: all([agent("stays"), agent("leaves")]),
    });
    await row(page, "leaves").waitFor();
    standIn.mute(true);
    await page.clock.runFor(47_000);
    await lost(page).waitFor();

    standIn.send(left("leaves"), is(agent("arrives")));
    standIn.mute(false);
    // The page gives up on the mute connection too, and the next one speaks.
    await page.clock.runFor(46_000);
    const back = page.getByRole("status").getByText("Live again since 7:0");
    await expect(see(back, row(page, "arrives"))).resolves.toBe(true);
    await expect(row(page, "leaves").count()).resolves.toBe(0);
    await expect(row(page, "stays").count()).resolves.toBe(1);
    await expect(lost(page).count()).resolves.toBe(0);
    await expect(filterOfMain(page)).resolves.toBe("none");
  });

  it("A heartbeat keeps the page live", async () => {
    const { page, standIn } = await open({ time: "2026-01-01T12:00:00Z" });
    await page.evaluate(noteHeartbeats);
    await page.clock.runFor(40_000);
    standIn.send({ type: "heartbeat", at: "2026-01-01T12:00:40Z" });
    await vi.waitFor(async () => {
      await expect(
        page.evaluate(() => Reflect.get(globalThis, "heartbeats") as unknown),
      ).resolves.toBe(1);
    });
    await page.clock.runFor(20_000);
    await expect(lost(page).count()).resolves.toBe(0);
    await expect(filterOfMain(page)).resolves.toBe("none");
  });

  it("A refused page shows why, and comes back once it is taken again", async () => {
    const { page, standIn } = await open({ losesConnection: true });
    const refusal = "Open the page at its own address, then reload.";
    standIn.refuse(refusal);
    standIn.drop();
    const alert = page.getByRole("alert");
    await expect(
      see(
        exactly(alert, refusal),
        alert.getByText("OpsFloor refused this page (403)."),
      ),
    ).resolves.toBe(true);
    standIn.refuse();
    const back = page.getByRole("status").getByText("Live again since");
    await expect(see(back)).resolves.toBe(true);
    await expect(lost(page).count()).resolves.toBe(0);
  });

  it("A program that is gone does not answer, and the page says so", async () => {
    const { page, stop } = await open({ losesConnection: true });
    await stop();
    const said = page.getByRole("alert").getByText("OpsFloor does not answer.");
    await expect(see(said)).resolves.toBe(true);
  });

  it("A silent machine with no agent is not shown as calm", async () => {
    const { page } = await open({
      floor: [at(laptop({ reporting: false }))],
    });
    await expect(
      see(
        page.getByRole("heading", { name: "Laptop does not report" }),
        page.getByText("nobody is watching"),
      ),
    ).resolves.toBe(true);
    await expect(page.getByText("No agent is running").count()).resolves.toBe(
      0,
    );
  });

  it("A machine that reports, with no agent, says that none is running", async () => {
    const { page } = await open({ floor: [at(laptop())] });
    const said = exactly(page.locator("body"), "No agent is running.");
    await expect(see(said)).resolves.toBe(true);
  });

  it("A link is there only for claude:// and https://", async () => {
    const good = [
      "claude://resume?session=made-up",
      "https://example.com/made-up",
    ];
    const bad = [
      // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT make a link of it.
      "javascript:document.title='Broken into'",
      "data:text/html,made-up",
      "http://example.com/made-up",
      " https://example.com/made-up",
      // oxlint-disable-next-line eslint/no-script-url -- Nor of this one.
      "JAVASCRIPT:document.title='Broken into'",
    ];
    const linked = [...linking("good", good), ...linking("bad", bad)];
    const { page } = await open({ floor: all(linked) });
    await row(page, "bad-0").waitFor();
    const links = [...good.keys()].map(async (place) =>
      row(page, `good-${place}`).getByRole("link").getAttribute("href"),
    );
    await expect(Promise.all(links)).resolves.toStrictEqual(good);
    const others = [...bad.keys()].map(async (place) =>
      anchors(row(page, `bad-${place}`)),
    );
    await expect(Promise.all(others)).resolves.toStrictEqual([0, 0, 0, 0, 0]);
  });

  it.for([360, 800, 1600])(
    "Nothing is wider than a window of %i pixels",
    async (width) => {
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [
          at(laptop()),
          ...all(busyFloor),
          is(agent("long", { title: oneLongWord })),
        ],
      });
      await row(page, "long").waitFor();
      const { scroll, client } = await page.evaluate(() => ({
        scroll: document.documentElement.scrollWidth,
        client: document.documentElement.clientWidth,
      }));
      expect(scroll).toBeLessThanOrEqual(client);
    },
  );

  it.for([
    ["on the day of the news", "2026-01-01T12:10:00Z"],
    ["on the day after", "2026-01-02T12:10:00Z"],
  ] as const)(
    "Rows do not move while their status changes, %s",
    async ([, time]) => {
      const { page, standIn } = await open({
        viewport: { width: 1600, height: 900 },
        timezoneId: "America/New_York",
        time,
        floor: [at(laptop()), ...all(busyFloor)],
      });
      await row(page, "silent").waitFor();
      const before = await layout(page);
      const changing = busyFloor.filter(({ status }) => status !== "ended");
      stir(standIn, changing, 200);
      // And then all of them at each status in turn, which also shows that the changes above have arrived.
      for (const status of statuses) {
        standIn.send(...changing.map((one) => now(one, status)));
        await allSay(page, changing, words[status]);
        await expect(layout(page)).resolves.toStrictEqual(before);
      }
    },
  );

  it("The page asks only for its own files, its news and its agents", async () => {
    const { page, standIn, address, requested } = await open({
      losesConnection: true,
      floor: [at(laptop()), ...all(busyFloor)],
    });
    standIn.drop();
    await page.getByRole("status").getByText("Live again since").waitFor();
    const urls = requested.map((url) => new URL(url));
    const origins = new Set(urls.map(({ origin }) => origin));
    expect(origins).toStrictEqual(new Set([address]));
    const paths = [...new Set(urls.map(({ pathname }) => pathname))];
    expect(paths.filter((name) => isOfApi(name)).toSorted()).toStrictEqual([
      "/api/v1/agents",
      "/api/v1/events",
    ]);
    expect(paths.filter((name) => isStrange(name))).toStrictEqual([]);
  });

  it.runIf(screenshots !== "")("Pictures for the pull request", async () => {
    await mkdir(screenshots, { recursive: true });
    const pictures = [
      { name: "light-1600", colorScheme: "light", width: 1600 },
      { name: "dark-1600", colorScheme: "dark", width: 1600 },
      { name: "light-400", colorScheme: "light", width: 400 },
      { name: "lost-1600", colorScheme: "light", width: 1600 },
    ] as const;
    for (const { name, colorScheme, width } of pictures) {
      await takePicture(name, colorScheme, width);
    }
    await expect(readdir(screenshots)).resolves.toStrictEqual(
      expect.arrayContaining(pictures.map(({ name }) => `${name}.png`)),
    );
  });
});
