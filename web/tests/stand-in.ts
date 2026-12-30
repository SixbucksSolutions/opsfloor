// Stands in for OpsFloor's program, for the page's tests and while the page is worked on. It serves the API of api/openapi.json as far as the
// page asks for it, and the built page if there is one. It has no guard.
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import {
  createServer,
  type IncomingHttpHeaders,
  type ServerResponse,
} from "node:http";
import path from "node:path";
import type { Event, Light } from "../src/api/types.ts";
import { after, emptyFloor } from "../src/floor.ts";

const kinds: Readonly<Record<string, string>> = {
  ".css": "text/css",
  ".html": "text/html; charset=utf-8",
  ".ico": "image/x-icon",
  ".js": "text/javascript",
  ".png": "image/png",
  ".svg": "image/svg+xml",
};

/** That of `crates/opsfloor/src/page.rs`. The page has to work with it, so that text of an agent could not run even if it got into the page as HTML. */
const policy =
  "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

export interface StandIn {
  readonly port: number;
  /** The headers of each request to the API, in the order in which they came. */
  readonly asked: readonly {
    readonly path: string;
    readonly headers: IncomingHttpHeaders;
  }[];
  /** Changes the floor, and tells every open page. */
  readonly send: (...events: readonly Event[]) => void;
  /** Ends every connection for news, as a program that stops does. */
  readonly drop: () => void;
  /** From now on it refuses everything with this message, or takes it again when there is none. */
  readonly refuse: (message?: string) => void;
  /** From now on it takes a connection for news and says nothing on it, or speaks again. */
  readonly mute: (isMute: boolean) => void;
  readonly close: () => Promise<void>;
}

export interface Options {
  /** 0 takes any that is free. */
  readonly port?: number;
  /** The folder of the built page. */
  readonly page?: string;
  /** Whether it says that this is a drill. */
  readonly drill?: boolean;
}

function write(stream: ServerResponse, event: Event): void {
  stream.write(`data: ${JSON.stringify(event)}\n\n`);
}

function json(answer: ServerResponse, status: number, body: unknown): void {
  answer.writeHead(status, { "content-type": "application/json" });
  answer.end(JSON.stringify(body));
}

export async function startStandIn({
  port = 0,
  page,
  drill = false,
}: Options = {}): Promise<StandIn> {
  let floor = emptyFloor;
  /** Letter by letter as it was sent. In `floor` it is in the page's own words. */
  let light: Light = {
    state: "unknown",
    calls: [],
    gaps: [],
    unclear: [],
    prompts_unseen: [],
  };
  let refusal: string | undefined;
  let isMuted = false;
  const streams = new Set<ServerResponse>();
  const asked: { path: string; headers: IncomingHttpHeaders }[] = [];

  const api = (name: string, answer: ServerResponse): void => {
    if (refusal !== undefined) {
      json(answer, 403, { message: refusal });
    } else if (name === "/api/v1/agents") {
      json(answer, 200, [...floor.agents.values()]);
    } else if (name === "/api/v1/events") {
      answer.writeHead(200, {
        "cache-control": "no-store",
        "content-type": "text/event-stream",
      });
      answer.flushHeaders();
      streams.add(answer);
      answer.on("close", () => {
        streams.delete(answer);
      });
      if (!isMuted) {
        write(answer, {
          type: "snapshot",
          agents: [...floor.agents.values()],
          sites: [...floor.sites.values()],
          light,
          drill,
        });
      }
    } else {
      json(answer, 404, { message: "There is nothing here." });
    }
  };

  const file = async (name: string, answer: ServerResponse): Promise<void> => {
    const wanted = name === "/" ? "/index.html" : name;
    try {
      if (page === undefined) {
        throw new Error("This one serves the API alone");
      }
      // `URL` has taken every `..` out of the name.
      const bytes = await readFile(path.join(page, wanted));
      answer.writeHead(200, {
        "content-security-policy": policy,
        "content-type":
          kinds[path.extname(wanted)] ?? "application/octet-stream",
      });
      answer.end(bytes);
    } catch {
      answer.writeHead(404);
      answer.end();
    }
  };

  const server = createServer(({ url = "/", headers }, answer) => {
    const name = new URL(url, "http://127.0.0.1").pathname;
    if (name.startsWith("/api/")) {
      asked.push({ path: name, headers });
      api(name, answer);
    } else {
      void file(name, answer);
    }
  });
  server.listen(port, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (address === null || typeof address === "string") {
    throw new Error("The server has no port");
  }

  const drop = (): void => {
    for (const stream of streams) {
      stream.destroy();
    }
  };
  return {
    port: address.port,
    asked,
    send: (...events): void => {
      for (const sent of events) {
        const event = sent.type === "snapshot" ? { ...sent, drill } : sent;
        floor = after(floor, event);
        if ("light" in event) {
          ({ light } = event);
        }
        for (const stream of streams) {
          write(stream, event);
        }
      }
    },
    drop,
    refuse: (message): void => {
      refusal = message;
    },
    mute: (isMute): void => {
      isMuted = isMute;
    },
    close: async (): Promise<void> => {
      const closed = once(server, "close");
      server.close();
      server.closeAllConnections();
      await closed;
    },
  };
}
