import { describe, expect, it } from "vitest";
import { latestModels } from "./latest-models.ts";
import { listedNewest, newestWith, shortName } from "./models.ts";

const named = (lab: string, model: string): string | undefined =>
  shortName(lab, model, listedNewest);

describe("The short name of a model", () => {
  it("Has no version for each one in the list of the latest", () => {
    const names = [...latestModels].flatMap(([lab, models]) =>
      models.map((model) => named(lab, model)),
    );
    expect(names).toStrictEqual([
      "Fable",
      "Haiku",
      "Mythos",
      "Opus",
      "Sonnet",
      "Astra",
      "Luna",
      "Sol",
      "Terra",
    ]);
  });

  it.for([
    ["anthropic", "claude-sonnet-5-5", "Sonnet 5.5"],
    ["anthropic", "claude-opus-5", "Opus 5"],
    ["anthropic", "claude-haiku-4-5-20251001", "Haiku 4.5"],
    ["anthropic", "claude-3-5-sonnet-20241022", "Sonnet 3.5"],
    ["anthropic", "claude-opus-4-6[1m]", "Opus 4.6"],
    ["openai", "gpt-6.1-sol", "Sol 6.1"],
    ["openai", "gpt-5.6-luna", "Luna 5.6"],
    // Newer than the list, and of a family that is not in it. Nobody knows whether they are the latest.
    ["anthropic", "claude-opus-5-10", "Opus 5.10"],
    ["openai", "gpt-7-astra", "Astra 7"],
    ["openai", "gpt-7-comet", "Comet 7"],
  ] as const)("Has the version of %s's %s", ([lab, model, name]) => {
    expect(named(lab, model)).toBe(name);
  });

  it("Leaves out the date of a build and the size of the context", () => {
    expect(named("anthropic", "claude-haiku-5-5-20261001")).toBe("Haiku");
    expect(named("anthropic", "claude-opus-5-6[1m]")).toBe("Opus");
    expect(named("anthropic", "claude-opus-5-6[200K]")).toBe("Opus");
  });

  it("Says so when the version is not known", () => {
    expect(named("anthropic", "haiku")).toBe("Haiku ?");
    expect(named("anthropic", "opus[1m]")).toBe("Opus ?");
    expect(named("openai", "astra")).toBe("Astra ?");
  });

  it.for([
    ["openai", "gpt-6"],
    ["openai", "gpt-6-astra-mini"],
    ["openai", "codex-auto-review"],
    ["openai", "o3"],
    ["anthropic", "claude-opus-5-6-preview"],
    ["anthropic", "claude-opus-5-6[preview]"],
    ["anthropic", "claude-opus-5-6[1m][preview]"],
    ["anthropic", "opus[preview]"],
    ["openai", "gpt-6.3-astra-2026-12-01"],
    ["openai", "gpt-6.3-astra-2026-12-10[1m]"],
    ["openai", "gpt-6.3-astra-12-01"],
    ["openai", "gpt-6.3-astra-12-10"],
    ["anthropic", "claude-opus-5-6-12-10"],
    ["anthropic", "claude-opus-5-6-2026-12-10"],
    ["anthropic", "us.anthropic.claude-opus-5-6-v1:0"],
    ["anthropic", "astra"],
    ["anthropic", "gpt-6.3-astra"],
    ["mistral", "mistral-large-3"],
    ["constructor", "__proto__"],
    ["", ""],
  ] as const)("Is none for %s's %s", ([lab, model]) => {
    expect(named(lab, model)).toBeUndefined();
  });

  it("Gives the old latest its version once a newer one was seen, also after that has left", () => {
    const old = { lab: "anthropic", model: "claude-opus-5-6" };
    const seen = newestWith(listedNewest, [
      old,
      { lab: "anthropic", model: "claude-opus-5-10" },
      { lab: "openai", model: "claude-sonnet-9" },
      { lab: "openai", model: "gpt-6.3-astra-2026-12-01" },
      { lab: "openai", model: null },
    ]);
    const later = newestWith(seen, [old]);
    const names = [
      "claude-opus-5-6",
      "claude-opus-5-10",
      "claude-sonnet-5-6",
    ].map((model) => shortName("anthropic", model, later));
    expect(names).toStrictEqual(["Opus 5.6", "Opus 5.10", "Sonnet"]);
    expect(shortName("openai", "gpt-6.3-astra", later)).toBe("Astra");
    expect(named("anthropic", "claude-opus-5-6")).toBe("Opus");
  });
});
