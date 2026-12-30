// The light in a real browser, against the stand-in.
/// <reference lib="dom" />
import { access, mkdir, readdir, readFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import type { Locator, Page } from "playwright-core";
import { describe, expect, it } from "vitest";
import type { Light } from "../../src/api/types.ts";
import {
  agent,
  busyFloor,
  busyLight,
  call,
  card,
  clearFloor,
  laptop,
  light,
  silentLaptop,
  storyUntil,
} from "../made-up.ts";
import {
  all,
  at,
  exactly,
  faintTexts,
  is,
  isBrokenInto,
  layout,
  left,
  lit,
  lookOf,
  markup,
  noAnswer,
  now,
  open,
  part,
  placeOf,
  row,
  type Setup,
  see,
  soon,
} from "./setup.ts";

const screenshots = process.env["OPSFLOOR_SCREENSHOTS"] ?? "";
/** Beside those of the page as a whole, which counts what is in its folder. */
const pictures = `${screenshots}-light`;

/** A moment of the made-up story for each picture, in seconds. */
const moments = {
  calm: 1,
  on: 6,
  "not-known": 54,
  "on-and-maybe-more": 56,
} as const;

const schemes = ["light", "dark"] as const;

/** A picture of the whole window at a moment of the story, and gives its file. */
async function takePicture(
  name: keyof typeof moments,
  colorScheme: "light" | "dark",
  width: number,
  different: Setup = {},
): Promise<string> {
  const { page } = await open({
    colorScheme,
    viewport: { width, height: 900 },
    timezoneId: "America/New_York",
    time: "2026-01-01T12:05:00Z",
    reducedMotion: "reduce",
    floor: storyUntil(moments[name]),
    ...different,
  });
  await page.locator("[data-light] h2").waitFor();
  const kind = different.forcedColors === undefined ? "" : "-forced-colors";
  const file = path.join(
    pictures,
    `${name}-${colorScheme}-${width}${kind}.png`,
  );
  await page.screenshot({ path: file });
  return file;
}

/** All of these at 5 percent of their size, as the browser shrinks them, and beside each the same dots enlarged so that one can judge them. */
async function shrink(files: readonly string[], to: string): Promise<void> {
  const { page } = await open({
    bypassCSP: true,
    viewport: { width: 900, height: 700 },
  });
  const encoded = await Promise.all(
    files.map(async (file) => readFile(file, "base64")),
  );
  await page.setContent('<body style="background:#777;margin:8px"></body>');
  await page.evaluate(async (shots) => {
    for (const one of shots) {
      const image = new Image();
      image.src = `data:image/png;base64,${one}`;
      await image.decode();
      const small = document.createElement("canvas");
      small.width = Math.round(image.naturalWidth / 20);
      small.height = Math.round(image.naturalHeight / 20);
      const pen = small.getContext("2d");
      if (pen !== null) {
        pen.imageSmoothingQuality = "high";
        pen.drawImage(image, 0, 0, small.width, small.height);
      }
      const large = new Image();
      large.src = small.toDataURL();
      await large.decode();
      large.width = small.width * 4;
      Object.assign(large.style, {
        imageRendering: "pixelated",
        margin: "8px",
      });
      small.style.margin = "8px";
      document.body.append(small, large);
    }
  }, encoded);
  await page.screenshot({ path: to, fullPage: true });
}

const shows = (page: Page, state: Light["state"]): Locator =>
  page.locator(`[data-light="${state}"]`);

const entry = (page: Page, id: string): Locator =>
  page.locator(`[data-call="${id}"]`);

/** The part of the light that has its color. */
const sign = (page: Page): Locator => page.locator("[data-light] .sign");

const chat = "https://example.com/made-up-chat";

/** What the browser's tab shows: its title, and which icon. */
async function tabOf(
  page: Page,
): Promise<{ title: string; icon: string | undefined }> {
  const href = await page.locator('link[rel="icon"]').getAttribute("href");
  return {
    title: await page.title(),
    icon: /\/assets\/(?<name>[a-z]+)-[^/]*\.svg$/u.exec(href ?? "")?.groups?.[
      "name"
    ],
  };
}

const notKnown = { title: "STALE | OpsFloor", icon: "unknown" };

/** What the page says instead of everything else. */
const cannotShow = (page: Page): Locator =>
  page.getByRole("heading", {
    name: "This page cannot show what OpsFloor sent",
  });

/** The entries from top to bottom, those too whose calls are over. */
const ids = async (page: Page): Promise<(string | undefined)[]> =>
  page
    .locator("[data-light] [data-call], [data-light] [data-gone]")
    .evaluateAll((entries: readonly HTMLElement[]) =>
      entries.map(({ dataset }) => dataset["call"] ?? dataset["gone"]),
    );

/** Scrolls the list to its end, and waits until the page has heard of it. */
async function scrollToEnd(list: Locator): Promise<void> {
  await list.evaluate((one) => {
    one.scrollTop = one.scrollHeight;
  });
  await list
    .page()
    .waitForFunction(
      () =>
        document.querySelector<HTMLElement>("[data-light] .list > div")?.style
          .minBlockSize !== "",
    );
}

/** Whether all of an entry is where a person sees it. */
async function entryIsInView(page: Page, id: string): Promise<boolean> {
  const its = await placeOf(entry(page, id));
  const list = await placeOf(page.locator("[data-light] .list"));
  return its.y >= list.y - 1 && its.y + its.height <= list.y + list.height + 1;
}

/** Whether a person finds a call: it is in view, or else the sign says where it is. */
async function isFoundBySign(page: Page, id: string): Promise<boolean> {
  if (await entryIsInView(page, id)) {
    return true;
  }
  const way = sign(page).getByRole("button", { name: "Show it below" });
  await way.waitFor();
  return true;
}

/** Whether all words of the sign are in it. */
async function hasRoom(page: Page): Promise<boolean> {
  const frame = await placeOf(sign(page));
  const words = await placeOf(page.locator("[data-light] .words"));
  const overhang = await sign(page).evaluate(
    (one) => one.scrollWidth - one.clientWidth,
  );
  return (
    words.y >= frame.y &&
    words.y + words.height <= frame.y + frame.height &&
    words.x + words.width <= frame.x + frame.width &&
    overhang <= 0
  );
}

const colorsOf = (color: string): number[] =>
  (color.match(/\d+/gu) ?? []).map(Number);

/** Whether a color is yellow, and not orange: nearly as much green as red, and much less blue. */
function isYellow(color: string): boolean {
  const [red = 0, green = 0, blue = 0] = colorsOf(color);
  return red > 200 && green > 0.8 * red && blue < 0.4 * red;
}

/** What the sign's stripes are: whether they slant and nothing takes their color, and whether each is yellow. */
async function tapeOf(page: Page): Promise<object> {
  const { pattern } = await lookOf(sign(page));
  const filters = await sign(page).evaluate((from) => {
    const found: string[] = [];
    for (
      let one: Element | null = from;
      one !== null;
      one = one.parentElement
    ) {
      found.push(getComputedStyle(one).filter);
    }
    return [...new Set(found)];
  });
  const colors = new Set(pattern.match(/rgb\([^)]*\)/gu));
  return {
    slants: pattern.startsWith("repeating-linear-gradient(-45deg"),
    filters,
    yellow: [...colors].map((color) => isYellow(color)),
  };
}
const caution = { slants: true, filters: ["none"], yellow: [false, true] };

