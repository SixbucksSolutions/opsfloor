import path from "node:path";
import { defineConfig } from "vitest/config";

export default defineConfig({
  root: path.resolve(import.meta.dirname, "../.."),
  test: {
    environment: "node",
    include: ["tests/browser/*.test.ts"],
    // Building the page and starting the browser take a while on a busy computer.
    hookTimeout: 60_000,
    testTimeout: 30_000,
  },
});
