// The light in a real browser, against the stand-in.
/// <reference lib="dom" />
import { mkdir, readdir, readFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import type { Locator, Page } from "playwright-core";
import { describe, expect, it, vi } from "vitest";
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
  row,
  type Setup,
  see,
} from "./setup.ts";

const screenshots = process.env["OPSFLOOR_SCREENSHOTS"] ?? "";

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
    screenshots,
    "light",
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
  const pictures = await Promise.all(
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
  }, pictures);
  await page.screenshot({ path: to, fullPage: true });
}

const shows = (page: Page, state: Light["state"]): Locator =>
  page.locator(`[data-light="${state}"]`);

const entry = (page: Page, id: string): Locator =>
  page.locator(`[data-call="${id}"]`);

/** The part of the light that has its color. */
const sign = (page: Page): Locator => page.locator("[data-light] .sign");

/** Where something is. */
async function placeOf(
  within: Locator,
): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await within.boundingBox();
  if (box === null) {
    throw new Error("Nobody can see it");
  }
  return box;
}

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

const notKnown = { title: "Cannot tell | OpsFloor", icon: "unknown" };

/** What the page says instead of everything else. */
const cannotShow = (page: Page): Locator =>
  page.getByRole("heading", {
    name: "This page cannot show what OpsFloor sent",
  });

const colorsOf = (color: string): number[] =>
  (color.match(/\d+/gu) ?? []).map(Number);

/** Whether a color is yellow, and not orange: nearly as much green as red, and much less blue. */
function isYellow(color: string): boolean {
  const [red = 0, green = 0, blue = 0] = colorsOf(color);
  return red > 200 && green > 0.8 * red && blue < 0.4 * red;
}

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

describe("The light in a browser", () => {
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
        viewport: { width, height: 900 },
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
        await vi.waitFor(async () => {
          await expect(
            page.locator("[data-light] [data-call]").count(),
          ).resolves.toBe(news.calls.length);
        });
        const frame = await placeOf(sign(page));
        const words = await placeOf(page.locator("[data-light] .words"));
        expect(words.y).toBeGreaterThanOrEqual(frame.y);
        expect(words.y + words.height).toBeLessThanOrEqual(
          frame.y + frame.height,
        );
        expect(words.x + words.width).toBeLessThanOrEqual(
          frame.x + frame.width,
        );
        await expect(
          sign(page).evaluate((one) => one.scrollWidth - one.clientWidth),
        ).resolves.toBeLessThanOrEqual(0);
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

  it("It is not known before OpsFloor has said it", async () => {
    const { page } = await open();
    await expect(see(shows(page, "unknown"))).resolves.toBe(true);
  });

  it.for([
    ["calm", light()],
    ["on", busyLight],
  ] as const)(
    "A lost page shows neither calm nor yellow, when it was %s",
    async ([state, last]) => {
      const { page, stop } = await open({
        losesConnection: true,
        floor: [at(laptop()), ...all(clearFloor), lit(last)],
      });
      await shows(page, state).waitFor();
      await stop();
      await noAnswer(page).waitFor();
      await expect(see(shows(page, "unknown"))).resolves.toBe(true);
      const gray = page.getByRole("main");
      await expect(
        gray.evaluate((main) => getComputedStyle(main).filter),
      ).resolves.toBe("grayscale(1)");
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
      viewport: { width: 1600, height: 900 },
      floor: [lit({ calls: [call("1"), call("2"), call("3")] })],
    });
    const link = entry(page, "2").getByRole("link");
    await link.hover();
    const before = await placeOf(link);
    standIn.send(lit({ calls: [call("2"), call("4")] }));
    await entry(page, "4").waitFor();
    const gone = page.locator("[data-gone]");
    await expect(gone.allTextContents()).resolves.toStrictEqual([
      expect.stringContaining("No longer needs you"),
      expect.stringContaining("No longer needs you"),
    ]);
    await expect(gone.getByRole("link").count()).resolves.toBe(0);
    await expect(placeOf(link)).resolves.toStrictEqual(before);
    // The pointer rests on it, and may click at any moment.
    await page.clock.runFor(120_000);
    const later = [await placeOf(link)];
    await page.mouse.move(5, 5);
    await page.clock.runFor(29_000);
    later.push(await placeOf(link));
    expect(later).toStrictEqual([before, before]);
    await page.clock.runFor(2000);
    const after = await placeOf(link);
    expect(after.y).toBeLessThan(before.y);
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
    const { page } = await open({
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
  });

  it("The tab shows the three states, each with an icon that OpsFloor serves", async () => {
    const { page, standIn } = await open();
    const shown = [await tabOf(page)];
    const kinds = new Set<string | null>();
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
        return answer.ok ? answer.headers.get("content-type") : null;
      });
      kinds.add(kind);
    }
    expect(shown).toStrictEqual([
      notKnown,
      { title: "Nobody needs you | OpsFloor", icon: "calm" },
      { title: "1 needs you | OpsFloor", icon: "on" },
      notKnown,
    ]);
    expect(kinds).toStrictEqual(new Set(["image/svg+xml"]));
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
      const folder = path.join(screenshots, "light");
      await mkdir(folder, { recursive: true });
      const names = ["calm", "on", "not-known", "on-and-maybe-more"] as const;
      for (const width of [1600, 1000, 400]) {
        const files: string[] = [];
        for (const colorScheme of schemes) {
          for (const name of names) {
            files.push(await takePicture(name, colorScheme, width));
          }
        }
        await shrink(files, path.join(folder, `five-percent-${width}.png`));
      }
      for (const name of names) {
        await takePicture(name, "dark", 1600, { forcedColors: "active" });
      }
      await expect(readdir(folder)).resolves.toHaveLength(31);
    },
    120_000,
  );
});
