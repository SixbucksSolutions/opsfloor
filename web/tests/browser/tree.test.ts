// The tree in a real browser, against the stand-in.
/// <reference lib="dom" />
import { mkdir, readdir } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import type { Locator, Page } from "playwright-core";
import { describe, expect, it, vi } from "vitest";
import type { Agent, Event } from "../../src/api/types.ts";
import {
  agent,
  busyFloor,
  busyLight,
  call,
  card,
  laptop,
  storyUntil,
  subagent,
} from "../made-up.ts";
import {
  all,
  at,
  exactly,
  fromTheFuture,
  is,
  isBrokenInto,
  layout,
  left,
  linking,
  lit,
  lookOf,
  markup,
  noAnswer,
  now,
  open,
  overhang,
  part,
  placeOf,
  row,
  see,
  stands,
  soon,
} from "./setup.ts";
import type { StandIn } from "../stand-in.ts";

const screenshots = process.env["OPSFLOOR_SCREENSHOTS"] ?? "";
/** Beside those of the page as a whole, which counts what is in its folder. */
const pictures = `${screenshots}-tree`;

/** A day with fifteen dev leads, whose names differ only at the end, some of them with subagents. */
const leads: readonly Agent[] = Array.from({ length: 15 }, (_, place) => {
  const number = place + 1;
  const status = (["working", "idle", "working"] as const)[place % 3];
  return agent(`lead-${number}`, {
    title: `Lighthouse Inception v1.20 T01 dev lead ${number}`,
    parent: "head",
    parent_from: "lab",
    status: status ?? "idle",
    commands: number % 4,
    open_url: "claude://claude.ai/epitaxy/made-up",
    ticket: card(`#${String(100 + number).padStart(4, "0")}`, {
      title: `E_Release20-T01-S${String(number).padStart(2, "0")}: ${["Turn the lamp", "Paint the stairs", "Count the ships that pass at night"][place % 3]}`,
    }),
  });
});
const crowd: readonly Agent[] = [
  agent("guard", {
    title: "Lighthouse keeper (laptop)",
    model: "sonnet",
    effort: "medium",
    open_url: "claude://claude.ai/epitaxy/made-up",
  }),
  agent("head", {
    title: "Lighthouse Architect (EC2)",
    parent: "guard",
    parent_from: "lab",
    status: "working",
    commands: 1,
    open_url: "claude://claude.ai/epitaxy/made-up",
  }),
  // As they come, and not in their order.
  ...leads.toReversed(),
  subagent("review", "lead-4", {
    title: "Review the change",
    status: "working",
  }),
  subagent("photos", "lead-4", { title: "Take the pictures", model: "sonnet" }),
  subagent("steps", "lead-9", { title: "Count the steps", status: "working" }),
];
/**
 * Agents of both labs with the names that the labs write, short and long, old and new, and with every speed. `said` is the name in the row, and
 * `also` what stands there of a speed that nobody knows.
 */
const models: readonly (Pick<Agent, "effort" | "lab" | "model" | "speed"> & {
  readonly id: string;
  readonly said: string;
  readonly also: string;
})[] = [
  {
    id: "latest",
    lab: "anthropic",
    model: "claude-opus-5-6",
    effort: "high",
    speed: "fast",
    said: "Opus/high",
    also: "",
  },
  {
    id: "older",
    lab: "anthropic",
    model: "claude-sonnet-5-5",
    effort: "medium",
    speed: "standard",
    said: "Sonnet 5.5/medium",
    also: "",
  },
  {
    id: "dated",
    lab: "anthropic",
    model: "claude-haiku-4-5-20251001",
    effort: null,
    speed: "standard",
    said: "Haiku 4.5",
    also: "",
  },
  {
    id: "asked",
    lab: "anthropic",
    model: "haiku",
    effort: "low",
    speed: null,
    said: "Haiku ?/low",
    also: "Speed not known",
  },
  {
    id: "codex",
    lab: "openai",
    model: "gpt-6.3-astra",
    effort: "high",
    speed: "fast",
    said: "Astra/high",
    also: "",
  },
  {
    id: "quick",
    lab: "openai",
    model: "gpt-6.2-sol",
    effort: "xhigh",
    speed: "ultrafast",
    said: "Sol/xhigh",
    also: "",
  },
  {
    id: "long",
    lab: "openai",
    model: "gpt-6.2-astra",
    effort: "persistent",
    speed: "ultrafast",
    said: "Astra 6.2/persistent",
    also: "",
  },
  {
    id: "silent",
    lab: "openai",
    model: "gpt-5.6-luna",
    effort: "medium",
    speed: null,
    said: "Luna 5.6/medium",
    also: "Speed not known",
  },
  {
    id: "strange",
    lab: "openai",
    model: "gpt-6.3-astra-preview-large",
    effort: "medium",
    speed: "fast",
    said: "gpt-6.3-astra-preview-large/medium",
    also: "",
  },
  {
    id: "stranger",
    lab: "openai",
    model: "gpt-6.3-astra-mini",
    effort: "medium",
    speed: null,
    said: "gpt-6.3-astra-mini/medium",
    also: "Speed ?",
  },
  {
    id: "third",
    lab: "mistral",
    model: "mistral-large-3",
    effort: "high",
    speed: null,
    said: "mistral-large-3/high",
    also: "Speed ?",
  },
  {
    id: "nameless",
    lab: "openai",
    model: null,
    effort: null,
    speed: null,
    said: "Model not known",
    also: "Speed not known",
  },
];
const modelFloor: readonly Agent[] = models.map(
  ({ id, lab, model, effort, speed }, place) =>
    agent(id, {
      lab,
      model,
      effort,
      speed,
      title: `Lighthouse dev lead ${place + 1}`,
      status: (["working", "idle", "working"] as const)[place % 3] ?? "idle",
      open_url: "https://example.com/made-up",
      ticket: card(`#${String(100 + place).padStart(4, "0")}`, {
        title: "Count the ships that pass at night",
      }),
    }),
);

interface ModelCell {
  readonly id: string | undefined;
  readonly said: string;
  /** What the eye gets of a speed that nobody knows. */
  readonly also: string;
  /** Whether all of that is inside of the cell. */
  readonly isWhole: boolean;
}

/** What each row says of its model, from top to bottom. It runs in the page. */
function modelCells(): ModelCell[] {
  return [...document.querySelectorAll<HTMLElement>("[data-agent]")].map(
    (line) => {
      const box = line.querySelector(".model");
      const name = box?.querySelector("bdi");
      const also = [
        ...line.querySelectorAll(".no-speed, .no-speed-short"),
      ].filter((one) => {
        const { clipPath, display } = getComputedStyle(one);
        return display !== "none" && clipPath === "none";
      });
      const end = box?.getBoundingClientRect() ?? new DOMRect();
      const texts = [name, ...also].map(
        (one) => one?.getBoundingClientRect() ?? new DOMRect(),
      );
      return {
        id: line.dataset["agent"],
        said: name?.textContent ?? "",
        also: also.map((one) => one.textContent).join(", "),
        isWhole: texts.every(
          ({ width, right, bottom }) =>
            width > 0 && right <= end.right + 1 && bottom <= end.bottom + 1,
        ),
      };
    },
  );
}
const oneLongWord = "a".repeat(300);

/** Each row from top to bottom, as far to the right as it is deep: ` b` stands under `a`. */
const linesOf = async (page: Page): Promise<string[]> =>
  page
    .locator("[data-agent]")
    .evaluateAll((rows) =>
      rows.map(
        (one) =>
          " ".repeat(Number(one.ariaLevel) - 1) +
          (one.dataset["agent"] ?? "none"),
      ),
    );

/**
 * Waits until these are the rows, and for less time than the tree holds its rows still, which is 4 seconds. With more, no test would notice that the
 * keyboard's focus or a click holds them by mistake.
 */
async function shows(page: Page, ...lines: readonly string[]): Promise<void> {
  await vi.waitFor(
    async () => {
      await expect(linesOf(page)).resolves.toStrictEqual(lines);
    },
    { timeout: 3000 },
  );
}

const markOf = async (page: Page): Promise<unknown> =>
  page.evaluate(() => Reflect.get(globalThis, "mark") as unknown);

/** Each of a chain of subagents started the next one. */
function chainOf(ids: readonly string[]): Agent[] {
  return ids.map((id, place) =>
    place === 0
      ? agent(id)
      : subagent(id, ids[0] ?? id, { parent: ids[place - 1] ?? id }),
  );
}