/** What moves on a light that is on. */
const moving = async (
  reducedMotion: "no-preference" | "reduce",
): Promise<string> => {
  const { page } = await open({
    reducedMotion,
    floor: [lit({ calls: [call("1")] })],
  });
  const flash = page.locator("[data-light] .flash");
  await flash.waitFor({ state: "attached" });
  return flash.evaluate((one) => getComputedStyle(one).animationName);
};

/** Chats of another lab at work. One has a title that is far too long. */
const chats = [
  "Lamp dev lead",
  "Make the harbor's rope store sort its ropes by length, and not by the day on which somebody brought them",
  "Which paint is right for the tower?",
  "Oil the hinges",
  "Count the boats",
  "Draw a map of the harbor",
  "Try the fog horn",
  "Read the tide tables again",
  "Mend the north pier",
  "Look at the lens",
  "Night shift notes",
  "Plan the winter stores",
].map((title, place) =>
  agent(`chat-${place}`, { title, lab: "openai", status: "working" }),
);
const firstChats = (count: number): string[] =>
  chats.slice(0, count).map(({ id }) => id);

/** What the light can be, with nobody whose prompts would be missed. */
const states = [
  light({ calls: [call("1", { answer_url: chat })] }),
  light(),
  light({ gaps: [silentLaptop] }),
];

/** The words about the chats whose prompts would be missed. */
const missed = (page: Page): Locator =>
  page.locator("[data-light] [data-missed]");

const guide = (page: Page): Locator =>
  missed(page).getByRole("link", { name: "Set up the hook" });

/** Whether all of these are in the window and in the light, and nothing lies over them. */
async function areInView(page: Page, within: Locator): Promise<boolean> {
  return within.evaluateAll(
    (ones, height) =>
      ones.length > 0 &&
      ones.every((one) => {
        const { top, bottom, left: start } = one.getBoundingClientRect();
        return [top + 2, bottom - 2].every(
          (y) =>
            y >= 0 &&
            y <= height &&
            one.contains(document.elementFromPoint(start + 14, y)),
        );
      }),
    page.viewportSize()?.height ?? 0,
  );
}

/** Waits until the words are there, and each that needs no scrolling is in view: how many, what to do, and which are the first two. */
async function seeMissed(page: Page, chatCount: number): Promise<string> {
  const words = missed(page).locator("h3, p, li:nth-child(-n + 2), small");
  await soon(async () => {
    await expect(missed(page).locator("bdi").count()).resolves.toBe(chatCount);
    await expect(areInView(page, words)).resolves.toBe(true);
  });
  return (await missed(page).locator("h3").textContent()) ?? "";
}

/** The names of the chats that a person sees now, each whole in its height. */
const namesInView = async (page: Page): Promise<string[]> =>
  missed(page)
    .locator("ul")
    .evaluate((list) => {
      const frame = list.getBoundingClientRect();
      return [...list.querySelectorAll("li")]
        .filter((one) => {
          const { top, bottom } = one.getBoundingClientRect();
          return top >= frame.top - 1 && bottom <= frame.bottom + 1;
        })
        .map((one) => one.querySelector("bdi")?.textContent ?? "");
    });

/** What the page says about those that are not in view, or nothing when all are. */
const moreOf = async (page: Page): Promise<string> =>
  (await missed(page).locator("small").allTextContents()).join("");

/** Every name that a person gets to see who takes this step until nothing is below. */
async function readAll(
  page: Page,
  step: () => Promise<void>,
): Promise<Set<string>> {
  /** What the page says after the step. */
  const after = async (last: string): Promise<string> =>
    soon(async () => {
      const more = await moreOf(page);
      expect(more).not.toBe(last);
      return more;
    });
  const seen = new Set(await namesInView(page));
  let more = await moreOf(page);
  while (more.startsWith("And ")) {
    await step();
    more = await after(more);
    for (const name of await namesInView(page)) {
      seen.add(name);
    }
  }
  return seen;
}

/** The same with the wheel over the names, as Windows turns it. */
async function readByWheel(page: Page): Promise<Set<string>> {
  await missed(page).locator("ul").hover();
  const seen = await readAll(page, async () => page.mouse.wheel(0, 100));
  await page.mouse.move(0, 0);
  return seen;
}

/** All that the words about missed prompts must leave as it is: the look and the size of the sign, the tab, and where each call is. */
async function lightItself(page: Page): Promise<object> {
  return {
    look: await lookOf(sign(page)),
    size: await placeOf(sign(page)),
    tab: await tabOf(page),
    leads: await sign(page).getByRole("button").count(),
    calls: await page.locator("[data-light] [data-call]").evaluateAll((ones) =>
      ones.map((one) => {
        const { x, y, width, height } = one.getBoundingClientRect();
        return { x, y, width, height };
      }),
    ),
  };
}

/** The light in each state, with none, one and twelve chats whose prompts it would miss, on one sheet. */
async function takeSheet(
  colorScheme: "light" | "dark",
  width: number,
): Promise<void> {
  const { page, standIn } = await open({
    colorScheme,
    viewport: { width, height: 900 },
    timezoneId: "America/New_York",
    time: "2026-01-01T12:05:00Z",
    reducedMotion: "reduce",
    floor: [at(laptop()), ...all(chats)],
  });
  const shots: string[] = [];
  for (const state of states) {
    for (const count of [0, 1, 12]) {
      standIn.send(lit({ ...state, prompts_unseen: firstChats(count) }));
      await shows(page, state.state).waitFor();
      await soon(async () => {
        await expect(missed(page).locator("bdi").count()).resolves.toBe(count);
      });
      const shot = await part(page, "light").screenshot();
      shots.push(shot.toString("base64"));
      // A call that is over leaves its place after a while, and the next state begins without it.
      standIn.send(lit());
      await shows(page, "calm").waitFor();
      await page.clock.runFor(3100);
    }
  }
  const { page: sheet } = await open({ bypassCSP: true });
  await sheet.setContent(
    `<body style="background:#777;margin:8px;display:inline-grid;gap:16px;align-items:start;grid-template-columns:repeat(3,auto)">${shots.map((shot) => `<img src="data:image/png;base64,${shot}">`).join("")}</body>`,
  );
  const name = `missed-${colorScheme}-${width}.png`;
  await sheet.locator("body").screenshot({
    path: path.join(pictures, name),
  });
}

