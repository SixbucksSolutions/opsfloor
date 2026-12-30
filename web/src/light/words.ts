// What only the light says.
import type {
  Agent,
  AgentId,
  Call,
  LightState,
  Site,
  SiteId,
} from "../api/types.ts";
import type { PageGap } from "../floor.ts";
import { needWords } from "../words.ts";

/** What the light says first, in words that nobody can take for each other. */
export const headings: Readonly<Record<LightState, string>> = {
  on: "You are needed",
  calm: "Nobody needs you",
  unknown: "STALE",
};

/** How many call, for the big number and the tab. */
export function countWords(calls: number, seesAll: boolean): string {
  return `${calls}${seesAll ? "" : "+"}`;
}

/** One sentence more. `misses` is for when there are chats whose prompts OpsFloor would not notice, since it does not see everything then. */
export function summaryOf(
  state: LightState,
  calls: number,
  seesAll: boolean,
  isOld: boolean,
  misses = false,
): string {
  if (isOld) {
    const waited = calls === 1 ? "1 call waited" : `${calls} calls waited`;
    return calls === 0
      ? "The news stopped. Somebody may need you."
      : `The news stopped. ${waited} for you then.`;
  }
  if (state === "on") {
    const who =
      calls === 1 ? "1 call waits for you" : `${calls} calls wait for you`;
    return seesAll ? `${who}.` : `${who}, and there may be more.`;
  }
  if (state === "calm") {
    return misses
      ? "As far as OpsFloor can see."
      : "OpsFloor sees everything that it watches.";
  }
  return "Somebody may need you.";
}

/** What the sign offers when nobody who waits is in view, and where they are. Without a call, somebody only may wait. */
export function wayTo(calls: number, hidden: "above" | "below"): string {
  const them = calls === 1 ? "it" : "them";
  return `Show ${calls === 0 ? "who" : them} ${hidden}`;
}

/** What the browser's tab says. Its first letters are what a narrow tab still shows. */
export function tabTitle(
  state: LightState,
  calls: number,
  seesAll: boolean,
): string {
  const said =
    state === "on"
      ? `${countWords(calls, seesAll)} ${calls === 1 && seesAll ? "needs" : "need"} you`
      : headings[state];
  return `${said} | OpsFloor`;
}

/** What to call an agent. It is text from an agent, unless that one has no title or has just left. */
export function titleOf(agent: Agent | undefined): string {
  return agent === undefined
    ? "an agent that is not in the list"
    : (agent.title ?? "an agent with no title");
}

/** The same where it stands first. One with no title has its project behind it, since several can have none. */
export function nameOf(agent: Agent | undefined): string {
  if (agent === undefined) {
    return "An agent that is not in the list";
  }
  const { title, project } = agent;
  const where = project === null ? "" : `, in ${project}`;
  return title ?? `An agent with no title${where}`;
}

/** Who calls. An agent's title is text from an agent. */
export function callerOf(
  { agent, answer_url: answer }: Pick<Call, "agent" | "answer_url">,
  agents: ReadonlyMap<AgentId, Agent>,
): { readonly name: string; readonly isKnown: boolean } {
  const caller = agent === null ? undefined : agents.get(agent);
  if (caller !== undefined) {
    return { name: caller.title ?? "An agent with no title", isKnown: true };
  }
  return {
    name:
      agent === null && answer === null
        ? "Agent not known, card not signed"
        : "Agent not known, not in the list",
    isKnown: false,
  };
}

/** Where an agent runs that no link goes to, so that a person can find it. The folder is text from an agent. */
export function placeOf(
  { site, folder }: Pick<Agent, "folder" | "site">,
  sites: ReadonlyMap<SiteId, Site>,
): string {
  const machine = `Runs on ${sites.get(site)?.name ?? site}`;
  return typeof folder === "string" ? `${machine} in ${folder}` : machine;
}

/** What the person has to do. It is text from an agent, or a card's title, unless the agent only stands at a prompt. */
export function whatOf(
  {
    card,
    waiting_for: need,
    what,
  }: Pick<Call, "card" | "waiting_for" | "what">,
  isOld: boolean,
): string {
  if (what !== null) {
    return what;
  }
  return need !== null || card === null ? needWords(need, isOld) : card.title;
}

/** What a screen reader hears of one new call. One that cannot be read MUST NOT take the light away, since its entry says so by itself. */
function newsOf(call: Call, agents: ReadonlyMap<AgentId, Agent>): string {
  try {
    const { name, isKnown } = callerOf(call, agents);
    return `${isKnown ? name : "An agent that is not known"} needs you: ${whatOf(call, false)}.`;
  } catch {
    return "A new call cannot be shown.";
  }
}

/** What a screen reader hears of new calls. More than three at once would be a long speech. */
export function callWords(
  calls: readonly Call[],
  agents: ReadonlyMap<AgentId, Agent>,
): string {
  return calls.length > 3
    ? `${calls.length} new calls.`
    : calls.map((call) => newsOf(call, agents)).join(" ");
}

/** What OpsFloor cannot see. The first is followed by the name of who does not report, and the second stands alone. */
export const gapWords: Readonly<
  Record<PageGap["watched"], { readonly of: string; readonly nameless: string }>
> = {
  agents: {
    of: "The agents on",
    nameless: "Any agent, since OpsFloor watches no machine.",
  },
  cards: {
    of: "The cards of",
    nameless: "Any card, since OpsFloor reads no board.",
  },
  other: {
    of: "Something that this page has no word for, on",
    nameless: "Something that this page has no word for. Reload the page.",
  },
};
