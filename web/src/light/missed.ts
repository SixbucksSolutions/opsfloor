// The chats whose prompts OpsFloor would not notice, by `prompts_unseen`, and what a person can do about it.
import type { AgentId } from "../api/types.ts";
import type { Floor } from "../floor.ts";
import { labMark } from "../logos/labs.ts";
import { safeLink } from "../words.ts";
import { nameOf, titleOf } from "./words.ts";

/** One chat, or a subagent whose chat is not in the list. */
export interface Missed {
  readonly id: AgentId;
  /** What it is called. It is text from an agent. */
  readonly name: string;
  /** Its project, where another one has the same name. That is text from an agent too. */
  readonly project: string | undefined;
  /** What its subagents are called whose prompts would not be noticed either. A person answers those in the chat too. */
  readonly helpers: readonly string[];
  /** As the API has it, or nothing when the agent has just left. */
  readonly lab: string | undefined;
}

/** Each of those chats once, in the order of the page's agents. So a new one comes last, and news moves no other one. */
export function missedIn({
  agents,
  light,
}: Pick<Floor, "agents" | "light">): readonly Missed[] {
  const chatOf = (id: AgentId): AgentId => {
    const session = agents.get(id)?.session ?? null;
    return session !== null && agents.has(session) ? session : id;
  };
  const chats = Map.groupBy(light.prompts_unseen, chatOf);
  const known = [...agents.keys()].filter((id) => chats.has(id));
  const ids = [...new Set([...known, ...chats.keys()])];
  const alike = Map.groupBy(ids, (id) => nameOf(agents.get(id)));
  return ids.map((id) => {
    const agent = agents.get(id);
    const name = nameOf(agent);
    // The name of one with no title has its project already.
    const isShared =
      (alike.get(name)?.length ?? 0) > 1 && (agent?.title ?? null) !== null;
    return {
      id,
      name,
      project: isShared ? (agent?.project ?? undefined) : undefined,
      helpers: (chats.get(id) ?? [])
        .filter((one) => one !== id)
        .map((one) => titleOf(agents.get(one))),
      lab: agent?.lab,
    };
  });
}

/** What a person can read to set up what tells OpsFloor of a lab's prompts. */
interface Guide {
  readonly file: string;
  readonly url: string;
}

const docs = "https://github.com/SixbucksSolutions/opsfloor/blob/main/";

/** Another lab needs no line here: the page then says only what does not run. */
const guides: ReadonlyMap<string, Guide> = new Map(
  [["openai", "docs/codex-hook.md"] as const].map(([lab, file]) => [
    lab,
    { file, url: `${docs}${file}` },
  ]),
);

/** What to do about the chats of one lab. */
export interface Remedy {
  readonly lab: string;
  readonly text: string;
  /** Where the words "Set up the hook" lead, which then stand before `text`. */
  readonly guide: { readonly link: string } | undefined;
}

/** One short line for each lab that has such a chat. */
export function remediesFor(missed: readonly Missed[]): readonly Remedy[] {
  const labs = [...new Set(missed.map(({ lab }) => lab))].filter(
    (lab): lab is string => lab !== undefined && lab !== "",
  );
  return labs.map((lab) => {
    const { name } = labMark(lab);
    const them = labs.length === 1 ? "them" : `those of ${name}`;
    const guide = guides.get(lab);
    const link = safeLink(guide?.url ?? null);
    return guide === undefined || link === undefined
      ? {
          lab,
          text: `OpsFloor's hook for ${name} does not run there.`,
          guide: undefined,
        }
      : {
          lab,
          text: `to see ${them}: ${guide.file}`,
          guide: { link },
        };
  });
}

/** What the light says of so many chats, in two parts. The second has the number, and is never cut off. */
export const missedParts = (
  chats: number,
): readonly [what: string, where: string] => [
  "OpsFloor would miss prompts",
  ` in ${chats === 1 ? "1 chat" : `${chats} chats`}`,
];

/** What a screen reader hears of the first ones. More than three names at once would be a long speech. */
export function firstMissedWords(missed: readonly Missed[]): string {
  const names =
    missed.length > 3 ? "" : `: ${missed.map(({ name }) => name).join(", ")}`;
  return `${missedParts(missed.length).join("")}${names}.`;
}

/** How many of these are in view at once where so many rows fit. When some are not, the last row is for how many there are below. */
export const rowsFor = (chats: number, fitting: number): number =>
  chats <= fitting ? chats : Math.max(fitting - 1, 1);

/** What stands under those in view. */
export const moreWords = (count: number): string =>
  count > 0 ? `And ${count} more, scroll down` : "No more below";
