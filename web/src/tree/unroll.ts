// Opens the rows of a branch as if they were rolled out from under it, and rolls them up again.
import { cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import type { TransitionConfig } from "svelte/transition";
import type { AgentId } from "../api/types.ts";
import type { Row } from "./tree.ts";

/** How long it takes. Terry asked for 200 to 300 ms. The arrow in `AgentRow.svelte` has the same time, since CSS cannot share it. */
const time = 250;

/** Where a row stands among those that open or close together, from 0, and how many they are. */
interface Share {
  readonly place: number;
  readonly count: number;
}

export type Shares = ReadonlyMap<AgentId, Share>;

/** The rows that are in only one of these two lists, which are those before and after a fold. */
export function sharesOf(
  before: readonly Row[],
  after: readonly Row[],
): Shares {
  const [fewer, more] =
    before.length < after.length ? [before, after] : [after, before];
  const staying = new Set(fewer.map(({ branch }) => branch.agent.id));
  const moving = more
    .map(({ branch }) => branch.agent.id)
    .filter((id) => !staying.has(id));
  return new Map(
    moving.map((id, place) => [id, { place, count: moving.length }]),
  );
}

/**
 * The transition of a row. The rows of a branch have their turn one after another, so that together they look like one sheet, and what is below
 * moves evenly. Svelte turns it around where it is when the branch is folded or opened again meanwhile, and makes a row that closes `inert`.
 *
 * `shareNow` gives the share of the row while a person folds or opens its branch, and nothing when it comes or goes by news.
 */
export function unroll(
  row: HTMLElement,
  shareNow: () => Share | undefined,
): TransitionConfig {
  const { place, count } = shareNow() ?? { place: 0, count: 1 };
  let height: number | undefined;
  return {
    // Svelte keeps this object until the row is open, and asks for the time at each start. So news about a row that still opens has none.
    get duration(): number {
      if (shareNow() === undefined || prefersReducedMotion.current) {
        return 0;
      }
      // Before anything of it moves.
      height ??= row.getBoundingClientRect().height;
      return time;
    },
    easing: cubicOut,
    css: (open): string => {
      const part = Math.min(Math.max(open * count - place, 0), 1);
      // Its line below would still be there when the rest of it is closed.
      return `block-size: ${part * (height ?? 0)}px; border-block-end-width: ${Math.ceil(part)}px; box-sizing: border-box; overflow: hidden`;
    },
  };
}
