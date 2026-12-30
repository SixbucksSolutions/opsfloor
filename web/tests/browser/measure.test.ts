// Taken out by the next commit. It says how long each step of one test takes on GitHub's Windows, beside all other checks.
/// <reference lib="dom" />
import process from "node:process";
import { describe, expect, it } from "vitest";
import { agent, call } from "../made-up.ts";
import { all, lit, open } from "./setup.ts";

describe("Measures", () => {
  it.runIf(process.platform === "win32")(
    "Each step",
    { timeout: 400_000 },
    async () => {
      const chats = Array.from({ length: 12 }, (_, place) =>
        agent(`chat-${place}`, { lab: "openai", status: "working" }),
      );
      const lines: string[] = [];
      const began = performance.now();
      const widths = Array.from({ length: 30 }, () => [352, 1199]).flat();
      for (const width of widths) {
        const times: number[] = [];
        let last = performance.now();
        const note = (): void => {
          const now = performance.now();
          times.push(Math.round(now - last));
          last = now;
        };
        const { page } = await open({
          viewport: { width, height: 800 },
          floor: [
            ...all(chats),
            lit({
              calls: [call("1")],
              prompts_unseen: chats.map(({ id }) => id),
            }),
          ],
        });
        note();
        await page.evaluate(() => {
          document.documentElement.style.letterSpacing = "0.1em";
        });
        note();
        await page.locator("[data-missed] bdi").count();
        note();
        const inPage = await page
          .locator("[data-missed] h3, [data-missed] li")
          .evaluateAll((ones) => {
            const start = performance.now();
            for (const one of ones) {
              const { left, top } = one.getBoundingClientRect();
              document.elementFromPoint(left + 14, top + 2);
            }
            return Math.round(performance.now() - start);
          });
        note();
        await page.context().close();
        const at = Math.round((performance.now() - began) / 1000);
        lines.push(
          `${at} s, ${width}: open, letters, count, view ${times.join(" ")}, in the page ${inPage}`,
        );
      }
      expect(lines.join("\n")).toBe("");
    },
  );
});
