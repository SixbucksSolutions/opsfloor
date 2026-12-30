// The page's connection to OpsFloor. It takes the news, notices when they stop, and comes back by itself.
import type { Event, LightState } from "./api/types.ts";
import { after, emptyFloor, type Floor, type PageLight } from "./floor.ts";
import { everySecond } from "./seconds.ts";
import { dayOf } from "./words.ts";

const eventsPath = "/api/v1/events";
const agentsPath = "/api/v1/agents";

/** The API sends a heartbeat every 15 seconds. So after this long without a message, the connection is gone, whatever the browser says. */
const silence = 45_000;
/** How long it waits before it tries again. */
const pause = 3000;
/** How long OpsFloor has to say why it refused. */
const patience = 5000;

/** Why there is no connection, and what a person can do about it. */
export interface Reason {
  readonly what: string;
  readonly todo: string;
}

export type Link =
  | { readonly state: "connecting" }
  /** `back` is when it came back, if it was lost before. */
  | { readonly state: "live"; readonly back: Date | undefined }
  /** `news` is when the last message came, if one ever did. */
  | {
      readonly state: "lost";
      readonly news: Date | undefined;
      readonly reason: Reason | undefined;
    };

/** What `App.svelte` gives to each part of the page. */
export interface PartProps {
  /** Everything that the news said. On a lost page it is what the last news said. */
  readonly floor: Floor;
  /** The state of the connection, with since when and why. */
  readonly link: Link;
  /** Whether the page has lost its connection, so that all of `floor` may have changed. */
  readonly isOld: boolean;
  /** The day that it is now, for `timeWords`. */
  readonly today: string;
}

/**
 * What the light shows. Without a connection nobody knows whether anybody calls, whatever the last news said, so it is neither calm nor on then.
 */
export function lightStateOf(light: PageLight, link: Link): LightState {
  return link.state === "live" ? light.state : "unknown";
}

const silent: Reason = {
  what: "OpsFloor has sent nothing for 45 seconds.",
  todo: "The page is trying again by itself. If this stays, restart OpsFloor.",
};
const unreadable: Reason = {
  what: "OpsFloor sent something that this page cannot read.",
  todo: "Reload the page. If this stays, restart OpsFloor.",
};
const unreachable: Reason = {
  what: "OpsFloor does not answer.",
  todo: "Start OpsFloor on this computer. The page then comes back by itself.",
};
const brokenOff: Reason = {
  what: "The live news broke off, but OpsFloor still answers.",
  todo: "The page is trying again by itself. If this stays, restart OpsFloor.",
};

const types = ["snapshot", "agent", "agent_left", "site", "light", "heartbeat"];

/** Whether this page knows the type of a message. The API can get new ones, and a page passes over those. */
function isKnown(message: unknown): message is Event {
  return (
    typeof message === "object" &&
    message !== null &&
    "type" in message &&
    types.some((type) => type === message.type)
  );
}

/** The message of a `Problem`, which says what a person can do. */
function problemIn(text: string): string | undefined {
  try {
    const body: unknown = JSON.parse(text);
    return typeof body === "object" &&
      body !== null &&
      "message" in body &&
      typeof body.message === "string"
      ? body.message
      : undefined;
  } catch {
    return undefined;
  }
}

/** Asks OpsFloor why it gave no news, since an `EventSource` does not say. */
async function askWhy(): Promise<Reason> {
  try {
    const answer = await fetch(agentsPath, {
      cache: "no-store",
      signal: AbortSignal.timeout(patience),
    });
    if (answer.ok) {
      return brokenOff;
    }
    return {
      what:
        answer.status < 500
          ? `OpsFloor refused this page (${answer.status}).`
          : `OpsFloor answered with an error (${answer.status}).`,
      todo:
        problemIn(await answer.text()) ??
        "Reload the page. If this stays, restart OpsFloor.",
    };
  } catch {
    return unreachable;
  }
}

/** Measures how long ago now was. A laptop that sleeps can stop one clock, and a person can set the other, so the longer time counts. */
function stopwatch(): () => number {
  const wall = Date.now();
  const steady = performance.now();
  return () => Math.max(Date.now() - wall, performance.now() - steady);
}

export class Live {
  floor: Floor = $state.raw(emptyFloor);
  link: Link = $state.raw({ state: "connecting" });
  today = $state(dayOf(new Date()));

  #events: EventSource | undefined;
  /** Since the last message, or since the page began to connect. */
  #quiet = stopwatch();
  /** Since the last attempt failed. It is there only while the page waits for the next one. */
  #resting: (() => number) | undefined;
  #hasSnapshot = false;
  #news: Date | undefined;

  /** Begins, and gives what ends it. */
  start(): () => void {
    this.#connect();
    const look = (): void => {
      this.#look();
    };
    const stop = everySecond(look);
    // A browser can stop all of a page that nobody sees. So it looks at once when somebody does again.
    document.addEventListener("visibilitychange", look);
    return () => {
      stop();
      document.removeEventListener("visibilitychange", look);
      this.#close();
    };
  }

  #look(): void {
    this.today = dayOf(new Date());
    if (this.#events !== undefined && this.#quiet() >= silence) {
      this.#lose(silent);
      this.#connect();
    } else if (this.#resting !== undefined && this.#resting() >= pause) {
      this.#connect();
    }
  }

  #connect(): void {
    this.#resting = undefined;
    this.#hasSnapshot = false;
    this.#quiet = stopwatch();
    const events = new EventSource(eventsPath);
    this.#events = events;
    events.addEventListener("message", ({ data }: MessageEvent<string>) => {
      this.#take(data);
    });
    // The browser would try again by itself, but not after every failure. So the page always does it.
    events.addEventListener("error", () => {
      this.#lose();
      void this.#explain();
    });
  }

  #close(): void {
    this.#events?.close();
    this.#events = undefined;
  }

  #take(data: string): void {
    this.#quiet = stopwatch();
    try {
      const message: unknown = JSON.parse(data);
      if (!isKnown(message)) {
        return;
      }
      if (message.type === "snapshot") {
        this.#hasSnapshot = true;
        this.link = {
          state: "live",
          back: this.link.state === "lost" ? new Date() : undefined,
        };
      }
      if (this.#hasSnapshot) {
        this.floor = after(this.floor, message);
        this.#news = new Date();
      }
    } catch {
      this.#lose(unreadable);
      this.#resting = stopwatch();
    }
  }

  /** Without a reason, the last one stays until OpsFloor was asked. */
  #lose(reason?: Reason): void {
    this.#close();
    const last = this.link.state === "lost" ? this.link.reason : undefined;
    this.link = { state: "lost", news: this.#news, reason: reason ?? last };
  }

  /** Nothing connects before this has its answer. */
  async #explain(): Promise<void> {
    const reason = await askWhy();
    this.link = { state: "lost", news: this.#news, reason };
    this.#resting = stopwatch();
  }
}
