// What only the light says.
import type { AgentId, Agent, Call, LightState } from "../api/types.ts";
import type { PageGap } from "../floor.ts";
import { needWords } from "../words.ts";

/** What the light says first, in words that nobody can take for each other. */
export const headings: Readonly<Record<LightState, string>> = {
  on: "You are needed",
  calm: "Nobody needs you",
  unknown: "Not known",
};

/** One sentence more. A screen reader is told of it whenever it changes. */
export function summaryOf(
  state: LightState,
  calls: number,
  seesAll: boolean,
): string {
  if (state === "on") {
    const who =
      calls === 1 ? "1 call waits for you" : `${calls} calls wait for you`;
    return seesAll ? `${who}.` : `${who}, and there may be more.`;
  }
  return state === "calm"
    ? "OpsFloor hears from everything that it watches."
    : "Somebody may need you, and OpsFloor cannot tell.";
}

/** What to call an agent. It is text from an agent, unless that one has no title or has just left. */
export function titleOf(agent: Agent | undefined): string {
  return agent === undefined
    ? "an agent that is not in the list"
    : (agent.title ?? "an agent with no title");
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
        ? "Agent not known, since nobody signed the card"
        : "Agent not known, since it is not in the list",
    isKnown: false,
  };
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