interface Reading {
  /** The agent, and the one that it stands under. */
  readonly id: string;
  readonly above: string;
  /** What a person can read of its title, and of that of its card. What is cut off is `…`. */
  readonly title: string;
  readonly card: string;
  /** What has to be in view and is not, or not all of it, and what is cut and does not say so. */
  readonly lost: readonly string[];
}

/** What a person can really read in each row. It asks where each letter is drawn, and what cuts it off. It runs in the page. */
function readings(): Reading[] {
  /** Where the nearest of all that cut it off begins to do so. */
  const endOf = (element: Element): number => {
    const parent = element.parentElement;
    const own =
      getComputedStyle(element).overflowX === "visible"
        ? Number.POSITIVE_INFINITY
        : element.getBoundingClientRect().right;
    return parent === null ? own : Math.min(own, endOf(parent));
  };
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- The page gets this one function, and nothing around it.
  const rightOf = (node: Node, from: number, to: number): number => {
    const range = document.createRange();
    range.setStart(node, from);
    range.setEnd(node, to);
    return range.getBoundingClientRect().right;
  };
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- The same.
  const sizeOf = (element: Element): number =>
    // oxlint-disable-next-line unicorn/prefer-number-coercion -- It says "13px", which is no number.
    Number.parseFloat(getComputedStyle(element).fontSize);
  const read = (element: Element): string => {
    const node = element.firstChild;
    const text = node?.textContent ?? "";
    if (node === null || text === "") {
      return "";
    }
    const end = endOf(element);
    // A part of a pixel is no letter.
    if (rightOf(node, 0, text.length) <= end + 0.02) {
      return text;
    }
    const mark = sizeOf(element);
    // oxlint-disable-next-line typescript/no-misused-spread -- The names in these tests have only plain letters.
    const letters = [...text].filter(
      (_, place) => rightOf(node, place, place + 1) <= end - mark,
    );
    return `${letters.join("")}…`;
  };
  // oxlint-disable-next-line unicorn/consistent-function-scoping -- The same.
  const idOf = (line: HTMLElement | undefined): string =>
    line?.dataset["agent"] ?? "";
  const lines = [...document.querySelectorAll<HTMLElement>("[data-agent]")];
  return lines.map((line, place) => {
    const above = lines
      .slice(0, place)
      .findLast((one) => Number(one.ariaLevel) < Number(line.ariaLevel));
    const seenIn = (selector: string): string =>
      [...line.querySelectorAll(selector)].map((one) => read(one)).join("");
    const lost = [...line.querySelectorAll(".stays, .number bdi, .folded")]
      .map((one) => ({ whole: one.textContent.trim(), seen: read(one).trim() }))
      .filter(({ whole, seen }) => whole !== seen)
      .map(({ whole, seen }) => `${whole} as ${seen}`);
    // What is cut needs the room for the mark that says so.
    const unmarked = [...line.querySelectorAll(".title span, .card span")]
      .filter(
        (one) =>
          read(one) !== one.textContent &&
          one.getBoundingClientRect().width < sizeOf(one),
      )
      .map((one) => `${one.textContent} without a mark`);
    return {
      id: idOf(line),
      above: idOf(above),
      title: seenIn(".title span"),
      card: seenIn(".card span"),
      lost: [...lost, ...unmarked],
    };
  });
}

/** Those that read the same as another one beside them, and all that is lost. */
function confused(rows: readonly Reading[]): string[] {
  const twins = (["title", "card"] as const).flatMap((what) => {
    const told = rows.filter((one) => one[what] !== "");
    const alike = Map.groupBy(told, (one) => `${one.above}: ${one[what]}`);
    return [...alike].filter(([, { length }]) => length > 1);
  });
  return [
    ...twins.map(([text, { length }]) => `${length} times ${text}`),
    ...rows.flatMap(({ id, lost }) => lost.map((one) => `${id}: ${one}`)),
  ];
}

/** Two subagents for each, so that it has something to fold, and all of it under a keeper and an architect. */
function teamOf(names: readonly (readonly [string, string])[]): Agent[] {
  return [
    agent("keeper", { title: "OpsFloor keeper (laptop)" }),
    agent("head", { title: "OpsFloor Architect (EC2)", parent: "keeper" }),
    ...names.flatMap(([title, story], place) => {
      const id = `lead-${place}`;
      return [
        agent(id, {
          title,
          parent: "head",
          status: "working",
          commands: 1,
          open_url: "https://example.com/made-up",
          ticket: card(`#02${String(place).padStart(2, "0")}`, {
            title: story,
          }),
        }),
        subagent(`${id}-review`, id, { title: "Review it" }),
        subagent(`${id}-help`, id, { title: "Take the pictures" }),
      ];
    }),
  ];
}
const stories = ["Shared types", "The source of cards", "Folding tree"];
/** The names that Terry's own agents have. Each team is beside each other under one architect. */
const teams = {
  "a number at the end": teamOf(
    Array.from({ length: 11 }, (_, place) => [
      `Agentspace Inception v1.20 T01 dev lead ${place + 1}`,
      `E_V120-T01-S${String(place + 1).padStart(2, "0")}: ${stories[place % 3]}`,
    ]),
  ),
  "two sprints": teamOf(
    ["1-T01-S01", "2-T01-S01", "2-T02-S01", "2-T02-S02", "2-T02-S03"].map(
      (name, place) => [
        `OpsFloor Sprint0${name.replace("-", " ")} dev lead`,
        `E_MVPSprint0${name}: ${stories[place % 3]}`,
      ],
    ),
  ),
  "a dev lead beside a reviewer": teamOf(
    ["T02-S01 dev lead", "T02-S01 reviewer", "T02-S02 dev lead"].map((name) => [
      `OpsFloor Sprint02 ${name}`,
      `E_MVPSprint02-${name.slice(0, 7)}: ${name}`,
    ]),
  ),
} as const;

/** What the page shows in each picture, and which branches are folded in the second one of each. */
const scenes: readonly {
  readonly name: string;
  readonly events: readonly Event[];
  readonly folded: readonly string[];
}[] = [
  {
    name: "story",
    events: storyUntil(3),
    folded: ["e8b430e1-965e-5b83-8eeb-c6ffb8282ea2"],
  },
  {
    name: "crowd",
    events: [
      at(laptop()),
      ...all(crowd),
      is({
        ...(leads[6] ?? agent("lead-7")),
        status: "waiting",
        waiting_for: "permission",
        waiting_since: "2026-01-01T12:04:00Z",
      }),
      lit({
        calls: [
          call("steps", { agent: "steps" }),
          call("lead-7", { agent: "lead-7" }),
        ],
      }),
    ],
    folded: ["lead-4", "lead-9"],
  },
  {
    name: "busy",
    events: [at(laptop()), ...all(busyFloor), lit(busyLight)],
    folded: ["reader"],
  },
  {
    name: "models",
    events: [
      at(laptop()),
      ...all(modelFloor),
      is(agent("helped", { title: "Lighthouse architect" })),
      is(subagent("helper", "helped", { title: "Take the pictures" })),
      ...modelFloor
        .filter(({ id }) => id === "quick" || id === "silent")
        .map((one) => now(one, "waiting")),
    ],
    folded: ["helped"],
  },
  {
    name: "sprints",
    events: [
      at(laptop()),
      ...all(teams["two sprints"]),
      lit({
        calls: ["lead-1", "lead-3", "lead-4"].map((id) =>
          call(id, { agent: `${id}-review` }),
        ),
      }),
    ],
    folded: ["lead-0", "lead-1", "lead-2", "lead-3", "lead-4"],
  },
];

/**
 * How wide a letter is on average, as a part of the font's size, or `undefined` for the font as it is. Each machine has its own font: on this
 * project's host a letter has 0.46, and on GitHub's Ubuntu more. So a test asks for a width, and not for so much more than what is there.
 */
const fonts = {
  "the font of this machine": undefined,
  "narrow letters": 0.42,
  "wide letters": 0.54,
  "very wide letters": 0.63,
};

/** Gives all letters of the page this width on average, if any. It runs in the page. */
function widen(width: number | undefined): void {
  if (width === undefined) {
    return;
  }
  const sample = "OpsFloor Sprint02 T02-S01 dev lead, 1 of 2 folded needs you";
  const probe = document.createElement("span");
  probe.textContent = sample;
  probe.style.cssText =
    "position: absolute; white-space: pre; font-size: 100px";
  document.body.append(probe);
  const there = probe.getBoundingClientRect().width / sample.length / 100;
  probe.remove();
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`* { letter-spacing: ${width - there}em !important; }`);
  document.adoptedStyleSheets = [sheet];
}

