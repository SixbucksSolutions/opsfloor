// The tree in a real browser, against the stand-in.
/// <reference lib="dom" />
import type { Locator, Page } from "playwright-core";
import { describe, expect, it, vi } from "vitest";
import type { Agent } from "../../src/api/types.ts";
import {
  agent,
  busyFloor,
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
  part,
  row,
  see,
  stands,
} from "./setup.ts";
import type { StandIn } from "../stand-in.ts";

const oneLongWord = "a".repeat(300);

/** The row of an agent that stands right under another one. */
const under = (page: Page, parent: string, child: string): Locator =>
  page.locator(
    `li:has(> [data-agent="${parent}"]) > ul > li > [data-agent="${child}"]`,
  );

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
    await expect(page.locator("[data-agent]").count()).resolves.toBe(4);
    const top = row(page, keeper);
    const first = under(page, keeper, architect);
    const second = under(page, architect, lead);
    await expect(
      see(
        exactly(top, "Unknown"),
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
    await expect(isBrokenInto(page)).resolves.toBe(false);
  });

  it("The made-up story ends with everybody back, in four levels", async () => {
    const { page, standIn } = await open({ time: "2026-01-01T12:02:00Z" });
    standIn.send(...storyUntil(Number.POSITIVE_INFINITY));
    await page.locator('[data-light="calm"]').waitFor();
    const [first, second, third, fourth] = [
      row(page, keeper),
      under(page, keeper, architect),
      under(page, architect, lead),
      under(page, lead, reader),
    ];
    await expect(
      see(
        exactly(first, "Idle"),
        exactly(second, "Working"),
        exactly(third, "Idle"),
        exactly(fourth, "Working"),
      ),
    ).resolves.toBe(true);
    await expect(page.locator("[data-agent]").count()).resolves.toBe(4);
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
    await exactly(row(page, "bad"), "#0008").waitFor();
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
      const shape = await row(page, "waits").locator("svg").innerHTML();
      const { fill: ground } = await lookOf(page.getByRole("banner"));
      expect(stands(wanted.fill, ground)).toBe(true);
      for (const id of doing) {
        const its = row(page, id);
        await expect(lookOf(its)).resolves.toStrictEqual(wanted);
        await expect(its.locator("svg").innerHTML()).resolves.toBe(shape);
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
      const bare = { commands: 0, ticket: null, open_url: null, title: null };
      const full = {
        commands: 12,
        ticket: card("#0007", { title: oneLongWord }),
        open_url: "https://example.com/made-up",
        title: oneLongWord,
        project: oneLongWord,
        model: oneLongWord,
      };
      for (const [different, sign] of [
        [bare, "No title"],
        [full, oneLongWord],
      ] as const) {
        standIn.send(
          ...all(busyFloor.map((one) => ({ ...one, ...different }))),
        );
        const shown = part(page, "tree")
          .locator(".title")
          .getByText(sign, { exact: true });
        await vi.waitFor(async () => {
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
    expect(said).toStrictEqual([
      "Waiting",
      "Unknown",
      "Needs permission",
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
    await expect(model.textContent()).resolves.toBe("Model not known");
    await expect(model.getAttribute("class")).resolves.toMatch(/missing/u);
    await expect(
      row(page, "model").locator(".model").textContent(),
    ).resolves.toBe("opus");
  });
});
