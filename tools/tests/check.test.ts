// What the check command and the generator decide by themselves. Their tools have tests of their own.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { describe, it } from "node:test";
import { isCi, selected, verdictOf } from "../check.ts";
import { uncheckedLanguages } from "../checks.ts";
import { isRecording, languageOf } from "../files.ts";
import { formatText } from "../format.ts";
import { generated, outdated } from "../generate.ts";
import { nodeNotice, parts, run } from "../run.ts";

const nothing = (): Uint8Array => new Uint8Array();
const text = (words: string) => (): Uint8Array => Buffer.from(words);

describe("The names of the checks", () => {
  const all = ["rust-lint", "rust-test", "web-build", "web-lint", "generated"];

  it("Runs all without a word, and with one what it stands for", () => {
    assert.deepEqual([...selected(all, [])], all);
    assert.deepEqual(
      [...selected(all, ["rust-lint", "web", "generated"])],
      ["rust-lint", "web-build", "web-lint", "generated"],
    );
  });

  it("Builds the page for the program's tests", () => {
    assert.deepEqual(
      [...selected(all, ["rust"])],
      ["rust-lint", "rust-test", "web-build"],
    );
  });

  it("Refuses a word that stands for nothing", () => {
    assert.throws(
      () => selected(all, ["rust", "lint"]),
      /No check has this name: lint\./u,
    );
  });
});

describe("What an answer comes to", () => {
  const skipped = { status: 75, output: "", skipped: "No browser runs here" };

  it("Lets only a person's computer lack what a check needs", () => {
    assert.equal(verdictOf(skipped, false), "Not run");
    assert.equal(verdictOf(skipped, true), "Failed");
  });

  it("Goes by the status otherwise", () => {
    assert.equal(verdictOf({ status: 0, output: "" }, false), "Passed");
    assert.equal(verdictOf({ status: 1, output: "" }, false), "Failed");
  });
});

describe("The languages", () => {
  it("Knows a file by its name, by its ending and by its first line", () => {
    assert.equal(languageOf("web/src/App.svelte", nothing), "svelte");
    assert.equal(languageOf("web/package-lock.json", nothing), "none");
    assert.equal(
      languageOf(".githooks/pre-commit", text("#!/bin/sh\n")),
      "shell",
    );
    assert.equal(
      languageOf("tool", text("#!/usr/bin/env -S uv run --script\n")),
      "python",
    );
    assert.equal(languageOf("font.woff2", text("a\0b")), "none");
  });

  it("Fails for a language that has no check", () => {
    const { output, status } = uncheckedLanguages([
      { name: "a.go", language: languageOf("a.go", text("package a\n")) },
      { name: "b.ps1", language: languageOf("b.ps1", text("Get-Date\n")) },
      { name: "c.rs", language: "rust" },
    ]);
    assert.equal(status, 1);
    assert.match(output, /^a\.go: .*0010/mu);
    assert.match(output, /^b\.ps1: /mu);
    assert.doesNotMatch(output, /c\.rs/u);
  });

  it("Takes a recording for one by its folder alone", () => {
    assert.ok(isRecording("crates/x/recordings/one/a.json"));
    assert.ok(!isRecording("docs/recordings.md"));
    assert.ok(!isRecording("docs/recordings"));
  });
});

describe("The rest of the check", () => {
  it("Takes CI for on unless it says no", () => {
    assert.deepEqual(
      [undefined, "", "0", "false", "true", "1"].map((value) => isCi(value)),
      [false, false, false, false, true, true],
    );
  });

  it("Divides a list that is too long for one command, and loses no file", () => {
    const files = Array.from(
      { length: 100 },
      (_, index) => `folder/file-${index}`,
    );
    const divided = parts(files, 200);
    assert.ok(divided.length > 1);
    assert.ok(divided.every((part) => part.join('" "').length <= 200));
    assert.deepEqual(divided.flat(), files);
    assert.deepEqual(parts([]), []);
  });
});

