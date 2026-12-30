// The page as a whole in a real browser, against the stand-in: its connection, its header, and what holds for every part of it.
/// <reference lib="dom" />
import { mkdir, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import type { Page } from "playwright-core";
import { describe, expect, it, vi } from "vitest";
import type { Agent, Event } from "../../src/api/types.ts";
import {
  agent,
  busyFloor,
  busyLight,
  call,
  card,
  laptop,
  silentLaptop,
} from "../made-up.ts";
import {
  all,
  at,
  exactly,
  faintTexts,
  fromTheFuture,
  is,
  left,
  linking,
  lit,
  lookOf,
  lost,
  now,
  open,
  overhang,
  row,
  see,
} from "./setup.ts";

const screenshots = process.env["OPSFLOOR_SCREENSHOTS"] ?? "";
const markup =
  "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">";

const oneLongWord = "a".repeat(300);

const filterOfMain = async (page: Page): Promise<string> =>
  page.getByRole("main").evaluate((main) => getComputedStyle(main).filter);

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

/** What the page shows in each picture. */
const scenes: Readonly<Record<string, readonly Event[]>> = {
  on: [...all(busyFloor), lit({ ...busyLight, gaps: [silentLaptop] })],
  calm: [...all(busyFloor.map((one) => ({ ...one, status: "idle" }))), lit()],
  "not-known": [
    at(laptop({ reporting: false })),
    ...all(busyFloor.map((one) => ({ ...one, status: "unknown" }))),
    lit({
      gaps: [silentLaptop, { watched: "cards", name: null, seen_at: null }],
      unclear: ["architect"],
    }),
  ],
  lost: [...all(busyFloor), lit(busyLight)],
  drill: [...all(busyFloor), lit(busyLight)],
};

async function takePicture(
  scene: string,
  colorScheme: "dark" | "light",
  width: number,
): Promise<void> {
  const isLost = scene === "lost";
  const { page, stop } = await open({
    colorScheme,
    viewport: { width, height: 700 },
    timezoneId: "America/New_York",
    time: "2026-01-01T12:10:00Z",
    losesConnection: isLost,
    drill: scene === "drill",
    floor: [at(laptop()), ...(scenes[scene] ?? [])],
  });
  await row(page, "silent").waitFor();
  if (isLost) {
    await stop();
    await page.getByText("OpsFloor does not answer.").waitFor();
  }
  await page.screenshot({
    path: path.join(screenshots, `${scene}-${colorScheme}-${width}.png`),
    fullPage: true,
  });
}

/** The name of the chosen link, if the header lies over it. It runs in the page. */
function coveredLink(): string[] {
  const link = document.activeElement;
  const header = document.querySelector("header");
  if (link === null || header === null) {
    return ["There is no header"];
  }
  const { top } = link.getBoundingClientRect();
  const isCovered = top < header.getBoundingClientRect().bottom;
  return isCovered ? [link.getAttribute("aria-label") ?? "No link"] : [];
}

/** One agent for each line of a long list, and the last one waits. */
const longList: readonly Agent[] = [
  ...Array.from({ length: 39 }, (_, place) =>
    agent(`many-${String(place).padStart(2, "0")}`, { status: "working" }),
  ),
  agent("many-39", { status: "waiting", waiting_for: "permission" }),
];

const isOfApi = (name: string): boolean => name.startsWith("/api/");
/** Neither the API nor a file of the page. */
const isStrange = (name: string): boolean =>
  !isOfApi(name) && name !== "/" && !name.startsWith("/assets/");

describe("The page in a browser", () => {
  it("A refusal with HTML in it is shown letter by letter", async () => {
    const { page, standIn } = await open({ losesConnection: true });
    standIn.refuse(markup);
    standIn.drop();
    const message = exactly(page.getByRole("alert"), markup);
    await expect(see(message)).resolves.toBe(true);
    await expect(page.locator("b, img").count()).resolves.toBe(0);
    await expect(page.title()).resolves.toBe("OpsFloor");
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

  it.for([280, 360, 400, 800, 1199, 1200, 1280, 1600, 1720])(
    "Nothing is wider than a window of %i pixels",
    async (width) => {
      const wide = card("#0007", {
        title: oneLongWord,
        board: { id: "long", name: oneLongWord },
      });
      const { page } = await open({
        viewport: { width, height: 900 },
        drill: true,
        floor: [
          at(laptop({ name: oneLongWord, reporting: false })),
          ...all(busyFloor),
          is(agent("long", { title: oneLongWord, ticket: wide })),
          lit({
            calls: [
              ...busyLight.calls,
              call("long", {
                agent: "long",
                what: oneLongWord,
                card: wide,
              }),
            ],
            gaps: [{ ...silentLaptop, name: oneLongWord }],
            unclear: ["long"],
          }),
        ],
      });
      await row(page, "long").waitFor();
      await expect(overhang(page)).resolves.toBeLessThanOrEqual(0);
    },
  );

  it("Who waits below the edge of the window is counted in its color at the top", async () => {
    const { page, standIn } = await open({
      viewport: { width: 1720, height: 1000 },
      floor: [at(laptop()), ...all(longList)],
    });
    const last = row(page, "many-39");
    await last.waitFor();
    const box = await last.boundingBox();
    expect(box?.y).toBeGreaterThan(1000);
    const count = exactly(page.getByRole("banner"), "1 waiting");
    const { fill } = await lookOf(last);
    await expect(lookOf(count)).resolves.toMatchObject({ fill });
    await last.scrollIntoViewIfNeeded();
    const top = await count.boundingBox();
    expect(top?.y).toBeGreaterThanOrEqual(0);
    standIn.send(...longList.map((one) => now(one, "idle")));
    await exactly(page.getByRole("banner"), "40 idle").waitFor();
    await expect(page.getByText("waiting").count()).resolves.toBe(0);
  });

  it.for(["light", "dark"] as const)(
    "Every text is easy to read, live and lost, in %s",
    async (colorScheme) => {
      const { page, stop } = await open({
        colorScheme,
        losesConnection: true,
        drill: true,
        floor: [
          at(laptop({ reporting: false })),
          at(laptop({ id: "other", name: "Other" })),
          ...all(busyFloor),
          lit({ ...busyLight, gaps: [silentLaptop], unclear: ["silent"] }),
        ],
      });
      await row(page, "silent").waitFor();
      await expect(page.evaluate(faintTexts)).resolves.toStrictEqual([]);
      await stop();
      await page.getByText("OpsFloor does not answer.").waitFor();
      await expect(page.evaluate(faintTexts)).resolves.toStrictEqual([]);
    },
  );

  it("A page that cannot draw what it was told never says that it is live", async () => {
    const { page, standIn } = await open({
      breaks: true,
      drill: true,
      losesConnection: true,
      floor: [at(laptop()), is(agent("a"))],
    });
    await row(page, "a").waitFor();
    // It is no text, and cannot be made into one.
    const title = { toString: 1 };
    standIn.send(fromTheFuture(agent("a"), { title }));
    const said = page.getByRole("heading", {
      name: "This page cannot show what OpsFloor sent",
    });
    const drill = page.getByRole("banner").getByText("This is a drill.");
    await expect(see(said, drill)).resolves.toBe(true);
    standIn.send(now(agent("b"), "waiting"));
    standIn.drop();
    // It connects anew after 3 seconds, and gets a whole snapshot.
    const news = (): number =>
      standIn.asked.filter(({ path: name }) => name.endsWith("/events")).length;
    await vi.waitFor(
      () => {
        expect(news()).toBe(2);
      },
      { timeout: 10_000 },
    );
    await expect(page.getByRole("status").textContent()).resolves.toBe(
      "Not live",
    );
  });

  it.for([400, 860, 1600])(
    "Stepping back with the keyboard never hides a link under the header, at %i pixels",
    async (width) => {
      const linked = linking(
        "link",
        Array.from({ length: 49 }, () => "https://example.com/made-up"),
      );
      const { page } = await open({
        viewport: { width, height: 900 },
        floor: [at(laptop()), ...all(linked)],
      });
      await row(page, "link-48").waitFor();
      await page.getByRole("link").last().focus();
      const hidden: string[] = [];
      for (const _ of linked) {
        hidden.push(...(await page.evaluate(coveredLink)));
        await page.keyboard.press("Shift+Tab");
      }
      expect(hidden).toStrictEqual([]);
      // It went all the way up, so each link was looked at.
      await expect(
        page.evaluate(() => document.activeElement?.tagName),
      ).resolves.toBe("BODY");
    },
  );

  it("A screen reader gets the counts apart from each other", async () => {
    const { page, stop } = await open({
      losesConnection: true,
      floor: [at(laptop()), ...all(busyFloor)],
    });
    await row(page, "silent").waitFor();
    const counts = "2 waiting , 2 working , 2 idle , 1 unknown , 1 ended";
    const banner = page.getByRole("banner");
    await expect(banner.ariaSnapshot()).resolves.toContain(
      `paragraph: ${counts}`,
    );
    await stop();
    await page.getByText("OpsFloor does not answer.").waitFor();
    await expect(banner.ariaSnapshot()).resolves.toContain(
      `Last known: ${counts}`,
    );
  });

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

  it("Says the whole time that it is a drill, on a lost page too", async () => {
    const { page, standIn, stop } = await open({
      drill: true,
      losesConnection: true,
      floor: [at(laptop())],
    });
    const said = page.getByRole("banner").getByText("This is a drill.");
    await expect(see(said)).resolves.toBe(true);
    standIn.send(is(agent("a")), lit({ calls: [call("a")] }));
    await row(page, "a").waitFor();
    await expect(see(said)).resolves.toBe(true);
    await stop();
    await lost(page).waitFor();
    await expect(see(said)).resolves.toBe(true);
  });

  it("Says nothing of a drill when it is none", async () => {
    const { page } = await open({ floor: [at(laptop())] });
    await page.getByText("No agent is running.").waitFor();
    await expect(page.getByText("drill").count()).resolves.toBe(0);
  });

  it("Loads an image of its own, and refuses one that is written into the page", async () => {
    const { page, files, address } = await open({ isRefused: true });
    const image =
      '<svg xmlns="http://www.w3.org/2000/svg" width="7" height="7"></svg>';
    await writeFile(path.join(files, "assets/made-up.svg"), image);
    /** Its width, or 0 when the browser did not load it. It runs in the page. */
    const widthOf = async (url: string): Promise<number> =>
      page.evaluate(async (source) => {
        const one = new Image();
        one.src = source;
        document.body.append(one);
        try {
          await one.decode();
        } catch {
          // The browser refused it, and its width says so.
        }
        return one.naturalWidth;
      }, url);
    await expect(widthOf(`${address}/assets/made-up.svg`)).resolves.toBe(7);
    await expect(
      widthOf(`data:image/svg+xml,${encodeURIComponent(image)}`),
    ).resolves.toBe(0);
  });

  it.runIf(screenshots !== "")(
    "Pictures for the pull request",
    async () => {
      await mkdir(screenshots, { recursive: true });
      for (const scene of Object.keys(scenes)) {
        for (const colorScheme of ["light", "dark"] as const) {
          for (const width of [400, 1600]) {
            await takePicture(scene, colorScheme, width);
          }
        }
      }
      await takePicture("on", "light", 1280);
      await expect(readdir(screenshots)).resolves.toHaveLength(21);
    },
    120_000,
  );
});
