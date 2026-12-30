import process from "node:process";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Where OpsFloor's program listens while the page is worked on. `npm run dev` passes on to it what the page asks of /api.
const port = process.env["OPSFLOOR_API_PORT"] ?? "8822";

export default defineConfig({
  plugins: [svelte()],
  // The tests run the page as a browser does, with its effects. Without the condition they would get Svelte for a server.
  test: { environment: "happy-dom" },
  ...(process.env["VITEST"] === undefined
    ? {}
    : { resolve: { conditions: ["browser"] } }),
  server: {
    host: "127.0.0.1",
    proxy: { "/api": { target: `http://127.0.0.1:${port}` } },
  },
});
