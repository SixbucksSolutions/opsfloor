// What the start of OpsFloor decides by itself.
import assert from "node:assert/strict";
import { statSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { builtProgram } from "../cargo.ts";
import { buildPage } from "../page.ts";
import { root } from "../run.ts";

describe("The program that Cargo built", () => {
  it("Is where Cargo says, and not where it usually is", () => {
    const messages = [
      { reason: "compiler-artifact", executable: null },
      { reason: "compiler-artifact", executable: "/somewhere/opsfloor" },
      { reason: "build-finished", success: true },
    ];
    const text = messages.map((message) => JSON.stringify(message)).join("\n");
    assert.equal(builtProgram(`${text}\n`), "/somewhere/opsfloor");
  });

  it("Is not there when the build failed", () => {
    assert.equal(
      builtProgram('{"reason":"build-finished","success":false}\n'),
      undefined,
    );
  });
});

describe("The page", () => {
  it("Is left alone when it is the same, so that Cargo has nothing to do", async () => {
    const page = path.join(root, "web/dist/index.html");
    assert.equal((await buildPage()).status, 0);
    const before = statSync(page).mtimeMs;
    assert.equal((await buildPage()).status, 0);
    assert.equal(statSync(page).mtimeMs, before);
  });
});
