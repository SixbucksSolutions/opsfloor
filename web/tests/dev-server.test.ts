// @vitest-environment node
import { type IncomingHttpHeaders, request } from "node:http";
import path from "node:path";
import { createServer, type ViteDevServer } from "vite";
import {
  afterAll,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import { startStandIn, type StandIn } from "./stand-in.ts";

let api: StandIn;
let vite: ViteDevServer;
let port: number;

beforeAll(async () => {
  api = await startStandIn();
  vi.stubEnv("OPSFLOOR_API_PORT", String(api.port));
  const root = path.dirname(import.meta.dirname);
  vite = await createServer({
    root,
    configFile: path.join(root, "vite.config.ts"),
    logLevel: "silent",
    cacheDir: path.join(root, "node_modules/.cache/vite-dev-server-test"),
    // Any port that is free. Everything else is as `npm run dev` has it.
    server: { port: 0, strictPort: false },
  });
  await vite.listen();
  const address = vite.httpServer?.address();
  if (typeof address !== "object" || address === null) {
    throw new Error("Vite has no port");
  }
  ({ port } = address);
});

afterAll(async () => {
  await vite.close();
  await api.close();
  vi.unstubAllEnvs();
});

/** What the dev server answers. `fetch` would not let a test choose the Host. */
async function ask(headers: Record<string, string>): Promise<number> {
  const { promise, resolve, reject } = Promise.withResolvers<number>();
  request({ host: "127.0.0.1", port, path: "/api/v1/agents", headers })
    .on("response", (answer) => {
      answer.resume();
      resolve(answer.statusCode ?? 0);
    })
    .on("error", reject)
    .end();
  return promise;
}

describe("The dev server, between the browser and OpsFloor's guard", () => {
  let before: number;
  const passedOn = (): Pick<IncomingHttpHeaders, "host" | "origin">[] =>
    api.asked
      .slice(before)
      .map(({ headers: { host, origin } }) => ({ host, origin }));

  beforeEach(() => {
    before = api.asked.length;
  });

  it("Its own address becomes the program's", async () => {
    const own = `opsfloor.localhost:${port}`;
    await expect(ask({ host: own, origin: `http://${own}` })).resolves.toBe(
      200,
    );
    const there = `opsfloor.localhost:${api.port}`;
    expect(passedOn()).toStrictEqual([
      { host: there, origin: `http://${there}` },
    ]);
  });

  it("It adds no Origin where the browser sent none", async () => {
    await ask({ host: `opsfloor.localhost:${port}` });
    expect(passedOn()).toStrictEqual([
      { host: `opsfloor.localhost:${api.port}`, origin: undefined },
    ]);
  });

  it("Another Origin is passed on as it is, so the guard sees it", async () => {
    const host = `opsfloor.localhost:${port}`;
    const origins = [
      "https://example.com",
      `http://${host}.example.com`,
      `http://${host}0`,
      `https://${host}`,
      "http://localhost:3000",
      "null",
    ];
    for (const origin of origins) {
      await ask({ host, origin });
    }
    expect(passedOn().map(({ origin }) => origin)).toStrictEqual(origins);
  });

  it("Another name of this computer is passed on as it is", async () => {
    await ask({ host: `127.0.0.1:${port}` });
    expect(passedOn()).toStrictEqual([
      { host: `127.0.0.1:${port}`, origin: undefined },
    ]);
  });

  it.for(["example.com", "opsfloor.localhost.example.com", "opsfloor.local"])(
    "A stranger's name is refused, and never reaches the API: %s",
    async (name) => {
      await expect(ask({ host: `${name}:${port}` })).resolves.toBe(403);
      expect(passedOn()).toStrictEqual([]);
    },
  );

  it("Ends the connection for news when the program does", async () => {
    const answer = await fetch(`http://127.0.0.1:${port}/api/v1/events`);
    const reader = answer.body?.getReader();
    const first = await reader?.read();
    expect(first?.done).toBe(false);
    api.drop();
    await expect(reader?.read()).rejects.toThrow("terminated");
  });
});
