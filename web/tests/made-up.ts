// Made-up agents for the tests of the page.
import type { Agent, Site } from "../src/api/types.ts";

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

const lead = "lead";

/** One of everything that the page can show, with an agent that waits for an answer. The made-up story of the fake source has none. */
export const busyFloor: readonly Agent[] = [
  agent("architect", {
    title: "Lighthouse architect",
    status: "working",
    commands: 2,
    open_url: "claude://resume?session=made-up-architect",
  }),
  agent(lead, {
    title: "Lamp dev lead",
    lab: "openai",
    model: "astra",
    ticket: "#0007",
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
    folder: "/work/harbor",
    status: "unknown",
    commands: null,
  }),
];
