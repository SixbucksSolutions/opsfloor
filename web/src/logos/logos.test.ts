import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import { laptop } from "../../tests/made-up.ts";
import type { Site } from "../api/types.ts";
import LabLogo from "./LabLogo.svelte";
import { labMark } from "./labs.ts";
import SiteLogo from "./SiteLogo.svelte";

function drawn(put: (target: HTMLElement) => Record<string, unknown>): Element {
  const target = document.createElement("div");
  const logo = put(target);
  onTestFinished(async () => unmount(logo));
  flushSync();
  const [svg, ...others] = target.children;
  if (svg === undefined || others.length > 0) {
    throw new Error("A logo is one drawing");
  }
  return svg;
}

const labLogo = (lab: string | null | undefined): Element =>
  drawn((target) => mount(LabLogo, { target, props: { lab } }));

const siteLogo = (site: Site | null | undefined): Element =>
  drawn((target) => mount(SiteLogo, { target, props: { site } }));

/** The drawing without its name. */
function shape(logo: Element): string {
  return [...logo.children]
    .filter(({ tagName }) => tagName !== "title")
    .map(({ outerHTML }) => outerHTML)
    .join("");
}

describe("The logo of a lab", () => {
  it.for([
    ["anthropic", "Anthropic", "A"],
    ["openai", "OpenAI", "O"],
    ["mistral", "mistral", "Mi"],
    ["meta", "meta", "Me"],
    ["x.ai", "x.ai", "X"],
    ["01-ai", "01-ai", "01"],
    ["智谱", "智谱", "智"],
    ["constructor", "constructor", "Co"],
    ["__proto__", "__proto__", "Pr"],
    ["<b>", "<b>", "B"],
    ["🙂", "🙂", "?"],
    [" ", "Lab not known", "?"],
    [null, "Lab not known", "?"],
    [undefined, "Lab not known", "?"],
  ] as const)("Has a name and letters for %s", ([lab, name, letters]) => {
    expect(labMark(lab)).toMatchObject({ name, letters });
    const logo = labLogo(lab);
    expect(logo.getAttribute("role")).toBe("img");
    expect(logo.querySelector("title")?.textContent).toBe(name);
  });

  it("Tells an unknown lab from a known one with the same first letter", () => {
    const labs = ["anthropic", "alibaba", "openai", "other", "mistral", null];
    const shapes = labs.map((lab) => shape(labLogo(lab)));
    expect(new Set(shapes).size).toBe(labs.length);
  });
});

describe("The logo of a machine", () => {
  it("Says its kind, and its own name if that says more", () => {
    const sites = new Map<string, Site>();
    const said = [
      laptop(),
      laptop({ name: "Kitchen" }),
      laptop({ kind: "aws", name: "lighthouse" }),
      laptop({ kind: "other", name: "" }),
      Object.assign(laptop({ name: "Sputnik" }), { kind: "satellite" }),
      Object.assign(laptop(), { kind: null, name: null }),
      sites.get("gone"),
      null,
    ].map((site) => siteLogo(site).querySelector("title")?.textContent);
    expect(said).toStrictEqual([
      "Laptop",
      "Laptop: Kitchen",
      "AWS: lighthouse",
      "Another machine",
      "Machine not known: Sputnik",
      "Machine not known",
      "Machine not known",
      "Machine not known",
    ]);
  });

  it("Has a drawing of its own for each kind", () => {
    const kinds = ["laptop", "aws", "other", "satellite"];
    const shapes = kinds.map((kind) => {
      const site = Object.assign(laptop(), { kind });
      return shape(siteLogo(site));
    });
    expect(new Set(shapes).size).toBe(kinds.length);
  });
});