describe("The light in a browser", () => {
  it.for(
    [
      [280, 800],
      [400, 800],
      [704, 800],
      [1199, 700],
      [1366, 650],
      [1600, 900],
    ].flatMap(([width = 0, height = 0]) =>
      [
        { count: 1, said: "1 chat" },
        { count: 3, said: "3 chats" },
        { count: 12, said: "12 chats" },
      ].map(({ count, said }) => ({ width, height, count, said })),
    ),
  )(
    "Says in every state that it would miss prompts in $said, in which, and what to do, and nothing else changes, at $width pixels",
    async ({ width, height, count, said }) => {
      const { page, standIn } = await open({
        viewport: { width, height },
        reducedMotion: "reduce",
        floor: [at(laptop()), ...all(chats)],
      });
      const titles = chats.slice(0, count).map(({ title }) => title);
      for (const state of states) {
        standIn.send(lit(state));
        await shows(page, state.state).waitFor();
        await missed(page).waitFor({ state: "detached" });
        const before = await lightItself(page);
        standIn.send(lit({ ...state, prompts_unseen: firstChats(count) }));
        await expect(seeMissed(page, count)).resolves.toBe(
          `OpsFloor would miss prompts in ${said}`,
        );
        const names = await missed(page).locator("bdi").allTextContents();
        expect(new Set(names)).toStrictEqual(new Set(titles));
        // By eye too: what is not in view comes into it.
        await expect(readByWheel(page)).resolves.toStrictEqual(new Set(titles));
        await expect(lightItself(page)).resolves.toStrictEqual(before);
      }
    },
  );

  it.for([352, 400, 704, 1199])(
    "Has room for its words with the wide letters of another computer too, at %i pixels",
    async (width) => {
      const { page } = await open({
        viewport: { width, height: 800 },
        floor: [
          ...all(chats),
          lit({ calls: [call("1")], prompts_unseen: firstChats(12) }),
        ],
      });
      await page.evaluate(() => {
        document.documentElement.style.letterSpacing = "0.1em";
      });
      await expect(seeMissed(page, 12)).resolves.toContain("12 chats");
      // The number is never what is cut off.
      const number = await placeOf(missed(page).locator("h3 > :last-child"));
      expect(number.x + number.width).toBeLessThanOrEqual(width);
      const whole = page.locator("[data-light]");
      await expect(
        whole.evaluate((one) => one.scrollHeight - one.clientHeight),
      ).resolves.toBeLessThanOrEqual(0);
    },
  );

  it("Has every call in view before it names a third chat", async () => {
    const calls = Array.from({ length: 3 }, (_, place) => call(`${place}`));
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 860 },
      floor: [at(laptop()), ...all(chats), lit({ calls })],
    });
    standIn.send(lit({ calls, prompts_unseen: firstChats(12) }));
    await seeMissed(page, 12);
    for (const { id } of calls) {
      await expect(entryIsInView(page, id)).resolves.toBe(true);
    }
    await expect(moreOf(page)).resolves.toMatch(/^And \d+ more, scroll down$/u);
    // Once they are answered there is room for all of them.
    standIn.send(lit({ prompts_unseen: firstChats(12) }));
    await shows(page, "calm").waitFor();
    await page.clock.runFor(3100);
    await soon(async () => {
      await expect(namesInView(page)).resolves.toHaveLength(12);
    });
    await expect(moreOf(page)).resolves.toBe("");
  });

  it("Lets the keyboard reach every such chat", async () => {
    const { page } = await open({
      viewport: { width: 400, height: 800 },
      floor: [
        ...all(chats),
        lit({ calls: [call("1")], prompts_unseen: firstChats(12) }),
      ],
    });
    await seeMissed(page, 12);
    await guide(page).focus();
    await page.keyboard.press("Tab");
    const names = missed(page).locator("ul");
    await expect(
      names.evaluate((one) => one === document.activeElement),
    ).resolves.toBe(true);
    const seen = await readAll(page, async () =>
      page.keyboard.press("ArrowDown"),
    );
    expect(seen.size).toBe(12);
  });

  it("Keeps what tells two chats of the same name apart, however long the name is", async () => {
    const title = "Oil the hinges of the lamp room ".repeat(20).trim();
    const { page } = await open({
      viewport: { width: 400, height: 800 },
      floor: [
        is(agent("a", { title, project: "Harbor" })),
        is(agent("b", { title, project: "Lighthouse" })),
        lit({ prompts_unseen: ["a", "b"] }),
      ],
    });
    const projects = missed(page).locator("em");
    await projects.first().waitFor();
    await expect(projects.allTextContents()).resolves.toStrictEqual([
      ", in Harbor",
      ", in Lighthouse",
    ]);
    const cut = await projects.evaluateAll((ones) =>
      ones.map((one) => {
        const { right } = one.getBoundingClientRect();
        return Math.max(one.scrollWidth - one.clientWidth, right - innerWidth);
      }),
    );
    expect(Math.max(...cut)).toBeLessThanOrEqual(0);
  });

  it.for([
    { width: 1600, height: 420 },
    { width: 1300, height: 480 },
    { width: 1600, height: 480 },
    { width: 400, height: 700 },
  ])(
    'In a low window that somebody has scrolled, no news moves "Answer" under the pointer, at $width by $height pixels',
    async (viewport) => {
      const calls = ["1", "2", "3"].map((id) => call(id, { answer_url: chat }));
      const { page, standIn } = await open({
        viewport,
        floor: [at(laptop()), ...all(chats)],
      });
      const whole = page.locator("[data-light]");
      const answer = entry(page, "1").getByRole("link");
      // How many call, how many chats there are, and how many sources are silent. They come in no order that means anything.
      const news = [
        [1, 3, 0],
        [1, 0, 0],
        [1, 12, 1],
        [3, 1, 0],
        [1, 0, 1],
        [2, 3, 1],
        [1, 1, 0],
        [3, 0, 0],
        [1, 12, 0],
        [1, 0, 0],
      ].map(([calling = 0, missing = 0, silent = 0]) => ({
        calls: calls.slice(0, calling),
        prompts_unseen: firstChats(missing),
        gaps: [silentLaptop].slice(0, silent),
      }));
      for (const first of [0, 1, 3, 12]) {
        const start = { calls: calls.slice(0, 1) };
        standIn.send(lit({ ...start, prompts_unseen: firstChats(first) }));
        await soon(async () => {
          await expect(missed(page).locator("li").count()).resolves.toBe(first);
        });
        await whole.evaluate((one) => {
          one.scrollTop = one.scrollHeight;
        });
        // This also waits until nothing moves anymore.
        await answer.hover();
        const { x, y, width, height } = await placeOf(answer);
        await page.mouse.move(x + width / 2, y + height / 2);
        for (const next of news) {
          standIn.send(lit(next));
          await soon(async () => {
            await expect(missed(page).locator("li").count()).resolves.toBe(
              next.prompts_unseen.length,
            );
          });
          await expect(placeOf(answer)).resolves.toStrictEqual({
            x,
            y,
            width,
            height,
          });
        }
      }
    },
  );

  // The browser of the tests hides its scrollbars, so this asks only whether there is room for one before it comes.
  it.for([
    { height: 900, whole: "auto" },
    { height: 480, whole: "stable" },
  ])(
    'No scrollbar that comes moves "Answer" aside, in a window of $height pixels',
    async ({ height, whole }) => {
      const { page } = await open({
        viewport: { width: 1600, height },
        floor: [lit({ calls: [call("1")] })],
      });
      const gutters = page.locator("[data-light], [data-light] .list");
      await expect(
        gutters.evaluateAll((ones) =>
          ones.map((one) => getComputedStyle(one).scrollbarGutter),
        ),
      ).resolves.toStrictEqual([whole, "stable"]);
    },
  );

  it("A low window that was scrolled shows all of the sign again, once nobody is there and it fits", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 420 },
      floor: [
        ...all(chats),
        lit({ calls: [call("1")], prompts_unseen: ["chat-0"] }),
      ],
    });
    await missed(page).locator("h3").waitFor();
    const { y } = await placeOf(sign(page));
    await entry(page, "1").getByRole("link").hover();
    await page.mouse.wheel(0, 300);
    await soon(async () => {
      await expect(placeOf(sign(page))).resolves.not.toMatchObject({ y });
    });
    standIn.send(lit({ calls: [call("1")] }));
    await missed(page).waitFor({ state: "detached" });
    await page.mouse.move(5, 5);
    await page.clock.runFor(31_000);
    await soon(async () => {
      await expect(placeOf(sign(page))).resolves.toMatchObject({ y });
    });
  });

  it("A low window that was scrolled shows the whole number of the next call, once nobody is there", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 420 },
      floor: [
        at(laptop()),
        ...all(chats),
        lit({ calls: [call("1")], prompts_unseen: firstChats(12) }),
      ],
    });
    await missed(page).locator("h3").waitFor();
    const whole = page.locator("[data-light]");
    const { y } = await placeOf(sign(page));
    await whole.hover();
    const scrolled = await whole.evaluate((one) => {
      one.scrollTop = one.scrollHeight;
      return one.scrollTop;
    });
    expect(scrolled).toBeGreaterThan(0);
    // The page has to hear of it first, or the clock would be ahead of that.
    await page.waitForFunction(
      () =>
        document.querySelector<HTMLElement>("[data-light] .rest")?.style
          .minBlockSize !== "",
    );
    // While the pointer rests on it nothing moves, however long that takes.
    await page.clock.runFor(61_000);
    await expect(placeOf(sign(page))).resolves.toMatchObject({
      y: y - scrolled,
    });
    await page.mouse.move(5, 5);
    await page.clock.runFor(31_000);
    await soon(async () => {
      await expect(placeOf(sign(page))).resolves.toMatchObject({ y });
    });
    const calls = [call("1"), call("2")];
    standIn.send(lit({ calls, prompts_unseen: firstChats(12) }));
    await entry(page, "2").waitFor();
    const number = await placeOf(page.locator("[data-light] .mark"));
    const banner = await placeOf(page.getByRole("banner"));
    expect(number.y).toBeGreaterThanOrEqual(banner.y + banner.height);
    expect(number.y + number.height).toBeLessThanOrEqual(420);
  });

  it("In a low window the call comes first", async () => {
    const { page } = await open({
      viewport: { width: 1300, height: 420 },
      floor: [
        at(laptop()),
        ...all(chats),
        lit({ calls: [call("1")], prompts_unseen: firstChats(12) }),
      ],
    });
    await missed(page).locator("h3").waitFor();
    await expect(
      areInView(page, entry(page, "1").getByRole("link")),
    ).resolves.toBe(true);
  });

  it.for([
    { width: 400, height: 700 },
    { width: 1600, height: 700 },
    { width: 1600, height: 420 },
  ])(
    "Moves no call in a list that is scrolled to its end, when such chats come and go, at $width by $height pixels",
    async (viewport) => {
      const calls = Array.from({ length: 8 }, (_, place) => call(`${place}`));
      const { page, standIn } = await open({
        viewport,
        floor: [
          at(laptop()),
          ...all(chats),
          lit({ calls, prompts_unseen: firstChats(12) }),
        ],
      });
      await missed(page).locator("h3").waitFor();
      await scrollToEnd(page.locator("[data-light] .list"));
      const before = await placeOf(entry(page, "7"));
      for (const count of [0, 5, 1, 0]) {
        standIn.send(lit({ calls, prompts_unseen: firstChats(count) }));
        await soon(async () => {
          const names = await missed(page).locator("bdi").count();
          expect(names).toBe(count);
        });
        await expect(placeOf(entry(page, "7"))).resolves.toStrictEqual(before);
      }
    },
  );

  it.for([280, 400, 704, 1200, 1600])(
    "Neither the link to the guide nor that of a call can come under a pointer that is on the way to the other, at %i pixels",
    async (width) => {
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [
          ...all(chats),
          lit({
            calls: [call("1"), call("2", { answer_url: chat })],
            prompts_unseen: firstChats(1),
          }),
        ],
      });
      // Some fonts are a fifth wider than others.
      await page.evaluate(() => {
        document.documentElement.style.letterSpacing = "0.1em";
      });
      const its = await placeOf(guide(page));
      const links = page.locator("[data-light] [data-call] a");
      const starts = await links.evaluateAll((ones) =>
        ones.map((one) => one.getBoundingClientRect().left),
      );
      expect(starts).toHaveLength(2);
      expect(Math.min(...starts)).toBeGreaterThan(its.x + its.width);
    },
  );

  it("The link to the guide opens a file that is there, in a tab of its own", async () => {
    const { page } = await open({
      floor: [...all(chats), lit({ prompts_unseen: ["chat-0"] })],
    });
    const href = await guide(page).getAttribute("href");
    const file = String(href).replace(/^.*\/blob\/main\//u, "");
    const root = path.resolve(import.meta.dirname, "../../..");
    await expect(access(path.join(root, file))).resolves.toBeUndefined();
    await expect(guide(page).getAttribute("target")).resolves.toBe("_blank");
  });

  it.for(schemes)(
    "The words about missed prompts look like no state of the light, and are easy to read, in %s",
    async (colorScheme) => {
      const { page } = await open({
        colorScheme,
        floor: [...all(chats), lit({ prompts_unseen: firstChats(12) })],
      });
      const parts = missed(page).locator("*");
      await parts.first().waitFor();
      const looks = await parts.evaluateAll((ones) =>
        ones.map((one) => {
          const style = getComputedStyle(one);
          return `${style.backgroundColor} ${style.backgroundImage}`;
        }),
      );
      const none = "rgba(0, 0, 0, 0) none";
      expect(looks.filter((look) => look !== none)).toStrictEqual([]);
      await expect(
        page.evaluate(faintTexts, { within: "[data-missed]" }),
      ).resolves.toStrictEqual([]);
    },
  );

  it("Shows the title of such a chat letter by letter, in one row", async () => {
    const long = "rope ".repeat(300);
    const { page } = await open({
      viewport: { width: 1600, height: 900 },
      floor: [
        is(agent("a", { title: `${markup} ${long}` })),
        is(agent("b")),
        lit({ prompts_unseen: ["a", "b"] }),
      ],
    });
    const rows = missed(page).locator("li");
    await rows.first().waitFor();
    await expect(rows.first().textContent()).resolves.toContain(markup);
    await expect(isBrokenInto(page)).resolves.toBe(false);
    const { height, width } = await placeOf(rows.first());
    await expect(placeOf(rows.last())).resolves.toMatchObject({
      height,
      width,
    });
  });

  it("Says where to find an agent that no click goes to", async () => {
    const waiting = { card: null, answer_url: null, what: null } as const;
    const { page } = await open({
      floor: [
        at(laptop()),
        is(agent("terminal", { folder: "/work/harbor" })),
        lit({
          calls: [
            call("1", { agent: "terminal", waiting_for: "answer", ...waiting }),
            call("2", { agent: "terminal" }),
          ],
        }),
      ],
    });
    const closed = entry(page, "1");
    const isSaid = see(
      closed.getByText("Runs on Laptop in /work/harbor"),
      closed.getByText("Cannot be opened here"),
    );
    await expect(isSaid).resolves.toBe(true);
    await expect(closed.getByRole("link").count()).resolves.toBe(0);
    await expect(
      entry(page, "2").getByText("Cannot be opened here").count(),
    ).resolves.toBe(0);
  });

  it.for(["light", "dark"] as const)(
    "Its three states differ in words, shape and color, in %s",
    async (colorScheme) => {
      const { page, standIn } = await open({ colorScheme });
      const looks: Record<string, unknown>[] = [];
      for (const news of [
        light({ calls: [call("a")] }),
        light(),
        light({ gaps: [silentLaptop] }),
      ]) {
        standIn.send(lit(news));
        await shows(page, news.state).waitFor();
        const { fill, pattern, ink } = await lookOf(sign(page));
        const drawn = page.locator("[data-light] .mark > *");
        looks.push({
          words: await sign(page).getByRole("heading").textContent(),
          color: `${fill} ${ink} ${pattern}`,
          // The number, the lamp, or neither.
          shape: await drawn.evaluateAll((marks) =>
            marks.map((one) => one.tagName),
          ),
        });
      }
      for (const kind of ["words", "color"]) {
        expect(new Set(looks.map((look) => look[kind])).size).toBe(3);
      }
      expect(looks.map(({ shape }) => shape)).toStrictEqual([
        ["text"],
        ["circle", "path"],
        [],
      ]);
    },
  );

  it.for(
    [280, 400, 703, 704, 1199, 1200, 1720].flatMap((width) =>
      ["normal", "0.1em"].map((spacing) => ({ width, spacing })),
    ),
  )(
    "Its sign has room for its words in every state, at $width pixels with letters $spacing apart",
    async ({ width, spacing }) => {
      const { page, standIn } = await open({
        viewport: { width, height: 700 },
        reducedMotion: "reduce",
      });
      // Which font a computer has is not ours to say, and some are a fifth wider than others.
      await page.evaluate((apart) => {
        document.documentElement.style.letterSpacing = apart;
      }, spacing);
      const many = Array.from({ length: 12 }, (_, place) => call(`${place}`));
      for (const news of [
        light(),
        light({ gaps: [silentLaptop] }),
        light({ calls: many.slice(0, 1) }),
        light({ calls: many.slice(0, 1), gaps: [silentLaptop] }),
        light({ calls: many, gaps: [silentLaptop] }),
      ]) {
        standIn.send(lit(news));
        await shows(page, news.state).waitFor();
        await soon(async () => {
          await expect(
            page.locator("[data-light] [data-call]").count(),
          ).resolves.toBe(news.calls.length);
        });
        await expect(hasRoom(page)).resolves.toBe(true);
      }
      // The longest that it ever says: one is left under many that are over.
      standIn.send(lit({ calls: many.slice(11), gaps: [silentLaptop] }));
      await sign(page).getByRole("button", { name: "Show it below" }).waitFor();
      await expect(hasRoom(page)).resolves.toBe(true);
      standIn.send(
        lit({ gaps: [{ watched: "cards", name: null, seen_at: null }] }),
      );
      const who = sign(page).getByRole("button", { name: "Show who below" });
      await who.waitFor();
      await expect(hasRoom(page)).resolves.toBe(true);
    },
  );

  it.for(["light", "dark"] as const)(
    "When nobody needs anybody it is white on a green that WCAG calls AAA, in %s",
    async (colorScheme) => {
      const { page } = await open({ colorScheme, floor: [lit()] });
      await shows(page, "calm").waitFor();
      await expect(lookOf(sign(page))).resolves.toMatchObject({
        fill: "rgb(0, 101, 46)",
        ink: "rgb(255, 255, 255)",
      });
      await expect(
        page.evaluate(faintTexts, { within: "[data-light] .sign", limit: 7 }),
      ).resolves.toStrictEqual([]);
    },
  );

  it.for(["light", "dark"] as const)(
    "WCAG calls every text on yellow AAA, in %s",
    async (colorScheme) => {
      const { page } = await open({
        colorScheme,
        floor: [
          at(laptop()),
          ...all(busyFloor),
          lit({ ...busyLight, gaps: [silentLaptop] }),
        ],
      });
      await shows(page, "on").waitFor();
      for (const within of [
        "[data-light] .sign",
        "[data-call] a",
        ".row.waiting",
        ".counts > .waiting",
      ]) {
        await expect(page.locator(within).count()).resolves.toBeGreaterThan(0);
        await expect(
          page.evaluate(faintTexts, { within, limit: 7 }),
        ).resolves.toStrictEqual([]);
      }
    },
  );

  it.for(["light", "dark"] as const)(
    "It has the yellow of the row and of the count, in %s",
    async (colorScheme) => {
      const { page } = await open({
        colorScheme,
        floor: [
          at(laptop()),
          is(agent("quiet")),
          is(agent("caller")),
          lit({ calls: [call("a", { agent: "caller" })] }),
        ],
      });
      await shows(page, "on").waitFor();
      const { fill } = await lookOf(sign(page));
      expect(fill).toSatisfy(isYellow);
      await expect(lookOf(row(page, "caller"))).resolves.toMatchObject({
        fill,
      });
      const count = exactly(page.getByRole("banner"), "1 waiting");
      await expect(lookOf(count)).resolves.toMatchObject({ fill });
    },
  );

  it.for(["light", "dark"] as const)(
    "When it cannot tell it is diagonal tape in the yellow and black of a call, in %s",
    async (colorScheme) => {
      const { page, standIn } = await open({
        colorScheme,
        floor: [lit({ gaps: [silentLaptop] })],
      });
      await shows(page, "unknown").waitFor();
      await expect(sign(page).getByRole("heading").textContent()).resolves.toBe(
        "STALE",
      );
      await expect(tapeOf(page)).resolves.toStrictEqual(caution);
      await expect(
        page.evaluate(faintTexts, { within: "[data-light] .words", limit: 7 }),
      ).resolves.toStrictEqual([]);
      // A call is full, and never has stripes.
      standIn.send(lit({ calls: [call("a")], gaps: [silentLaptop] }));
      await shows(page, "on").waitFor();
      await expect(lookOf(sign(page))).resolves.toMatchObject({
        pattern: "none",
      });
    },
  );

  it("It is not known before OpsFloor has said it", async () => {
    const { page } = await open();
    await expect(see(shows(page, "unknown"))).resolves.toBe(true);
  });

  it.for([
    ["calm", light()],
    ["on", busyLight],
  ] as const)(
    "A lost page shows caution and no call, when it was %s",
    async ([state, last]) => {
      const { page, stop } = await open({
        losesConnection: true,
        floor: [at(laptop()), ...all(clearFloor), lit(last)],
      });
      await shows(page, state).waitFor();
      await stop();
      await noAnswer(page).waitFor();
      await expect(see(shows(page, "unknown"))).resolves.toBe(true);
      for (const old of [".tree", "[data-light] .list"]) {
        await expect(
          page.locator(old).evaluate((one) => getComputedStyle(one).filter),
        ).resolves.toBe("grayscale(1)");
      }
      await expect(tapeOf(page)).resolves.toStrictEqual(caution);
      const { fill } = await lookOf(row(page, "harbor"));
      expect(fill).not.toSatisfy(isYellow);
    },
  );

  it("Text with HTML in it is shown letter by letter", async () => {
    const strange = card("#0007", {
      title: `${markup} on a card`,
      board: { id: "harbor", name: markup },
    });
    const { page } = await open({
      floor: [
        is(agent("a", { title: markup })),
        lit({
          calls: [
            call("1", {
              agent: "a",
              what: markup,
              card: strange,
            }),
          ],
          gaps: [{ ...silentLaptop, name: markup }],
          unclear: ["a"],
        }),
      ],
    });
    await entry(page, "1").waitFor();
    const texts = await page.locator("[data-light] bdi").allTextContents();
    expect(texts.filter((text) => text.startsWith(markup))).toHaveLength(6);
    await expect(isBrokenInto(page)).resolves.toBe(false);
  });

  it.for([
    { width: 1720, isBeside: true },
    { width: 1200, isBeside: true },
    { width: 1199, isBeside: false },
    { width: 400, isBeside: false },
  ])(
    "At $width pixels, beside the tree: $isBeside",
    async ({ width, isBeside }) => {
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(busyFloor), lit(busyLight)],
      });
      await shows(page, "on").waitFor();
      const its = await placeOf(page.locator("[data-light]"));
      const tree = await placeOf(part(page, "tree"));
      expect(its.x >= tree.x + tree.width).toBe(isBeside);
      expect(its.y + its.height <= tree.y).toBe(!isBeside);
      expect(Math.abs(its.y - tree.y) < 1).toBe(isBeside);
    },
  );

  it("It stays in view beside a long tree", async () => {
    const many = Array.from({ length: 60 }, (_, place) =>
      agent(`many-${String(place).padStart(2, "0")}`),
    );
    const { page } = await open({
      viewport: { width: 1600, height: 700 },
      floor: [at(laptop()), ...all(many), lit(busyLight)],
    });
    await row(page, "many-59").scrollIntoViewIfNeeded();
    const header = await placeOf(page.getByRole("banner"));
    const { y } = await placeOf(sign(page));
    expect(y).toBeGreaterThanOrEqual(header.y + header.height);
    expect(y).toBeLessThan(200);
  });

  it.for([400, 860, 1600])(
    "No news of the light moves a row of the tree, at %i pixels",
    async (width) => {
      const { page, standIn } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(clearFloor), lit()],
      });
      await shows(page, "calm").waitFor();
      await row(page, "harbor").waitFor();
      const before = await layout(page);
      for (const news of [
        light({ gaps: [silentLaptop], unclear: ["html"] }),
        light({ prompts_unseen: ["html"] }),
        light({ prompts_unseen: clearFloor.map(({ id }) => id) }),
        { ...busyLight, gaps: [silentLaptop] },
        light(),
      ]) {
        standIn.send(lit(news));
        await shows(page, news.state).waitFor();
        await expect(layout(page)).resolves.toStrictEqual(before);
      }
    },
  );

  it.for([400, 1600])("No news moves a call, at %i pixels", async (width) => {
    const long = "rope ".repeat(300);
    const { page, standIn } = await open({
      viewport: { width, height: 900 },
      floor: [
        at(laptop()),
        is(agent("a")),
        lit({ calls: [call("1", { agent: "a" }), call("2")] }),
      ],
    });
    const second = entry(page, "2");
    await second.waitFor();
    const before = await placeOf(second);
    standIn.send(
      lit({
        calls: [
          // It has waited longest, and is new to the page.
          call("3", { began_at: "2026-01-01T11:00:00Z" }),
          call("1", { agent: null, card: null, what: long }),
          call("2"),
        ],
        gaps: [silentLaptop],
      }),
    );
    await entry(page, "3").waitFor();
    await expect(placeOf(second)).resolves.toStrictEqual(before);
    const third = await placeOf(entry(page, "3"));
    expect(third.y).toBeGreaterThan(before.y);
    standIn.send(now(agent("a"), "waiting"), left("a"));
    await row(page, "a").waitFor({ state: "detached" });
    await expect(placeOf(second)).resolves.toStrictEqual(before);
  });

  it("Leaves the place of a call that is over, until nobody can be about to click", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 1200 },
      floor: [lit({ calls: ["1", "2", "3", "4"].map((id) => call(id)) })],
    });
    const link = entry(page, "2").getByRole("link");
    await link.hover();
    const before = await placeOf(link);
    standIn.send(lit({ calls: [call("2"), call("4"), call("5")] }));
    await entry(page, "5").waitFor();
    const gone = page.locator("[data-gone]");
    const said = await gone.allTextContents();
    expect({
      isSaid: said.map((text) => text.includes("No longer needs you")),
      links: await gone.getByRole("link").count(),
    }).toStrictEqual({ isSaid: [true, true], links: 0 });
    // The pointer rests on it, and may click at any moment. Only what is under it closes up.
    await page.clock.runFor(120_000);
    await expect(ids(page)).resolves.toStrictEqual(["1", "2", "4", "5"]);
    await expect(placeOf(link)).resolves.toStrictEqual(before);
    await page.mouse.move(5, 5);
    await page.clock.runFor(29_000);
    await expect(ids(page)).resolves.toStrictEqual(["1", "2", "4", "5"]);
    await page.clock.runFor(2000);
    await expect(ids(page)).resolves.toStrictEqual(["2", "4", "5"]);
  });

  it.for([
    { width: 1600, height: 900 },
    { width: 1366, height: 650 },
    { width: 1000, height: 800 },
    { width: 400, height: 800 },
  ])(
    "With a pointer that rests where it clicked, a call that waits is in view or the sign leads to it, at $width pixels",
    async (viewport) => {
      const { page, standIn } = await open({
        time: "2026-01-01T12:05:00Z",
        viewport,
        floor: [lit({ calls: [call("0")] })],
      });
      const first = page.locator("[data-light] .list li").first();
      await entry(page, "0").getByRole("link").hover();
      const before = await placeOf(first);
      const way = sign(page).getByRole("button");
      // As many as come in an hour of work, each a moment after the last one is over.
      for (let turn = 1; turn <= 12; turn += 1) {
        const id = String(turn);
        standIn.send(lit({ calls: [call(id)] }));
        await entry(page, id).waitFor();
        await expect(isFoundBySign(page, id)).resolves.toBe(true);
        await expect(placeOf(first)).resolves.toStrictEqual(before);
      }
      await way.click();
      await expect(ids(page)).resolves.toStrictEqual(["12"]);
      await expect(entryIsInView(page, "12")).resolves.toBe(true);
      await way.waitFor({ state: "detached" });
    },
  );

  it.for([400, 1000, 1600])(
    "Nothing is left of the calls that are over after a while, under a pointer that rests, at %i pixels",
    async (width) => {
      const { page, standIn } = await open({
        time: "2026-01-01T12:05:00Z",
        viewport: { width, height: 800 },
        floor: [lit({ calls: [call("0")] })],
      });
      await entry(page, "0").getByRole("link").hover();
      for (const id of ["1", "2", "3", "4"]) {
        standIn.send(lit({ calls: [call(id)] }));
        await entry(page, id).waitFor();
      }
      await page.clock.runFor(31_000);
      await expect(ids(page)).resolves.toStrictEqual(["0", "4"]);
    },
  );

  it.for([400, 1000, 1600])(
    "Leads back to the calls from the end of a long list, at %i pixels",
    async (width) => {
      const calls = Array.from({ length: 12 }, (_, place) => call(`${place}`));
      const { page, standIn } = await open({
        viewport: { width, height: 600 },
        floor: [lit({ calls })],
      });
      const last = entry(page, "11").getByRole("link");
      await last.focus();
      await expect(entryIsInView(page, "11")).resolves.toBe(true);
      const before = await placeOf(last);
      // Everything above it is over, and it stays where it is.
      standIn.send(lit({ calls: calls.slice(11), gaps: [silentLaptop] }));
      await page.locator('[data-gone="0"]').waitFor({ state: "attached" });
      await expect(placeOf(last)).resolves.toStrictEqual(before);
      await page.locator("[data-light] .list").evaluate((list) => {
        list.scrollTop = 0;
      });
      const way = sign(page).getByRole("button", { name: "Show it below" });
      await way.focus();
      await page.keyboard.press("Enter");
      await expect(entryIsInView(page, "11")).resolves.toBe(true);
      await expect(
        last.evaluate((one) => one === document.activeElement),
      ).resolves.toBe(true);
    },
  );

  it("News under the calls moves none of them in a list that is scrolled to its end", async () => {
    const calls = Array.from({ length: 8 }, (_, place) => call(`${place}`));
    const { page, standIn } = await open({
      viewport: { width: 1600, height: 600 },
      floor: [lit({ calls, gaps: [silentLaptop, silentLaptop, silentLaptop] })],
    });
    const list = page.locator("[data-light] .list");
    await scrollToEnd(list);
    const before = await placeOf(entry(page, "7"));
    standIn.send(lit({ calls }));
    await page.locator("[data-light] h3").waitFor({ state: "detached" });
    await expect(placeOf(entry(page, "7"))).resolves.toStrictEqual(before);
  });

  it.for([400, 1000, 1600])(
    "A list that was scrolled still shows something after it has closed up, at %i pixels",
    async (width) => {
      const calls = Array.from({ length: 10 }, (_, place) => call(`${place}`));
      const { page, standIn } = await open({
        time: "2026-01-01T12:05:00Z",
        viewport: { width, height: 700 },
        floor: [lit({ calls })],
      });
      const list = page.locator("[data-light] .list");
      await scrollToEnd(list);
      standIn.send(lit({ calls: calls.slice(0, 1) }));
      await page.locator('[data-gone="9"]').waitFor({ state: "attached" });
      await page.clock.runFor(31_000);
      await expect(ids(page)).resolves.toStrictEqual(["0"]);
      await expect(entryIsInView(page, "0")).resolves.toBe(true);
      // One entry fits into it, so nothing is above.
      await expect(list.evaluate((one) => one.scrollTop)).resolves.toBe(0);
    },
  );

  it("A scrolled list does not move under a pointer when it closes up", async () => {
    const calls = Array.from({ length: 10 }, (_, place) => call(`${place}`));
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 700 },
      floor: [lit({ calls })],
    });
    await scrollToEnd(page.locator("[data-light] .list"));
    const link = entry(page, "8").getByRole("link");
    await link.hover();
    const before = await placeOf(link);
    standIn.send(lit({ calls: calls.slice(8, 9) }));
    await page.locator('[data-gone="9"]').waitFor({ state: "attached" });
    await page.clock.runFor(61_000);
    await expect(placeOf(link)).resolves.toStrictEqual(before);
    // Once it is gone, nothing is left that has no use.
    await page.mouse.move(5, 5);
    await page.clock.runFor(31_000);
    await expect(ids(page)).resolves.toStrictEqual(["8"]);
    await expect(entryIsInView(page, "8")).resolves.toBe(true);
  });

  it("A scrolled list does not close up while the pointer rests between two entries", async () => {
    const calls = Array.from({ length: 10 }, (_, place) => call(`${place}`));
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      viewport: { width: 1600, height: 700 },
      floor: [lit({ calls })],
    });
    await scrollToEnd(page.locator("[data-light] .list"));
    // Entries have no gap between them now. So the test makes one, as a pointer on the line between two would find it.
    await page.evaluate(() => {
      const gap = document.querySelector<HTMLElement>('[data-call="8"]');
      gap?.style.setProperty("pointer-events", "none");
    });
    const { x, y, width, height } = await placeOf(entry(page, "8"));
    await page.mouse.move(x + width / 2, y + height / 2);
    standIn.send(lit({ calls: calls.slice(8) }));
    await page.locator('[data-gone="7"]').waitFor({ state: "attached" });
    await page.clock.runFor(61_000);
    await expect(placeOf(entry(page, "8"))).resolves.toMatchObject({ x, y });
    await page.mouse.move(5, 5);
    await page.clock.runFor(31_000);
    await expect(ids(page)).resolves.toStrictEqual(["8", "9"]);
  });

  it.for([
    ["the number", 0.15, 0.5],
    ["a corner", 0.99, 0.98],
  ] as const)(
    "All of the sign leads to a call that is out of view, also %s",
    async ([, across, down]) => {
      const calls = Array.from({ length: 10 }, (_, place) => call(`${place}`));
      const { page, standIn } = await open({
        viewport: { width: 1600, height: 700 },
        floor: [lit({ calls })],
      });
      standIn.send(lit({ calls: calls.slice(9) }));
      await sign(page).getByRole("button").waitFor();
      const { x, y, width, height } = await placeOf(sign(page));
      await page.mouse.click(x + across * width, y + down * height);
      await page.locator('[data-gone="0"]').waitFor({ state: "detached" });
      await expect(entryIsInView(page, "9")).resolves.toBe(true);
    },
  );

  it("Leads to who may still need a person when it cannot tell", async () => {
    const calls = Array.from({ length: 6 }, (_, place) => call(`${place}`));
    const gap = { watched: "cards", name: "Boards", seen_at: null } as const;
    const { page, standIn } = await open({
      viewport: { width: 400, height: 700 },
      floor: [lit({ calls })],
    });
    standIn.send(lit({ calls: calls.slice(5) }), lit({ gaps: [gap] }));
    await shows(page, "unknown").waitFor();
    await sign(page).getByRole("button", { name: "Show who below" }).click();
    const link = page.locator('[data-gone="5"]').getByRole("link");
    await expect(
      link.evaluate((one) => one === document.activeElement),
    ).resolves.toBe(true);
    await expect(hasRoom(page)).resolves.toBe(true);
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
  });

  it("A call that comes right after calm is not where the last one was", async () => {
    const { page, standIn } = await open({
      time: "2026-01-01T12:05:00Z",
      floor: [lit({ calls: [call("1")] })],
    });
    const { y } = await placeOf(entry(page, "1"));
    standIn.send(lit());
    await shows(page, "calm").waitFor();
    await page.clock.runFor(1000);
    standIn.send(lit({ calls: [call("2")] }));
    await entry(page, "2").waitFor();
    const second = await placeOf(entry(page, "2"));
    expect(second.y).toBeGreaterThan(y);
    standIn.send(lit());
    await shows(page, "calm").waitFor();
    await page.clock.runFor(3100);
    await expect(ids(page)).resolves.toStrictEqual([]);
  });

  it("A call whose source fell silent stays where it was, and may still need a person", async () => {
    const { page, standIn } = await open({
      floor: [lit({ calls: [call("1", { answer_url: chat })] })],
    });
    const before = await placeOf(entry(page, "1"));
    const gap = { watched: "cards", name: "Boards", seen_at: null } as const;
    standIn.send(lit({ gaps: [gap] }));
    await shows(page, "unknown").waitFor();
    const unseen = page.locator('[data-gone="1"]');
    await expect(placeOf(unseen)).resolves.toStrictEqual(before);
    await expect(
      see(unseen.getByText("May still need you"), unseen.getByRole("link")),
    ).resolves.toBe(true);
  });

  it("A press that began before some news still opens the chat", async () => {
    const { page, standIn } = await open({
      floor: [lit({ calls: [call("1"), call("2")] })],
    });
    const link = entry(page, "2").getByRole("link");
    // The browser would go away for a real click, so this only counts it.
    await link.evaluate((one: HTMLAnchorElement) => {
      one.addEventListener("click", (click) => {
        click.preventDefault();
        Object.assign(globalThis, { clicked: one.href });
      });
    });
    await link.hover();
    await page.mouse.down();
    standIn.send(
      lit({
        calls: [call("2", { answer_url: chat, what: "Say yes" }), call("3")],
        gaps: [silentLaptop],
      }),
    );
    await entry(page, "3").waitFor();
    await page.mouse.up();
    await expect(
      page.evaluate(() => Reflect.get(globalThis, "clicked") as unknown),
    ).resolves.toBe(chat);
  });

  it("A call that cannot be drawn says so, and leaves the light and the others as they are", async () => {
    const broken = call("broken");
    Reflect.deleteProperty(broken, "card");
    const { page, standIn } = await open({
      breaks: true,
      floor: [lit({ calls: [call("1"), broken, call("2")] })],
    });
    await expect(
      see(
        shows(page, "on"),
        entry(page, "broken").getByText("This call cannot be shown"),
        entry(page, "2").getByRole("link"),
        page.getByRole("banner").getByText("Live"),
      ),
    ).resolves.toBe(true);
    const { height } = await placeOf(entry(page, "1"));
    await expect(placeOf(entry(page, "broken"))).resolves.toMatchObject({
      height,
    });
    await expect(tabOf(page)).resolves.toStrictEqual({
      title: "3 need you | OpsFloor",
      icon: "on",
    });
    // Good news about it draws it again.
    standIn.send(lit({ calls: [call("1"), call("broken"), call("2")] }));
    const link = entry(page, "broken").getByRole("link");
    await expect(see(link)).resolves.toBe(true);
  });

  it("The tab shows the three states, each with an icon that OpsFloor serves", async () => {
    const { page, standIn } = await open();
    const shown = [await tabOf(page)];
    const kinds = new Set<string>();
    for (const news of [
      light(),
      light({ calls: [call("1")] }),
      light({ gaps: [silentLaptop] }),
    ]) {
      standIn.send(lit(news));
      await shows(page, news.state).waitFor();
      shown.push(await tabOf(page));
      const icon = page.locator('link[rel="icon"]');
      // The page asks for it, since Node on Windows does not know the page's address.
      const kind = await icon.evaluate(async (one: HTMLLinkElement) => {
        const answer = await fetch(one.href);
        return `${answer.status} ${answer.headers.get("content-type")}`;
      });
      kinds.add(kind);
    }
    expect(shown).toStrictEqual([
      notKnown,
      { title: "Nobody needs you | OpsFloor", icon: "calm" },
      { title: "1 needs you | OpsFloor", icon: "on" },
      notKnown,
    ]);
    expect(kinds).toStrictEqual(new Set(["200 image/svg+xml"]));
  });

  it("The tab does not stay calm on a lost page", async () => {
    const { page, stop } = await open({
      losesConnection: true,
      floor: [lit()],
    });
    await shows(page, "calm").waitFor();
    await stop();
    await noAnswer(page).waitFor();
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
  });

  it("The tab does not stay calm when the page cannot be drawn", async () => {
    const { page, standIn } = await open({
      breaks: true,
      floor: [is(agent("a")), lit()],
    });
    await shows(page, "calm").waitFor();
    await expect(tabOf(page)).resolves.toMatchObject({ icon: "calm" });
    // The mistake is in the header, so the light is taken away for something that is none of its own.
    await page.evaluate(() => {
      Map.groupBy = (): never => {
        throw new Error("Made up by the test");
      };
    });
    standIn.send(now(agent("a"), "working"));
    await cannotShow(page).waitFor();
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
  });

  it("The tab does not stay calm when the light itself cannot be drawn", async () => {
    const { page, standIn } = await open({ breaks: true, floor: [lit()] });
    await shows(page, "calm").waitFor();
    // With no agent and no machine on the floor, only the light says a time.
    await page.evaluate(() => {
      Reflect.set(Date.prototype, "getHours", () => {
        throw new Error("Made up by the test");
      });
    });
    standIn.send(lit({ gaps: [silentLaptop] }));
    await cannotShow(page).waitFor();
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
  });

  it("The tab does not stay calm while the browser has frozen it", async () => {
    const { page } = await open({
      time: "2026-01-01T12:05:00Z",
      floor: [lit()],
    });
    await shows(page, "calm").waitFor();
    // This browser freezes no page that is in view, so the test tells the page what Chrome would.
    await page.evaluate(() => document.dispatchEvent(new Event("freeze")));
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
    await page.evaluate(() => document.dispatchEvent(new Event("resume")));
    await expect(tabOf(page)).resolves.toStrictEqual(notKnown);
    await page.clock.runFor(2000);
    await expect(tabOf(page)).resolves.toMatchObject({ icon: "calm" });
  });

  it("A screen reader hears a new call once, and the sign says nothing by itself", async () => {
    const { page, standIn } = await open({ floor: [lit()] });
    await shows(page, "calm").waitFor();
    const told = part(page, "light").getByRole("status");
    await expect(told.count()).resolves.toBe(1);
    await told.evaluate((region) => {
      const heard: string[] = [];
      Object.assign(globalThis, { heard });
      new MutationObserver(() => {
        heard.push(region.textContent.trim());
      }).observe(region, {
        childList: true,
        characterData: true,
        subtree: true,
      });
    });
    const one = call("1", { what: "Say yes" });
    standIn.send(lit({ calls: [one], gaps: [silentLaptop] }));
    await entry(page, "1").waitFor();
    standIn.send(lit({ calls: [{ ...one, what: "Say no" }] }));
    await entry(page, "1").getByText("Say no").waitFor();
    await expect(
      page.evaluate(() => Reflect.get(globalThis, "heard") as unknown),
    ).resolves.toStrictEqual([
      "An agent that is not known needs you: Say yes. 1 call waits for you, and there may be more.",
      "You are needed. 1 call waits for you.",
    ]);
    const link = part(page, "light").getByRole("link", {
      name: "Open card #0001: Say no",
    });
    await expect(see(link)).resolves.toBe(true);
  });

  it("With forced colors the three states still differ in what fills them", async () => {
    const { page, standIn } = await open({ forcedColors: "active" });
    const fills: string[] = [];
    for (const news of [
      light({ calls: [call("a")] }),
      light(),
      light({ gaps: [silentLaptop] }),
    ]) {
      standIn.send(lit(news));
      await shows(page, news.state).waitFor();
      const { fill, pattern } = await lookOf(sign(page));
      fills.push(`${fill} ${pattern}`);
    }
    expect(new Set(fills).size).toBe(3);
  });

  it("Nothing on it moves for a person who wants less motion", async () => {
    await expect(moving("reduce")).resolves.toBe("none");
    await expect(moving("no-preference")).resolves.not.toBe("none");
  });

  it.runIf(screenshots !== "")(
    "Pictures for the card",
    async () => {
      await mkdir(pictures, { recursive: true });
      const names = ["calm", "on", "not-known", "on-and-maybe-more"] as const;
      for (const width of [1600, 1000, 400]) {
        const files: string[] = [];
        for (const colorScheme of schemes) {
          for (const name of names) {
            files.push(await takePicture(name, colorScheme, width));
          }
        }
        await shrink(files, path.join(pictures, `five-percent-${width}.png`));
      }
      for (const name of names) {
        await takePicture(name, "dark", 1600, { forcedColors: "active" });
      }
      for (const width of [1600, 1000, 400]) {
        const { page, standIn } = await open({
          viewport: { width, height: 800 },
          reducedMotion: "reduce",
          time: "2026-01-01T12:05:00Z",
          timezoneId: "America/New_York",
          floor: storyUntil(moments.on),
        });
        // One after the other, as while a person answers them.
        for (const id of ["4", "5", "6"]) {
          standIn.send(lit({ calls: [call(id)] }));
          await entry(page, id).waitFor();
        }
        const way = sign(page).getByRole("button");
        await way.waitFor();
        const name = `out-of-view-light-${width}.png`;
        await page.screenshot({ path: path.join(pictures, name) });
      }
      for (const width of [1600, 1000, 400]) {
        for (const colorScheme of schemes) {
          await takeSheet(colorScheme, width);
        }
      }
      await expect(readdir(pictures)).resolves.toHaveLength(40);
    },
    120_000,
  );
});