/**
 * Many windows, and those right before and after each width at which the layout changes. The tree has the whole window below 1200 pixels, and from
 * there on 416 less.
 */
const windows = [
  340, 360, 380, 420, 511, 512, 513, 560, 640, 720, 780, 800, 847, 848, 849,
  860, 960, 1000, 1087, 1088, 1089, 1199, 1200, 1217, 1263, 1264, 1265, 1280,
  1340, 1380, 1420, 1503, 1504, 1505, 1600, 1720,
];

/** Folds these and no others, as a click in another tab does. */
async function foldOnly(page: Page, ids: readonly string[]): Promise<void> {
  await page.evaluate((folded) => {
    const kept = folded.map((id) => [id, "2026-01-01"]);
    localStorage.setItem(
      "opsfloor.folded",
      JSON.stringify(Object.fromEntries(kept)),
    );
    dispatchEvent(new StorageEvent("storage", { key: "opsfloor.folded" }));
  }, ids);
}

const reload = async (page: Page): Promise<void> => {
  await page.reload();
  await page.getByRole("banner").getByText("Live").waitFor();
};

const focused = async (page: Page): Promise<string> =>
  page.evaluate(() => {
    const one = document.activeElement;
    const id = one?.closest<HTMLElement>("[data-agent]")?.dataset["agent"];
    return `${one?.tagName ?? ""} ${id ?? "none"}`;
  });
/** Where the keyboard is after each of these keys. */
async function after(
  page: Page,
  ...keys: readonly string[]
): Promise<string[]> {
  const stops: string[] = [];
  for (const key of keys) {
    await page.keyboard.press(key);
    stops.push((await focused(page)).replace("DIV ", ""));
  }
  return stops;
}

/** Notes the link that is clicked, and does not follow it. It runs in the page. */
function noteClicks(): void {
  document.addEventListener("click", (event) => {
    event.preventDefault();
    const [link] = event.composedPath();
    Object.assign(globalThis, {
      opened: link instanceof HTMLAnchorElement ? link.href : "No link",
    });
  });
}

/**
 * Clicks what folds or opens this branch, and stops all that then moves in the tree at this time after its start. Gives how long each of it takes. It
 * runs in the page in one go, so that a slow computer cannot miss the moment.
 */
async function clickAndStop(
  page: Page,
  id: string,
  time: number,
): Promise<number[]> {
  const lengths = await page.waitForFunction(
    ([agentId, moment]) => {
      // It is called once in each frame, and clicks at the first one.
      const marks = document.documentElement.dataset;
      if (marks["clicked"] === undefined) {
        marks["clicked"] = "";
        document
          .querySelector<HTMLElement>(`[data-agent="${agentId}"] .fold`)
          ?.click();
      }
      // Svelte starts a row in the next frame, after an empty animation without any length.
      const started = document
        .getAnimations()
        .filter(
          ({ effect, playState }) =>
            playState !== "paused" && Number(effect?.getTiming().duration) > 0,
        );
      const hasRow = started.some(
        ({ effect }) =>
          effect instanceof KeyframeEffect &&
          effect.target?.matches("[data-agent]") === true,
      );
      if (!hasRow) {
        return false;
      }
      delete marks["clicked"];
      return started.map((one) => {
        one.pause();
        one.currentTime = moment;
        return Number(one.effect?.getTiming().duration);
      });
    },
    [id, time] as const,
  );
  const found = await lengths.jsonValue();
  return found === false ? [] : found;
}

/** Those that take less than Terry asked for, or more. */
const wrongOf = (lengths: readonly number[]): number[] =>
  lengths.filter((length) => length < 200 || length > 300);

/** Lets all go on that was stopped. */
const goOn = async (page: Page): Promise<void> =>
  page.evaluate(() => {
    for (const one of document.getAnimations()) {
      one.play();
    }
  });

const moving = async (page: Page): Promise<number> =>
  page.evaluate(() => document.getAnimations().length);

type Layout = Awaited<ReturnType<typeof layout>>;

/** Folds these as another tab does, and waits until nothing moves. */
async function beginWith(page: Page, folded: readonly string[]): Promise<void> {
  await foldOnly(page, folded);
  await soon(async () => {
    await expect(row(page, "b").count()).resolves.toBe(1 - folded.length);
    await expect(moving(page)).resolves.toBe(0);
  });
}

/** How far each row is from the end of the one above it, in whole pixels. */
const gapsOf = (rows: Layout): number[] =>
  rows
    .slice(1)
    .map(({ top }, place) =>
      Math.abs(
        Math.round(top - (rows[place]?.top ?? 0) - (rows[place]?.height ?? 0)),
      ),
    );

/** The rows that are not where they were, or not as high, by a pixel or more. */
const jumpsOf = (before: Layout, after_: Layout): Layout =>
  after_.filter(({ id, top, height }) => {
    const was = before.find((one) => one.id === id);
    return (
      was === undefined ||
      Math.abs(top - was.top) >= 1 ||
      Math.abs(height - was.height) >= 1
    );
  });

/** Whether each row is open that a screen reader gets. It is from Chrome itself, since Playwright's own list has what is `inert` too. */
async function heardRows(page: Page): Promise<unknown[]> {
  const chrome = await page.context().newCDPSession(page);
  const { nodes } = await chrome.send("Accessibility.getFullAXTree");
  return nodes
    .filter(({ ignored, role }) => !ignored && role?.value === "row")
    .map(
      ({ properties = [] }) =>
        properties.find(({ name }) => name === "expanded")?.value
          .value as unknown,
    );
}

/** Notes each row that Svelte moves, for `markOf`. It runs in the page. */
function noteMotion(): void {
  const moved: string[] = [];
  Object.assign(globalThis, { mark: moved });
  // oxlint-disable-next-line typescript/unbound-method -- The proxy calls it on the element that it was called on.
  Element.prototype.animate = new Proxy(Element.prototype.animate, {
    apply: (
      animate,
      element: HTMLElement,
      given: Parameters<Element["animate"]>,
    ): Animation => {
      const animation = Reflect.apply(animate, element, given);
      if (Number(animation.effect?.getTiming().duration) > 0) {
        moved.push(element.dataset["agent"] ?? "none");
      }
      return animation;
    },
  });
}

const words = {
  waiting: "Needs permission",
  working: "Working",
  idle: "Idle",
  unknown: "Unknown",
} as const;
type Shown = keyof typeof words;
const statuses: readonly Shown[] = ["waiting", "working", "idle", "unknown"];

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
  await soon(async () => {
    const said = await Promise.all(
      agents.map(async ({ id }) =>
        row(page, id).locator(".word").textContent(),
      ),
    );
    expect(new Set(said)).toStrictEqual(new Set([word]));
  });
}

const noFill = "rgba(0, 0, 0, 0)";

/** How much more green a color is than anything else. */
function greenness(color: string): number {
  const [red = 0, green = 0, blue = 0] = (color.match(/\d+/gu) ?? []).map(
    Number,
  );
  return green - Math.max(red, blue);
}

const anchors = async (within: Locator): Promise<number> =>
  within.locator("a").count();

