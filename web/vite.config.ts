import process from "node:process";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Where OpsFloor's program listens while the page is worked on. `npm run dev` passes on to it what the page asks of /api.
const port = process.env["OPSFLOOR_API_PORT"] ?? "8822";
const name = "opsfloor.localhost";

export default defineConfig({
  plugins: [svelte()],
  // By itself Vite writes a small image into the code, as a `data:` address. The page's content policy allows only images from OpsFloor itself.
  build: { assetsInlineLimit: 0 },
  // The tests run the page as a browser does, with its effects. Without the condition they would get Svelte for a server.
  test: {
    environment: "happy-dom",
    include: ["src/**/*.test.ts", "tests/*.test.ts"],
  },
  ...(process.env["VITEST"] === undefined
    ? {}
    : { resolve: { conditions: ["browser"] } }),
  server: {
    // Only this computer reaches it. `allowedHosts` stays at its default, which refuses a stranger's name that points here.
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
    proxy: {
      "/api": {
        target: `http://127.0.0.1:${port}`,
        // OpsFloor's guard takes only its own address, and has no exception for this server. So this server's own address becomes
        // the program's. Any other stays as it is, and the guard refuses it.
        configure: (proxy) => {
          proxy.on("proxyReq", (passedOn, { headers, socket }) => {
            const here = `${name}:${socket.localPort}`;
            const there = `${name}:${port}`;
            if (headers.host === here) {
              passedOn.setHeader("host", there);
            }
            if (headers.origin === `http://${here}`) {
              passedOn.setHeader("origin", `http://${there}`);
            }
          });
          // By itself the proxy keeps the browser's connection when the program's one breaks, and the page would notice only after
          // its 45 seconds.
          proxy.on("proxyRes", (answer, _request, passedBack) => {
            answer.on("close", () => {
              if (!answer.complete) {
                passedBack.destroy();
              }
            });
          });
        },
      },
    },
  },
});
