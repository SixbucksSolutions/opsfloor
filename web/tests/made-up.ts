// Made-up agents, cards and calls for the tests of the page.
import { fakeEvents } from "../src/api/fake-events.ts";
import type {
  Agent,
  Call,
  Card,
  Event,
  Gap,
  Light,
  Site,
} from "../src/api/types.ts";

/** An idle session. A test names what is different about its own one. */
export function agent(id: string, different: Partial<Agent> = {}): Agent {
  return {
    id,
    lab_id: `made-up-${id}`,
    lab: "anthropic",
    kind: "session",
    session: null,
    parent: null,
    parent_from: null,
    model: "opus",
    effort: "high",
    speed: "standard",
    site: "laptop",
    project: "Lighthouse",
    folder: "/work/lighthouse",
    ticket: null,
    title: `Agent ${id}`,
    status: "idle",
    waiting_for: null,
    waiting_since: null,
    commands: 0,
    owner: null,
    open_url: null,
    seen_at: "2026-01-01T12:00:00Z",
    ...different,
  };
}

/** A subagent of a session, started by that session unless the test names another parent. */
export function subagent(
  id: string,
  session: string,
  different: Partial<Agent> = {},
): Agent {
  return agent(id, {
    kind: "subagent",
    session,
    parent: session,
    parent_from: "lab",
    ...different,
  });
}

/** A laptop that reports. */
export function laptop(different: Partial<Site> = {}): Site {
  return {
    id: "laptop",
    kind: "laptop",
    name: "Laptop",
    reporting: true,
    seen_at: "2026-01-01T12:00:00Z",
    ...different,
  };
}

/** A card on a board that is on this computer. */
export function card(number: string, different: Partial<Card> = {}): Card {
  return {
    board: { id: "lighthouse", name: "Lighthouse" },
    number,
    title: `Card ${number}`,
    url: "http://127.0.0.1:8811/board/made-up",
    ...different,
  };
}

/** A card that nobody signed and that calls. A test names what is different about its own one. */
export function call(id: string, different: Partial<Call> = {}): Call {
  return {
    id,
    agent: null,
    card: card("#0001"),
    what: null,
    waiting_for: null,
    answer_url: null,
    began_at: "2026-01-01T12:02:00Z",
    ...different,
  };
}

/**
 * The light for these, with the state that OpsFloor gives it: a known call wins over what it cannot see, and prompts that nobody would notice do
 * not change it.
 */
export function light({
  calls = [],
  gaps = [],
  unclear = [],
  prompts_unseen = [],
}: Partial<Omit<Light, "state">> = {}): Light {
  const calm = gaps.length + unclear.length > 0 ? "unknown" : "calm";
  return {
    state: calls.length > 0 ? "on" : calm,
    calls,
    gaps,
    unclear,
    prompts_unseen,
  };
}

/** A machine whose agents nobody sees. */
export const silentLaptop: Gap = {
  watched: "agents",
  name: "Laptop",
  seen_at: "2026-01-01T12:00:00Z",
};

/** What a page has been told that was open from the start of the made-up story until this many seconds after it. */
export function storyUntil(seconds: number): readonly Event[] {
  return fakeEvents
    .filter(({ after_ms: moment }) => moment <= seconds * 1000)
    .map(({ event }) => event);
}

const lead = "lead";

/** One of everything that the tree can show, with an agent that waits for an answer. */
export const busyFloor: readonly Agent[] = [
  agent("architect", {
    title: "Lighthouse architect",
    speed: "fast",
    status: "working",
    commands: 2,
    open_url: "claude://resume?session=made-up-architect",
  }),
  agent(lead, {
    title: "Lamp dev lead",
    lab: "openai",
    model: "astra",
    speed: "ultrafast",
    ticket: card("#0007", { title: "Make the lamp turn" }),
    parent: "architect",
    parent_from: "person",
    status: "waiting",
    waiting_for: "permission",
    waiting_since: "2026-01-01T12:04:00Z",
    open_url: "https://example.com/made-up-lead",
  }),
  subagent("reader", lead, {
    title: "Read the lamp's manual",
    model: "sonnet",
    effort: "medium",
    status: "working",
    commands: 1,
  }),
  subagent("counter", lead, {
    title: "Count the lamp's steps",
    model: "sonnet",
    effort: "low",
    parent: "reader",
    status: "idle",
  }),
  subagent("orphan", lead, {
    title: "Oil the hinges of the lamp room, whose first helper is gone",
    model: "sonnet",
    effort: "medium",
    parent: "gone",
    status: "ended",
  }),
  agent("harbor", {
    title: "Which rope is right for the harbor?",
    project: "Harbor",
    status: "waiting",
    waiting_for: "answer",
    waiting_since: "2026-01-01T12:01:00Z",
    // oxlint-disable-next-line eslint/no-script-url -- The page MUST NOT make a link of it.
    open_url: "javascript:document.title='Broken into'",
  }),
  agent("html", {
    title:
      "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">",
    project: "Harbor",
    model: "haiku",
    effort: null,
  }),
  agent("silent", {
    title: null,
    project: null,
    model: null,
    effort: null,
    speed: null,
    folder: "/work/harbor",
    status: "unknown",
    commands: null,
  }),
];

/** The same, and OpsFloor can tell what each one does. With an agent that is unknown it never says that its light is calm. */
export const clearFloor: readonly Agent[] = busyFloor.filter(
  ({ status }) => status !== "unknown",
);

/** The light that goes with `busyFloor`, with one of each sort of call. */
export const busyLight: Light = light({
  calls: [
    call("harbor", {
      agent: "harbor",
      card: null,
      waiting_for: "answer",
      began_at: "2026-01-01T12:01:00Z",
    }),
    call("unsigned", {
      card: card("#0012", {
        board: { id: "harbor", name: "Harbor" },
        title:
          "<b>Not bold</b> & <img src=x onerror=\"document.title='Broken into'\">",
      }),
    }),
    call("stranger", {
      card: card("#1021", {
        board: { id: "harbor", name: "Harbor" },
        title: "Tie up the boats",
      }),
      what: "Say which rope is right",
      answer_url: "claude://claude.ai/epitaxy/made-up-stranger",
      began_at: "2026-01-01T12:03:00Z",
    }),
    call(lead, {
      agent: lead,
      card: card("#0007", { title: "Make the lamp turn" }),
      what: "Choose the color of the lamp",
      waiting_for: "permission",
      answer_url: "https://example.com/made-up-lead",
      began_at: "2026-01-01T12:04:00Z",
    }),
  ],
});