describe("The tree in a browser", () => {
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
      see(
        part(page, "tree").getByRole("heading", {
          name: "OpsFloor watches no machine",
        }),
      ),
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
    const machine = part(page, "tree")
      .getByRole("heading", { level: 2 })
      .locator("bdi");
    await expect(machine.textContent()).resolves.toBe(markup);
    await expect(isBrokenInto(page)).resolves.toBe(false);
  });

  const keeper = "4b235b6f-78df-5ee6-a84d-dc9140ddb909";
  const architect = "e8b430e1-965e-5b83-8eeb-c6ffb8282ea2";
  const lead = "e2ccb722-2e45-520a-94e6-1da1dda7e1e3";
  const reader = "cae1a593-7d35-54f1-8313-20653c9f0333";

  it("The made-up story has three agents that nobody hears from after 54 s", async () => {
    const { page, standIn } = await open({ time: "2026-01-01T12:01:00Z" });
    standIn.send(...storyUntil(54));
    await part(page, "tree")
      .getByRole("heading", { name: "Laptop does not report" })
      .waitFor();
    await page.getByRole("banner").getByText("3 unknown").waitFor();
    const top = row(page, keeper);
    const first = row(page, architect);
    const second = row(page, lead);
    const third = row(page, reader);
    await shows(page, keeper, ` ${architect}`, `  ${lead}`, `   ${reader}`);
    await expect(
      see(
        exactly(top, "Unknown"),
        exactly(first, "Lighthouse architect"),
        exactly(first, "Unknown"),
        exactly(first, "Runs 2 commands"),
        exactly(first, "Opus/high"),
        exactly(second, "Lamp dev lead"),
        exactly(second, "Unknown"),
        exactly(second, "#0007"),
        exactly(second, "Astra/high"),
        exactly(third, "Sol 6.1/low"),
      ),
    ).resolves.toBe(true);
    await expect(isBrokenInto(page)).resolves.toBe(false);
  });

  it("The made-up story ends with everybody back, in four levels", async () => {
    const { page, standIn } = await open({ time: "2026-01-01T12:02:00Z" });
    standIn.send(...storyUntil(Number.POSITIVE_INFINITY));
    await page.locator('[data-light="calm"]').waitFor();
    const [first, second, third, fourth] = [
      row(page, keeper),
      row(page, architect),
      row(page, lead),
      row(page, reader),
    ];
    await expect(
      see(
        exactly(first, "Idle"),
        exactly(second, "Working"),
        exactly(third, "Idle"),
        exactly(fourth, "Working"),
      ),
    ).resolves.toBe(true);
    await shows(page, keeper, ` ${architect}`, `  ${lead}`, `   ${reader}`);
    await expect(
      part(page, "tree").getByText("does not report").count(),
    ).resolves.toBe(0);
  });

  it("A card is a link with its number, and its title in the tooltip", async () => {
    const url = "http://127.0.0.1:8811/board/made-up";
    const good = card("#0007", { title: markup, url });
    const bad = card("#0008", { url: "http://example.com/made-up" });
    const { page } = await open({
      floor: all([
        agent("good", { ticket: good }),
        agent("bad", { ticket: bad }),
      ]),
    });
    const link = row(page, "good").getByRole("link", { name: "#0007" });
    await expect(link.getAttribute("href")).resolves.toBe(url);
    await expect(link.getAttribute("target")).resolves.toBe("_blank");
    await expect(link.getAttribute("title")).resolves.toBe(markup);
    await row(page, "bad").locator(".number").waitFor();
    await expect(anchors(row(page, "bad"))).resolves.toBe(0);
  });

  it.for([
    { name: "light", options: { colorScheme: "light" } },
    { name: "dark", options: { colorScheme: "dark" } },
    { name: "high contrast", options: { forcedColors: "active" } },
  ] as const)(
    "An agent whose card calls looks like one that waits, whatever it does, in $name",
    async ({ options }) => {
      const doing = ["idle", "working", "unknown", "ended"] as const;
      const { page } = await open({
        ...options,
        time: "2026-01-01T12:10:00Z",
        timezoneId: "America/New_York",
        floor: [
          at(laptop()),
          now(agent("waits"), "waiting"),
          ...all(doing.map((status) => agent(status, { status }))),
          lit({ calls: doing.map((id) => call(id, { agent: id })) }),
        ],
      });
      await exactly(page.getByRole("banner"), "5 waiting").waitFor();
      const wanted = await lookOf(row(page, "waits"));
      const shape = await row(page, "waits").locator(".status svg").innerHTML();
      const { fill: ground } = await lookOf(page.getByRole("banner"));
      expect(stands(wanted.fill, ground)).toBe(true);
      for (const id of doing) {
        const its = row(page, id);
        await expect(lookOf(its)).resolves.toStrictEqual(wanted);
        await expect(its.locator(".status svg").innerHTML()).resolves.toBe(
          shape,
        );
        await exactly(its, "Needs you since 7:02am").waitFor();
      }
    },
  );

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
        shape: await row(page, id).locator(".status svg").innerHTML(),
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
    await expect(linesOf(page)).resolves.toStrictEqual([
      "root",
      " one",
      "  two",
      "   three",
      "    four",
      "     five",
      " orphan",
    ]);
  });

  it("A silent machine with no agent is not shown as calm", async () => {
    const { page } = await open({
      floor: [at(laptop({ reporting: false }))],
    });
    await expect(
      see(
        part(page, "tree").getByRole("heading", {
          name: "Laptop does not report",
        }),
        part(page, "tree").getByText("nobody is watching"),
      ),
    ).resolves.toBe(true);
    await expect(
      part(page, "tree").getByText("No agent is running").count(),
    ).resolves.toBe(0);
  });

  it("A machine that reports, with no agent, says that none is running", async () => {
    const { page } = await open({ floor: [at(laptop())] });
    const said = exactly(part(page, "tree"), "No agent is running.");
    await expect(see(said)).resolves.toBe(true);
  });

  it("A link is there only for claude://, codex://threads/ and https://", async () => {
    const good = [
      "claude://resume?session=made-up",
      "codex://threads/made-up",
      "https://example.com/made-up",
    ];
    const bad = [
      // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT make a link of it.
      "javascript:document.title='Broken into'",
      "data:text/html,made-up",
      "http://example.com/made-up",
      "codex://settings",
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
    await expect(Promise.all(others)).resolves.toStrictEqual(bad.map(() => 0));
  });

  it.for(
    [400, 860, 1600].flatMap((width) => [
      { width, day: "that day", time: "2026-01-01T12:10:00Z" },
      { width, day: "the day after", time: "2026-01-02T12:10:00Z" },
    ]),
  )(
    "News about one agent moves no other one, at $width pixels on $day",
    async ({ width, time }) => {
      const { page, standIn } = await open({
        viewport: { width, height: 900 },
        timezoneId: "America/New_York",
        time,
        floor: [at(laptop()), ...all(busyFloor)],
      });
      await row(page, "silent").waitFor();
      const before = await layout(page);
      stir(standIn, busyFloor, 200);
      // And then all of them at each status in turn, which also shows that the changes above have arrived.
      for (const status of statuses) {
        standIn.send(...busyFloor.map((one) => now(one, status)));
        await allSay(page, busyFloor, words[status]);
        await expect(layout(page)).resolves.toStrictEqual(before);
      }
      const bare = { commands: 0, ticket: null, open_url: null, model: null };
      const full = {
        commands: 12,
        ticket: card("#0007", { title: oneLongWord }),
        open_url: "https://example.com/made-up",
        model: oneLongWord,
        folder: oneLongWord,
      };
      for (const [different, sign] of [
        [bare, "Model not known, effort high"],
        [full, `${oneLongWord}/high`],
      ] as const) {
        standIn.send(
          ...all(
            busyFloor.map((one) => ({ ...one, effort: "high", ...different })),
          ),
        );
        const shown = part(page, "tree")
          .locator(".model bdi")
          .getByText(sign, { exact: true });
        await soon(async () => {
          await expect(shown.count()).resolves.toBe(busyFloor.length);
        });
        await expect(layout(page)).resolves.toStrictEqual(before);
      }
    },
  );

  it.for([400, 1600])(
    "A text of 3000 letters makes no row higher, at %i pixels",
    async (width) => {
      const endless = `${"rope ".repeat(300)}${"a".repeat(1500)}`;
      const ticket = card(endless, { title: endless });
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: all([
          agent("short"),
          agent("titled", { title: endless, project: endless, model: endless }),
          agent("placed", { title: null, folder: endless, ticket }),
        ]),
      });
      await row(page, "placed").waitFor();
      const rows = await layout(page);
      expect(new Set(rows.map(({ height }) => height)).size).toBe(1);
      // Nor does a text run over the row below.
      const spilled = await page
        .locator("[data-agent]")
        .evaluateAll((found) =>
          found.filter((one) => one.scrollHeight > one.clientHeight),
        );
      expect(spilled).toHaveLength(0);
      const tooltip = row(page, "titled").locator(".title");
      await expect(tooltip.getAttribute("title")).resolves.toBe(endless);
    },
  );

  it.for([
    { name: "light", options: { colorScheme: "light" } },
    { name: "dark", options: { colorScheme: "dark" } },
    { name: "high contrast", options: { forcedColors: "active" } },
  ] as const)(
    "Only a row that waits is filled with a color, in $name",
    async ({ options }) => {
      const { page } = await open({ ...options, floor: all(busyFloor) });
      await row(page, "silent").waitFor();
      const ids = [
        "lead",
        "harbor",
        "architect",
        "counter",
        "silent",
        "orphan",
      ];
      const looks = await Promise.all(
        ids.map(async (id) => lookOf(row(page, id))),
      );
      const ground = await lookOf(page.getByRole("banner"));
      const [permission, answer, ...others] = looks.map(({ fill }) =>
        stands(fill, ground.fill),
      );
      expect([permission, answer]).toStrictEqual([true, true]);
      expect(others).toStrictEqual([false, false, false, false]);
    },
  );

  it.for(["light", "dark"] as const)(
    "Working is green, and unknown looks like nothing else, in %s",
    async (colorScheme) => {
      const { page } = await open({ colorScheme, floor: all(busyFloor) });
      await row(page, "silent").waitFor();
      const [working, idle, unknown] = await Promise.all(
        ["architect", "counter", "silent"].map(async (id) =>
          lookOf(row(page, id)),
        ),
      );
      const word = working?.word;
      expect(word).toSatisfy((color: string) => greenness(color) > 40);
      expect(working?.edge).toBe(`solid ${word}`);
      expect(idle).toMatchObject({ pattern: "none", edge: `solid ${noFill}` });
      expect(unknown?.edge).toBe(`dashed ${unknown?.word}`);
      expect(unknown?.pattern).toMatch(/gradient/u);
    },
  );

  it("On a lost page nothing is told as if it were true now", async () => {
    const { page, stop } = await open({
      losesConnection: true,
      floor: [at(laptop()), ...all(busyFloor)],
    });
    await row(page, "silent").waitFor();
    await stop();
    await noAnswer(page).waitFor();
    const said = await part(page, "tree").locator(".word").allTextContents();
    expect(said.toSorted()).toStrictEqual([
      "Ended",
      "Needed an answer",
      "Needed permission",
      "Unknown",
      "Was idle",
      "Was idle",
      "Was working",
      "Was working",
    ]);
    const banner = page.getByRole("banner");
    await expect(see(banner.getByText("Last known:"))).resolves.toBe(true);
    // The count of those that waited has no color either.
    await expect(
      banner.evaluate((one) => getComputedStyle(one).filter),
    ).resolves.toBe("grayscale(1)");
  });

  it("An empty list on a lost page is told as the past", async () => {
    const { page, stop } = await open({
      losesConnection: true,
      floor: [at(laptop())],
    });
    await part(page, "tree").getByText("No agent is running.").waitFor();
    await stop();
    const said = part(page, "tree").getByText(
      "No agent was running when the last news came.",
    );
    await expect(see(said)).resolves.toBe(true);
    await expect(
      part(page, "tree").getByText("No agent is running").count(),
    ).resolves.toBe(0);
  });

  it("What a newer OpsFloor says of an agent hides nobody", async () => {
    const { page, standIn } = await open({ floor: [at(laptop())] });
    const waiting = { status: "waiting", waiting_for: "payment" };
    standIn.send(
      fromTheFuture(agent("payer"), waiting),
      fromTheFuture(agent("dreamer"), { status: "dreaming" }),
      now(agent("one"), "waiting"),
      now(agent("two"), "waiting"),
    );
    await exactly(page.getByRole("banner"), "3 waiting").waitFor();
    const said = await part(page, "tree").locator(".word").allTextContents();
    // In the order of the titles: dreamer, one, payer, two.
    expect(said).toStrictEqual([
      "Unknown",
      "Needs permission",
      "Waiting",
      "Needs permission",
    ]);
    const { fill } = await lookOf(row(page, "payer"));
    await expect(lookOf(row(page, "one"))).resolves.toMatchObject({ fill });
    const { pattern } = await lookOf(row(page, "dreamer"));
    expect(pattern).toMatch(/gradient/u);
  });

  it("A model or an effort that is left out is shown as not known", async () => {
    const nothing = { model: undefined, effort: undefined };
    const { page } = await open({
      floor: [
        at(laptop()),
        fromTheFuture(agent("neither"), nothing),
        fromTheFuture(agent("model"), { effort: undefined }),
      ],
    });
    await row(page, "model").waitFor();
    const model = row(page, "neither").locator(".model");
    await expect(model.locator("bdi").textContent()).resolves.toBe(
      "Model not known",
    );
    await expect(model.getAttribute("class")).resolves.toMatch(/missing/u);
    await expect(
      row(page, "model").locator(".model bdi").textContent(),
    ).resolves.toBe("Opus ?");
    await expect(
      row(page, "neither").locator(".runs").getAttribute("title"),
    ).resolves.toBe("Model not known, Standard speed");
  });

  it.for(
    Object.entries(fonts).flatMap(([font, letters]) =>
      [1600, 1720, 2560].map((width) => ({ font, letters, width })),
    ),
  )(
    "Every model's name is whole at $width pixels, with $font",
    async ({ letters, width }) => {
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(modelFloor)],
      });
      await row(page, "nameless").waitFor();
      await page.evaluate(widen, letters);
      // Their titles have them in the order of the list.
      await expect(page.evaluate(modelCells)).resolves.toStrictEqual(
        models.map(({ id, said, also }) => ({ id, said, also, isWhole: true })),
      );
    },
  );

  it.for([
    { width: 400, still: ["y"], also: "Speed not known" },
    { width: 600, still: ["y"], also: "Speed ?" },
    { width: 900, still: ["x", "y"], also: "Speed ?" },
    { width: 1280, still: ["x", "y"], also: "Speed ?" },
    { width: 1600, still: ["x", "y"], also: "Speed not known" },
  ] as const)(
    "A speed has its mark or its words, and moves no row, at $width pixels",
    async ({ width, still, also }) => {
      const { page, standIn } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), is(agent("one")), is(agent("two"))],
      });
      const cell = row(page, "one").locator(".runs");
      const name = cell.locator("bdi");
      await name.waitFor();
      const rows = await layout(page);
      const place = await placeOf(name);
      const seen: unknown[] = [];
      for (const [speed, whole] of [
        ["standard", "Standard speed"],
        ["fast", "Fast"],
        ["ultrafast", "Ultrafast"],
        [null, "Speed not known"],
      ] as const) {
        standIn.send(is(agent("one", { speed })));
        await soon(async () => {
          await expect(cell.getAttribute("title")).resolves.toBe(
            `opus/high, ${whole}`,
          );
        });
        const marks = await cell.locator("svg title").allTextContents();
        const cells = await page.evaluate(modelCells);
        seen.push([...marks, cells[0]?.also]);
        await expect(layout(page)).resolves.toStrictEqual(rows);
        const there = await placeOf(name);
        expect(still.map((side) => there[side])).toStrictEqual(
          still.map((side) => place[side]),
        );
      }
      expect(seen).toStrictEqual([
        [""],
        ["Fast", ""],
        ["Ultrafast", ""],
        [also],
      ]);
    },
  );

  it("A screen reader gets the short name, the speed, and the lab's own name, each once", async () => {
    const { page } = await open({
      viewport: { width: 1000, height: 900 },
      floor: [at(laptop()), ...all(modelFloor)],
    });
    await row(page, "nameless").waitFor();
    const chrome = await page.context().newCDPSession(page);
    const { nodes } = await chrome.send("Accessibility.getFullAXTree");
    const cells = nodes
      .filter(({ role }) => role?.value === "gridcell")
      .map(({ name, description }) => [
        name?.value as unknown,
        description?.value as unknown,
      ]);
    expect(cells).toContainEqual([
      "Ultrafast Astra 6.2/persistent",
      "gpt-6.2-astra",
    ]);
    expect(cells).toContainEqual([
      "Luna 5.6/medium Speed not known",
      "gpt-5.6-luna",
    ]);
    // Here the row has the lab's own name itself.
    expect(cells).toContainEqual([
      "gpt-6.3-astra-mini/medium Speed not known",
      undefined,
    ]);
    expect(cells).toContainEqual([
      "Fast gpt-6.3-astra-preview-large/medium",
      undefined,
    ]);
  });

  it("The old latest model gets its version when a newer one appears, and keeps it", async () => {
    const { page, standIn } = await open({
      floor: [at(laptop()), is(agent("old", { model: "claude-opus-5-6" }))],
    });
    const name = row(page, "old").locator(".model bdi");
    await expect(name.textContent()).resolves.toBe("Opus/high");
    standIn.send(is(agent("new", { model: "claude-opus-99" })));
    await exactly(row(page, "new"), "Opus 99/high").waitFor();
    await expect(name.textContent()).resolves.toBe("Opus 5.6/high");
    standIn.send(left("new"));
    await soon(async () => {
      await expect(row(page, "new").count()).resolves.toBe(0);
    });
    await expect(name.textContent()).resolves.toBe("Opus 5.6/high");
  });

  it.for([400, 860, 1000, 1280, 1720])(
    "Fifteen dev leads are in the order of their numbers, and each number is in view, at %i pixels",
    async (width) => {
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(crowd)],
      });
      await shows(
        page,
        "guard",
        " head",
        "  lead-1",
        "  lead-2",
        "  lead-3",
        "  lead-4",
        "   review",
        "   photos",
        "  lead-5",
        "  lead-6",
        "  lead-7",
        "  lead-8",
        "  lead-9",
        "   steps",
        "  lead-10",
        "  lead-11",
        "  lead-12",
        "  lead-13",
        "  lead-14",
        "  lead-15",
      );
      await expect(
        row(page, "lead-10").locator(".title .stays").allTextContents(),
      ).resolves.toStrictEqual(["10"]);
      expect(confused(await page.evaluate(readings))).toStrictEqual([]);
    },
  );

  it.for(
    Object.entries(teams).flatMap(([names, team]) =>
      Object.entries(fonts).map(([font, letters]) => ({
        names,
        team,
        font,
        letters,
      })),
    ),
  )(
    "No row reads as the one beside it at any width, with $names and $font",
    { timeout: 30_000 },
    async ({ team, letters }) => {
      const { page, standIn } = await open({
        timezoneId: "America/New_York",
        time: "2026-01-01T12:10:00Z",
        floor: [at(laptop()), ...all(team)],
      });
      await page.evaluate(widen, letters);
      const found: string[] = [];
      const look = async (state: string): Promise<void> => {
        for (const width of windows) {
          await page.setViewportSize({ width, height: 900 });
          const rows = await page.evaluate(readings);
          expect(rows.length).toBeGreaterThan(4);
          found.push(
            ...confused(rows).map((one) => `${state} at ${width}: ${one}`),
          );
        }
      };
      const heads = team.filter(({ parent }) => parent === "head");
      const waiting = heads.map((one) => now(one, "waiting"));
      const inside = heads.map(({ id }) => call(id, { agent: `${id}-review` }));
      const tree = part(page, "tree");
      await row(page, "lead-2").waitFor();
      await look("Open");
      await foldOnly(
        page,
        heads.map(({ id }) => id),
      );
      await exactly(tree, "2 folded").first().waitFor();
      await look("Folded");
      standIn.send(lit({ calls: inside }));
      await exactly(tree, "1 of 2 folded needs you").first().waitFor();
      await look("Folded, and one in it calls");
      standIn.send(...waiting);
      await exactly(
        row(page, `lead-${heads.length - 1}`),
        words.waiting,
      ).waitFor();
      await look("Folded, and both call");
      expect(found).toStrictEqual([]);
    },
  );

  it.for([400, 1720])(
    "Both marks stand in the same two columns however deep a row is, at %i pixels",
    async (width) => {
      const chain = ["root", "one", "two", "three", "four"];
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(chainOf(chain))],
      });
      await row(page, "four").waitFor();
      const lefts = await Promise.all(
        chain.map(async (id) =>
          row(page, id)
            .locator(".marks svg")
            .evaluateAll((marks) =>
              marks.map((mark) => mark.getBoundingClientRect().left),
            ),
        ),
      );
      expect(lefts[0]).toHaveLength(2);
      expect(new Set(lefts.map(String)).size).toBe(1);
      const texts = row(page, "one").locator(".marks title");
      await expect(texts.allTextContents()).resolves.toStrictEqual([
        "Anthropic",
        "Laptop",
      ]);
    },
  );

  const family = [
    agent("a", { title: "A" }),
    agent("b", { title: "B", parent: "a", open_url: "https://example.com/b" }),
    subagent("c", "b", { title: "C" }),
    agent("d", { title: "D", parent: "a", open_url: "https://example.com/d" }),
    agent("e", { title: "E" }),
  ];
  const waitingLast = now(agent("e", { title: "E" }), "waiting");

  it("What is folded stays folded after a reload, and when the agent leaves and comes back", async () => {
    const { page, standIn } = await open({
      floor: [at(laptop()), ...all(family)],
    });
    await shows(page, "a", " b", "  c", " d", "e");
    await row(page, "b").locator(".fold").click();
    await shows(page, "a", " b", " d", "e");
    await reload(page);
    await shows(page, "a", " b", " d", "e");
    standIn.send(left("c"), left("b"));
    await shows(page, "a", " d", "e");
    standIn.send(...all(family.slice(1, 3)));
    await shows(page, "a", " b", " d", "e");
    // A branch that is new is open.
    standIn.send(is(agent("f", { title: "F", parent: "e" })));
    await shows(page, "a", " b", " d", "e", " f");
    await row(page, "b").getByRole("button", { name: "1 folded" }).click();
    const opened = ["a", " b", "  c", " d", "e", " f"];
    await shows(page, ...opened);
    await reload(page);
    await row(page, "f").waitFor();
    await expect(linesOf(page)).resolves.toStrictEqual(opened);
  });

  it.for([
    { name: "folds", folded: [], lines: ["a", "e"] },
    { name: "opens", folded: ["a"], lines: ["a", " b", "  c", " d", "e"] },
  ])(
    "A branch $name in 200 to 300 ms, with the rows below right behind it",
    async ({ folded, lines }) => {
      const { page } = await open({
        viewport: { width: 1600, height: 900 },
        floor: [at(laptop()), ...all(family)],
      });
      await beginWith(page, folded);
      // Three rows and the arrow.
      const lengths = await clickAndStop(page, "a", 60);
      expect(lengths).toHaveLength(4);
      expect(wrongOf(lengths)).toStrictEqual([]);
      // Each row begins where the one above it ends. The first is open, and the last still closed.
      const rows = await layout(page);
      expect(gapsOf(rows)).toStrictEqual([0, 0, 0, 0]);
      const [top, first] = rows.map(({ height }) => height);
      expect([first, rows.at(-2)?.height]).toStrictEqual([top, 0]);
      await goOn(page);
      await shows(page, ...lines);
    },
  );

  it("What is true is there at the start of a fold", async () => {
    const { page } = await open({
      floor: [
        at(laptop()),
        ...all(family),
        lit({ calls: [call("c", { agent: "c" })] }),
      ],
    });
    await exactly(part(page, "light"), "C").first().waitFor();
    await shows(page, "a", " b", "  c", " d", "e");
    const calling = await part(page, "light").innerHTML();
    await clickAndStop(page, "a", 30);
    const top = row(page, "a");
    await expect(
      see(top.getByText("1 of 3 folded needs you", { exact: true })),
    ).resolves.toBe(true);
    await expect(part(page, "light").innerHTML()).resolves.toBe(calling);
    await expect(focused(page)).resolves.toBe("DIV a");
    // Only the two that stay, and the first of them is folded.
    await expect(heardRows(page)).resolves.toStrictEqual([false, undefined]);
    // The first of those that close is still there for the eye, and takes no click.
    const { x, y } = await placeOf(row(page, "b"));
    const hit = await page.evaluate(
      ([left_, top_]) =>
        document.elementFromPoint(left_, top_)?.closest("[data-agent], section")
          ?.tagName,
      [x + 30, y + 10] as const,
    );
    expect(hit).toBe("SECTION");
  });

  it.for([
    { name: "closes", folded: [] },
    { name: "opens", folded: ["a"] },
  ])(
    "A second click turns a branch around that $name, without a jump",
    async ({ folded }) => {
      const { page } = await open({ floor: [at(laptop()), ...all(family)] });
      await beginWith(page, folded);
      const before = await layout(page);
      await clickAndStop(page, "a", 60);
      const there = await layout(page);
      const lengths = await clickAndStop(page, "a", 0);
      expect(lengths.length).toBeGreaterThan(0);
      expect(jumpsOf(there, await layout(page))).toStrictEqual([]);
      await goOn(page);
      await soon(async () => {
        await expect(moving(page)).resolves.toBe(0);
        await expect(layout(page)).resolves.toStrictEqual(before);
      });
    },
  );

  it("No news is animated, and no first drawing", async () => {
    const { page, standIn } = await open({
      floor: [at(laptop()), ...all(family)],
    });
    await page.addInitScript(noteMotion);
    await reload(page);
    await shows(page, "a", " b", "  c", " d", "e");
    standIn.send(left("c"), is(agent("f", { title: "F", parent: "a" })));
    await shows(page, "a", " b", " d", " f", "e");
    await foldOnly(page, ["a"]);
    await shows(page, "a", "e");
    await expect(markOf(page)).resolves.toStrictEqual([]);

    await clickAndStop(page, "a", 60);
    // News in the middle of it, of a row that is still opening and of a new one.
    standIn.send(left("d"), is(agent("g", { title: "G", parent: "a" })));
    await shows(page, "a", " b", " f", " g", "e");
    await goOn(page);
    await soon(async () => {
      await expect(moving(page)).resolves.toBe(0);
    });
    await shows(page, "a", " b", " f", " g", "e");
    await expect(markOf(page)).resolves.toStrictEqual(["b", "d", "f"]);
  });

  it("Who wants less motion gets none", async () => {
    const { page } = await open({
      reducedMotion: "reduce",
      floor: [at(laptop()), ...all(family)],
    });
    await shows(page, "a", " b", "  c", " d", "e");
    const click = async (): Promise<[number, number]> =>
      row(page, "a")
        .locator(".fold")
        .evaluate((button: HTMLElement) => {
          button.click();
          // The browser starts what CSS moves when it works out how the page looks, and this makes it do so.
          return [
            document.querySelectorAll("[data-agent]").length,
            document.getAnimations().length,
          ];
        });
    await expect(click()).resolves.toStrictEqual([2, 0]);
    await expect(click()).resolves.toStrictEqual([5, 0]);
  });

  it("A page whose storage is blocked still folds, until the next reload", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await page.addInitScript(() => {
      Object.defineProperty(globalThis, "localStorage", {
        get: () => {
          throw new DOMException("Blocked", "SecurityError");
        },
      });
    });
    await reload(page);
    await row(page, "b").locator(".fold").click();
    await shows(page, "a", " b", " d", "e");
    await reload(page);
    await shows(page, "a", " b", "  c", " d", "e");
    await expect(focused(page)).resolves.toBe("BODY none");
  });

  it.for([
    { name: "light", options: { colorScheme: "light" } },
    { name: "dark", options: { colorScheme: "dark" } },
    { name: "high contrast", options: { forcedColors: "active" } },
  ] as const)(
    "A folded branch with somebody who needs a person looks like a row that does, in $name",
    async ({ options }) => {
      const { page, standIn } = await open({
        ...options,
        floor: [at(laptop()), ...all(family), waitingLast],
      });
      const top = row(page, "a");
      await row(page, "b").locator(".fold").click();
      await top.locator(".fold").click();
      await shows(page, "a", "e");
      await exactly(top, "3 folded").waitFor();
      const calm = await lookOf(top);
      standIn.send(lit({ calls: [call("c", { agent: "c" })] }));
      await exactly(top, "1 of 3 folded needs you").waitFor();
      const { fill, edge, ink } = await lookOf(row(page, "e"));
      await expect(lookOf(top)).resolves.toMatchObject({ fill, edge, ink });
      expect(calm.fill).not.toBe(fill);
      // Its own status is still its own.
      await exactly(top, "Idle").waitFor();
      standIn.send(lit());
      await exactly(top, "3 folded").waitFor();
      await expect(lookOf(top)).resolves.toStrictEqual(calm);
    },
  );

  it("A folded branch does not look calm when somebody in it is unknown", async () => {
    const { page, standIn } = await open({
      floor: [at(laptop()), ...all(family)],
    });
    const top = row(page, "a");
    await top.locator(".fold").click();
    await exactly(top, "3 folded").waitFor();
    standIn.send(is({ ...agent("d", { parent: "a" }), status: "unknown" }));
    await exactly(top, "3 folded, 1 unknown").waitFor();
    expect((await lookOf(top)).edge).toMatch(/^dashed/u);
  });

  it("The count of commands is no link and no button", async () => {
    const busy = { status: "working", commands: 3 } as const;
    const { page } = await open({ floor: all([agent("a", busy)]) });
    await exactly(row(page, "a"), "Runs 3 commands").waitFor();
    await expect(row(page, "a").locator("a, button").count()).resolves.toBe(0);
  });

  it("A row that cannot be drawn costs only itself, says so, and comes back", async () => {
    const { page, standIn } = await open({
      breaks: true,
      floor: [at(laptop()), ...all(family)],
    });
    await shows(page, "a", " b", "  c", " d", "e");
    const [, second] = family;
    const broken = agent("b", second);
    standIn.send(
      fromTheFuture(broken, { ticket: { number: "#0007", url: 7 } }),
      lit({ calls: [call("b", { agent: "b" })] }),
    );
    const its = row(page, "b");
    await exactly(its, "This agent cannot be shown, and needs you").waitFor();
    await shows(page, "a", " b", "  c", " d", "e");
    await exactly(row(page, "a"), "Idle").waitFor();
    await exactly(page.getByRole("banner"), "Live").waitFor();
    // Its color comes from the news, and so does its branch.
    const { fill } = await lookOf(its);
    standIn.send(waitingLast);
    await exactly(row(page, "e"), "Needs permission").waitFor();
    await expect(lookOf(row(page, "e"))).resolves.toMatchObject({ fill });
    await its.locator(".fold").click();
    await shows(page, "a", " b", " d", "e");
    standIn.send(is(broken));
    await exactly(its, "Idle").waitFor();
    await expect(
      part(page, "tree").getByText("cannot be shown").count(),
    ).resolves.toBe(0);
  });

  it("The arrows go through the tree, fold it and open it", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await shows(page, "a", " b", "  c", " d", "e");
    await row(page, "a").focus();
    await expect(
      after(page, "ArrowDown", "ArrowDown", "ArrowRight", "ArrowLeft"),
    ).resolves.toStrictEqual(["b", "c", "c", "b"]);
    await expect(after(page, "ArrowLeft")).resolves.toStrictEqual(["b"]);
    await shows(page, "a", " b", " d", "e");
    await expect(
      after(page, "ArrowDown", "ArrowUp", "ArrowRight"),
    ).resolves.toStrictEqual(["d", "b", "b"]);
    await shows(page, "a", " b", "  c", " d", "e");
    await expect(
      after(page, "ArrowRight", "End", "ArrowDown", "Home", "ArrowUp"),
    ).resolves.toStrictEqual(["c", "e", "e", "a", "a"]);
  });

  it("Tab goes on to the links, and other keys stay the browser's", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await shows(page, "a", " b", "  c", " d", "e");
    await row(page, "a").focus();
    await expect(
      after(page, "Shift+ArrowDown", "ArrowDown"),
    ).resolves.toStrictEqual(["a", "b"]);
    await expect(
      after(page, "Tab", "ArrowDown", "ArrowDown", "Shift+Tab", "ArrowUp"),
    ).resolves.toStrictEqual(["A b", "c", "d", "A b", "a"]);
    await expect(
      page.locator('[data-agent][tabindex="0"]').count(),
    ).resolves.toBe(1);
  });

  it("Enter opens the agent of the row", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await row(page, "d").waitFor();
    await page.evaluate(noteClicks);
    await row(page, "d").focus();
    await page.keyboard.press("Enter");
    await expect(
      page.evaluate(() => Reflect.get(globalThis, "opened") as unknown),
    ).resolves.toBe("https://example.com/d");
  });

  it("No news takes the keyboard's place away", async () => {
    const { page, standIn } = await open({
      floor: [at(laptop()), ...all(family)],
    });
    await shows(page, "a", " b", "  c", " d", "e");
    const [first, second, , fourth] = family;
    await row(page, "d").getByRole("link").focus();
    // Its row moves to another branch, and up.
    standIn.send(is(agent("d", { ...fourth, title: "AA" })));
    await shows(page, "a", " d", " b", "  c", "e");
    await expect(focused(page)).resolves.toBe("A d");
    // The link goes away, and its row has the focus.
    standIn.send(is(agent("d", { ...fourth, title: "AA", open_url: null })));
    await soon(async () => {
      await expect(focused(page)).resolves.toBe("DIV d");
    });
    // The row goes away, and the next one has it, and then the one before.
    standIn.send(left("d"));
    await shows(page, "a", " b", "  c", "e");
    await expect(focused(page)).resolves.toBe("DIV b");
    await row(page, "e").focus();
    standIn.send(left("e"));
    await shows(page, "a", " b", "  c");
    await expect(focused(page)).resolves.toBe("DIV c");
    standIn.send(left("c"), left("b"), left("a"));
    await exactly(part(page, "tree"), "No agent is running.").waitFor();
    await expect(focused(page)).resolves.toBe("SECTION none");
    standIn.send(is(agent("a", first)), is(agent("b", second)));
    await shows(page, "a", " b");
  });

  it("No row moves while somebody points at the tree, and then all is right", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:00:00Z",
      floor: [at(laptop()), ...all(family)],
    });
    await shows(page, "a", " b", "  c", " d", "e");
    await row(page, "d").hover();
    const before = await layout(page);
    standIn.send(
      is(agent("aa", { title: "0" })),
      left("b"),
      at(laptop({ reporting: false })),
      now(agent("e", { title: "New" }), "waiting"),
    );
    // What a row says is new at once, and one that has left does not look as if it still ran.
    await exactly(row(page, "e"), "Needs permission").waitFor();
    await exactly(row(page, "e"), "New").waitFor();
    await exactly(row(page, "b"), "Ended").waitFor();
    await expect(layout(page)).resolves.toStrictEqual(before);
    await page.clock.runFor(5000);
    await shows(page, "aa", "a", " d", "e", "c");
    await part(page, "tree")
      .getByRole("heading", { name: "Laptop does not report" })
      .waitFor();
  });

  it("An empty tree is not held, whatever the pointer does", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:00:00Z",
      floor: [at(laptop())],
    });
    await exactly(part(page, "tree"), "No agent is running.").hover();
    // The page's clock stands still from here on, so that nothing can come by waiting.
    await page.clock.pauseAt(new Date("2026-01-01T12:00:10Z"));
    await exactly(part(page, "tree"), "No agent is running.").dispatchEvent(
      "pointermove",
    );
    standIn.send(is(agent("a")));
    await row(page, "a").waitFor();
    await expect(
      part(page, "tree").getByText("No agent is running").count(),
    ).resolves.toBe(0);
  });

  it.for([400, 780, 1280])(
    "Who is new in a folded branch counts at once, while the rows are held, at %i",
    async (width) => {
      const { page, standIn } = await open({
        viewport: { width, height: 900 },
        time: "2026-01-01T12:00:00Z",
        floor: [at(laptop()), ...all(family)],
      });
      const top = row(page, "a");
      await top.locator(".fold").click();
      await foldOnly(page, ["a", "e"]);
      await shows(page, "a", "e");
      await page.clock.pauseAt(new Date("2026-01-01T12:01:00Z"));
      await row(page, "e").dispatchEvent("pointermove");
      const { fill: calm } = await lookOf(top);
      const before = await layout(page);
      standIn.send(
        is(agent("new", { parent: "b", title: "New" })),
        // This one had nobody in it, and is remembered as folded.
        is(agent("first", { parent: "e", title: "First" })),
        left("c"),
        lit({
          calls: [call("1", { agent: "new" }), call("2", { agent: "first" })],
        }),
      );
      await exactly(top, "1 of 3 folded needs you").waitFor();
      await exactly(row(page, "e"), "1 folded needs you").waitFor();
      const { fill } = await lookOf(top);
      expect(fill).not.toBe(calm);
      await expect(lookOf(row(page, "e"))).resolves.toMatchObject({ fill });
      await expect(layout(page)).resolves.toStrictEqual(before);
      expect(confused(await page.evaluate(readings))).toStrictEqual([]);
    },
  );

  it("A moment that cannot be read is left out, and the row stays yellow", async () => {
    const waits = agent("waits", { status: "waiting", waiting_since: "Soon" });
    const silent = laptop({ reporting: false, seen_at: "Soon" });
    const { page } = await open({
      floor: [
        at(silent),
        is(waits),
        is(agent("calls")),
        is(agent("lost", { status: "unknown", seen_at: "Soon" })),
        lit({ calls: [call("calls", { agent: "calls", began_at: "Soon" })] }),
      ],
    });
    await exactly(row(page, "calls"), "Needs you").waitFor();
    const { fill } = await lookOf(row(page, "calls"));
    await expect(lookOf(row(page, "waits"))).resolves.toMatchObject({ fill });
    await expect(
      part(page, "tree")
        .getByText(/NaN|Since|Last seen|It last/u)
        .count(),
    ).resolves.toBe(0);
  });

  it("A row says that its starter is not in the list, and its project only where that is another one", async () => {
    const { page } = await open({
      floor: all([
        agent("a", { parent: "gone" }),
        agent("b", { parent: "a" }),
        agent("c", { parent: "b", project: "Harbor" }),
        agent("d", { parent: "c", project: null }),
      ]),
    });
    await row(page, "d").waitFor();
    const said = page.getByText("Its starter is not in the list");
    await expect(said.count()).resolves.toBe(1);
    const top = row(page, "a").getByText("Its starter is not in the list");
    await expect(see(top)).resolves.toBe(true);
    const projects = await page
      .locator("[data-agent]")
      .evaluateAll((rows) =>
        rows.map((one) => one.querySelector(".project")?.textContent),
      );
    expect(projects).toStrictEqual([
      "Lighthouse",
      undefined,
      "Harbor",
      "Project not known",
    ]);
  });

  it("A branch that is folded in another tab takes the keyboard to its row", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await row(page, "c").focus();
    await foldOnly(page, ["a"]);
    await shows(page, "a", "e");
    await expect(focused(page)).resolves.toBe("DIV a");
  });

  it("An agent whose title is empty has none", async () => {
    const { page } = await open({ floor: all([agent("a", { title: " " })]) });
    const its = row(page, "a");
    await exactly(its, "No title").waitFor();
    await expect(see(exactly(its, "/work/lighthouse"))).resolves.toBe(true);
  });

  it("Two hundred agents, and a chain of them, are all there and quick", async () => {
    const chain = chainOf(
      Array.from({ length: 100 }, (_, place) => `c${place}`),
    );
    const flat = Array.from({ length: 100 }, (_, place) =>
      agent(`f${place}`, { parent: "f0", status: "working" }),
    );
    const { page, standIn } = await open({
      viewport: { width: 400, height: 900 },
      floor: [at(laptop()), ...all([...chain, ...flat])],
    });
    await soon(async () => {
      await expect(linesOf(page)).resolves.toHaveLength(200);
    });
    await expect(row(page, "c99").getAttribute("aria-level")).resolves.toBe(
      "100",
    );
    await expect(overhang(page)).resolves.toBeLessThanOrEqual(0);
    stir(standIn, flat, 200);
    standIn.send(...flat.map((one) => now(one, "idle")));
    await exactly(page.getByRole("banner"), "200 idle").waitFor();
    await row(page, "f0").locator(".fold").click();
    await exactly(row(page, "f0"), "99 folded").waitFor();
  });

  it("A screen reader gets a tree with levels, places and what is folded", async () => {
    const { page } = await open({ floor: [at(laptop()), ...all(family)] });
    await row(page, "b").locator(".fold").click();
    await shows(page, "a", " b", " d", "e");
    const facts = await page
      .locator("[data-agent]")
      .evaluateAll((rows) =>
        rows.map((one) =>
          [one.ariaLevel, one.ariaPosInSet, one.ariaSetSize, one.ariaExpanded]
            .map(String)
            .join(" "),
        ),
      );
    expect(facts).toStrictEqual([
      "1 1 2 true",
      "2 1 2 false",
      "2 2 2 null",
      "1 2 2 null",
    ]);
    const grid = part(page, "tree").getByRole("treegrid", {
      name: "Agents, each under the one that started it",
    });
    await expect(grid.ariaSnapshot()).resolves.toContain(
      'row "Anthropic Laptop Idle 1 folded B',
    );
  });

  it.runIf(screenshots !== "")(
    "Pictures of the tree",
    async () => {
      await mkdir(pictures, { recursive: true });
      for (const colorScheme of ["light", "dark"] as const) {
        for (const width of [400, 780, 1000, 1280, 1600, 1720]) {
          for (const { name, events, folded } of scenes) {
            const { page } = await open({
              colorScheme,
              viewport: { width, height: 900 },
              timezoneId: "America/New_York",
              time: "2026-01-01T12:10:00Z",
              floor: events,
            });
            const take = async (state: string): Promise<void> => {
              const file = `${name}-${state}-${colorScheme}-${width}.png`;
              await page.screenshot({
                path: path.join(pictures, file),
                fullPage: true,
              });
            };
            await page.locator("[data-agent]").first().waitFor();
            await take("open");
            for (const id of folded) {
              await row(page, id).locator(".fold").click();
            }
            await page.mouse.move(0, 0);
            await page.evaluate(() => {
              scrollTo(0, 0);
            });
            await take("folded");
          }
        }
      }
      await expect(readdir(pictures)).resolves.toHaveLength(120);
    },
    120_000,
  );
});