/** The generated files of an API whose one type has an ID of this type. */
const describeOne = async (type: string): Promise<Map<string, Buffer>> =>
  generated(async (folder) => {
    const schemas = {
      Agent: {
        type: "object",
        required: ["id"],
        properties: { id: { type } },
      },
    };
    const description = {
      openapi: "3.1.0",
      info: { title: "Test", version: "1" },
      paths: {},
      components: { schemas },
    };
    await writeFile(
      path.join(folder, "openapi.json"),
      JSON.stringify(description),
    );
    await writeFile(path.join(folder, "fake-events.json"), "[]");
  });

/** The same files, all in one folder. */
const flat = (files: ReadonlyMap<string, Buffer>): Map<string, Buffer> =>
  new Map([...files].map(([name, content]) => [path.basename(name), content]));

describe("A format", () => {
  it("Has line feeds alone, also from a program that writes the line ends of Windows", async () => {
    const given: string[] = [];
    const windows = {
      check: "test",
      tools: "node",
      languages: [],
      format: async (_name: string, input: Buffer): Promise<Buffer> => {
        given.push(input.toString());
        const program = String.raw`process.stdout.write('a\r\nb\r\n')`;
        const { stdout } = await run(process.execPath, ["-e", program]);
        return stdout;
      },
    } as const;
    const formatted = await formatText(
      windows,
      "test.sql",
      Buffer.from("a\r\nb\r\n"),
    );
    assert.deepEqual(given, ["a\nb\n"]);
    assert.equal(formatted.toString(), "a\nb\n");
  });
});

it("Keeps a byte order mark, and refuses another encoding", async () => {
  const given: string[] = [];
  const same = {
    check: "same",
    tools: "node",
    languages: ["typescript"],
    format: async (_name: string, input: Buffer): Promise<Buffer> => {
      given.push(input.toString());
      return input;
    },
  } as const;
  const marked = Buffer.from("\uFEFFa;\r\n");
  const formatted = await formatText(same, "a.ts", marked);
  assert.deepEqual(given, ["a;\n"]);
  assert.equal(formatted.toString(), "\uFEFFa;\n");
  await assert.rejects(
    formatText(same, "a.ts", Buffer.from("\u00E9", "latin1")),
    /not UTF-8/u,
  );
});

it("Never empties a file when a formatter gives nothing back", async () => {
  const silent = {
    check: "silent",
    tools: "node",
    languages: ["typescript"],
    format: async (): Promise<Buffer> => Buffer.alloc(0),
  } as const;
  await assert.rejects(
    formatText(silent, "a.ts", Buffer.from("a;\n")),
    /silent gave nothing back/u,
  );
});

describe("The generated files", () => {
  it("Differ when a type does, or when a file is missing", async () => {
    const [before, after] = await Promise.all([
      describeOne("string"),
      describeOne("integer"),
    ]);
    const types = before.get("web/src/api/types.ts")?.toString() ?? "";
    assert.match(types, /^\/\/ Generated .*`npm run generate`/u);
    assert.match(types, /^export type Agent = /mu);
    assert.match(types, /readonly id: string;/u);

    const folder = mkdtempSync(path.join(tmpdir(), "opsfloor-test-"));
    try {
      for (const [name, content] of flat(before)) {
        writeFileSync(path.join(folder, name), content);
      }
      assert.deepEqual(outdated(flat(before), folder), []);
      assert.deepEqual(outdated(flat(after), folder), [
        "openapi.json",
        "types.ts",
      ]);
      rmSync(path.join(folder, "fake-events.ts"));
      assert.deepEqual(outdated(flat(before), folder), ["fake-events.ts"]);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});

it("Says when another version of Node runs it than the team's", () => {
  assert.equal(nodeNotice("26.15.1", "26.15.1"), undefined);
  assert.match(
    nodeNotice("26.13.0", "26.15.1") ?? "",
    /^Node 26\.13\.0 .* 26\.15\.1 /u,
  );
});
