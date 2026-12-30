// The light in a real browser, against the stand-in.
/// <reference lib="dom" />
import type { Locator, Page } from "playwright-core";
import { describe, expect, it } from "vitest";
import type { Light } from "../../src/api/types.ts";
import {
  agent,
  busyFloor,
  busyLight,
  call,
  card,
  laptop,
  light,
  silentLaptop,
} from "../made-up.ts";
import {
  all,
  at,
  exactly,
  is,
  layout,
  left,
  lit,
  lookOf,
  now,
  open,
  row,
  see,
} from "./setup.ts";

const markup =
  "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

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

const colorsOf = (color: string): number[] =>
  (color.match(/\d+/gu) ?? []).map(Number);

/** Whether a color is yellow, and not orange: nearly as much green as red, and much less blue. */
function isYellow(color: string): boolean {
  const [red = 0, green = 0, blue = 0] = colorsOf(color);
  return red > 200 && green > 0.8 * red && blue < 0.4 * red;
}

describe("The light in a browser", () => {
  it.for(["light", "dark"] as const)(
    "Its three states differ in words, shape and color, in %s",
    async (colorScheme) => {
      const { page, standIn } = await open({ colorScheme });
      const looks: (string | null)[][] = [];
      for (const news of [
        light({ calls: [call("a")] }),
        light(),
        light({ gaps: [silentLaptop] }),
      ]) {
        standIn.send(lit(news));
        await shows(page, news.state).waitFor();
        const { fill, ink } = await lookOf(sign(page));
        looks.push([
          await sign(page).getByRole("heading").textContent(),
          await sign(page).locator("svg").innerHTML(),
          `${fill} ${ink}`,
        ]);
      }
      for (const kind of [0, 1, 2]) {
        expect(new Set(looks.map((look) => look[kind])).size).toBe(3);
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
        floor: [at(laptop()), ...all(busyFloor), lit(last)],
      });
      await shows(page, state).waitFor();
      await stop();
      await page.getByText("OpsFloor does not answer.").waitFor();
      await expect(see(shows(page, "unknown"))).resolves.toBe(true);
      const gray = page.getByRole("main");
      await expect(
        gray.evaluate((main) => getComputedStyle(main).filter),
      ).resolves.toBe("grayscale(1)");
      const { fill } = await lookOf(row(page, "lead"));
      expect(fill).not.toSatisfy(isYellow);
    },
  );

  it("Text with HTML in it is shown letter by letter", async () => {
    const strange = card("#0007", {
      title: markup,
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
    expect(texts.filter((text) => text === markup)).toHaveLength(6);
    await expect(page.locator("b, img").count()).resolves.toBe(0);
    await expect(page.title()).resolves.toBe("OpsFloor");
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
      const tree = await placeOf(page.getByRole("region", { name: "Agents" }));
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
        floor: [at(laptop()), ...all(busyFloor), lit()],
      });
      await shows(page, "calm").waitFor();
      await row(page, "silent").waitFor();
      const before = await layout(page);
      for (const news of [
        light({ gaps: [silentLaptop], unclear: ["silent"] }),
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

  it("A screen reader is told when somebody needs a person", async () => {
    const { page, standIn } = await open({ floor: [lit()] });
    const told = page.getByRole("main").getByRole("status");
    await told.getByRole("heading", { name: "Nobody needs you" }).waitFor();
    standIn.send(lit({ calls: [call("1")], gaps: [silentLaptop] }));
    const said = told.getByText("1 call waits for you, and there may be more.");
    await expect(see(said)).resolves.toBe(true);
    const link = page.getByRole("link", {
      name: "Open card #0001: Card #0001",
    });
    await expect(see(link)).resolves.toBe(true);
  });
});
