<!--
  Every agent that OpsFloor knows, each under the one that started it, and the machines that do not report.
-->
<script lang="ts">
  import type { AgentId, Site } from "../api/types.ts";
  import { callersOf } from "../floor.ts";
  import type { PartProps } from "../live.svelte.ts";
  import { timeWords } from "../words.ts";
  import AgentRow from "./AgentRow.svelte";
  import { Folds } from "./folds.svelte.ts";
  import { Stillness } from "./stillness.svelte.ts";
  import { type Branch, type Row, rowsOf, treeOf } from "./tree.ts";

  const { floor, link, isOld, today }: PartProps = $props();

  const agents = $derived(floor.agents);
  const callers = $derived(callersOf(floor));
  const hasNews = $derived(link.state === "live" || floor.sites.size > 0);

  const folds = new Folds();
  $effect(() => folds.follow());
  $effect(() => {
    folds.saw(agents.keys());
  });

  /** What stands where. */
  interface Places {
    readonly branches: readonly Branch[];
    readonly silent: readonly Site[];
  }

  const stillness = new Stillness();
  let last: Places | undefined;
  /**
   * While somebody points at the tree, all of it stays where it is. What a row says is always from the last news. An empty tree has nothing to
   * point at, and holding it would say that nobody runs.
   */
  const places = $derived.by(() => {
    if (!stillness.isHeld || last === undefined || last.branches.length === 0) {
      last = {
        branches: treeOf(agents),
        silent: [...floor.sites.values()].filter(({ reporting }) => !reporting),
      };
    }
    return last;
  });
  const rows = $derived(rowsOf(places.branches, (id) => folds.has(id)));

  function isEmpty({ id }: Site): boolean {
    return agents.values().every(({ site }) => site !== id);
  }

  let section: HTMLElement | undefined;
  /** The row that the keyboard was in last. */
  let current = $state<AgentId>();
  const firstStop = $derived(
    (rows.find(({ branch }) => branch.agent.id === current) ?? rows[0])?.branch
      .agent.id,
  );

  const lineOf = (id: AgentId): HTMLElement | null | undefined =>
    section?.querySelector<HTMLElement>(`[data-agent="${CSS.escape(id)}"]`);

  function noteRow({ target }: FocusEvent): void {
    if (target instanceof Element) {
      current =
        target.closest<HTMLElement>("[data-agent]")?.dataset["agent"] ??
        current;
    }
  }

  function goTo(row: Row | undefined): void {
    if (row !== undefined) {
      lineOf(row.branch.agent.id)?.focus();
    }
  }

  /** Folds a branch, or opens it, and leaves the keyboard on its row. A click gives no frame, which is for who uses the keyboard. */
  function fold({ branch, isFolded }: Row, focusVisible?: boolean): void {
    folds.set(branch.agent.id, !isFolded);
    lineOf(branch.agent.id)?.focus({
      preventScroll: true,
      ...(focusVisible === undefined ? {} : { focusVisible }),
    });
  }

  /** What a key does in this row, if it does anything. */
  function actionOf(key: string, row: Row): (() => void) | undefined {
    const place = rows.indexOf(row);
    const isOpen = row.branch.children.length > 0 && !row.isFolded;
    switch (key) {
      case "ArrowDown": {
        return () => {
          goTo(rows[place + 1]);
        };
      }
      case "ArrowUp": {
        return () => {
          goTo(rows[place - 1]);
        };
      }
      case "Home": {
        return () => {
          goTo(rows[0]);
        };
      }
      case "End": {
        return () => {
          goTo(rows.at(-1));
        };
      }
      case "ArrowRight": {
        return () => {
          if (row.isFolded) {
            fold(row);
          } else if (isOpen) {
            goTo(rows[place + 1]);
          }
        };
      }
      case "ArrowLeft": {
        return () => {
          if (isOpen) {
            fold(row);
          } else {
            goTo(rows.find(({ branch }) => branch.agent.id === row.above?.id));
          }
        };
      }
      default: {
        return undefined;
      }
    }
  }

  function onkeydown(event: KeyboardEvent, row: Row): void {
    const { altKey, ctrlKey, key, metaKey, shiftKey, target } = event;
    if (altKey || ctrlKey || metaKey || shiftKey) {
      return;
    }
    const line = lineOf(row.branch.agent.id);
    const action =
      key === "Enter" && target === line
        ? () => {
            line?.querySelector<HTMLElement>(".open a")?.click();
          }
        : actionOf(key, row);
    if (action !== undefined) {
      event.preventDefault();
      action();
    }
  }

  /** Every row that is on the page, from top to bottom. */
  function linesNow(): AgentId[] {
    return [
      ...(section?.querySelectorAll<HTMLElement>("[data-agent]") ?? []),
    ].flatMap(({ dataset }) => dataset["agent"] ?? []);
  }

  interface Focus {
    readonly element: HTMLElement;
    readonly id: AgentId;
    readonly order: readonly AgentId[];
  }

  /** What in the tree has the keyboard's focus, and the order of the rows at this moment. */
  function focusNow(): Focus | undefined {
    const element = document.activeElement;
    if (
      !(element instanceof HTMLElement) ||
      section?.contains(element) !== true
    ) {
      return undefined;
    }
    const id = element.closest<HTMLElement>("[data-agent]")?.dataset["agent"];
    return id === undefined ? undefined : { element, id, order: linesNow() };
  }

  /** All that can move what has the focus, or take it away. */
  const news = $derived({ rows, floor });
  let before: { readonly news: unknown; readonly focus: Focus | undefined };

  $effect.pre(() => {
    before = { news, focus: focusNow() };
  });

  $effect(() => {
    if (before.news !== news || before.focus === undefined) {
      return;
    }
    const { element, id, order } = before.focus;
    if (element === document.activeElement) {
      return;
    }
    if (element.isConnected) {
      // The browser takes the focus from what is moved.
      element.focus({ preventScroll: true });
      return;
    }
    // Its row, or else the next one that is still there, or the one before.
    const place = order.indexOf(id);
    const near = [...order.slice(place), ...order.slice(0, place).toReversed()]
      .map((one) => lineOf(one))
      .find((line) => line instanceof HTMLElement);
    (near ?? section)?.focus({ preventScroll: true });
  });
</script>

<!-- It can have the focus only when the last row is gone that had it. -->
<section
  aria-label="Agents"
  tabindex="-1"
  bind:this={section}
  {@attach stillness.over}
>
  {#each places.silent as site (site.id)}
    <div class="notice">
      <h2><bdi>{site.name}</bdi> does not report</h2>
      <p>
        {#if isEmpty(site)}
          The list has no agent of it because nobody is watching. Some may be
          running, and some may wait for you.
        {:else}
          Agents may be missing here, and what you see of them may be old.
        {/if}
        {#if site.seen_at === null}
          It has not reported since OpsFloor started.
        {:else}
          It last reported at {timeWords(site.seen_at, today)}.
        {/if}
      </p>
    </div>
  {/each}

  {#if rows.length > 0}
    <div
      role="treegrid"
      tabindex="-1"
      aria-label="Agents, each under the one that started it"
      onfocusin={noteRow}
    >
      {#each rows as row (row.branch.agent.id)}
        <AgentRow
          {row}
          {agents}
          {callers}
          sites={floor.sites}
          {isOld}
          {today}
          isFirstStop={row.branch.agent.id === firstStop}
          onfold={() => {
            fold(row, false);
          }}
          onkeydown={(event: KeyboardEvent) => {
            onkeydown(event, row);
          }}
        />
      {/each}
    </div>
  {:else if hasNews && floor.sites.size === 0}
    <div class="notice">
      <h2>OpsFloor watches no machine</h2>
      <p>So it cannot see any agent, and some may be running.</p>
    </div>
  {:else if hasNews && places.silent.length === 0}
    <p>
      {isOld
        ? "No agent was running when the last news came."
        : "No agent is running."}
    </p>
  {/if}
</section>

<style>
  /* So that a row can go by the width of the tree, which has the whole window or only a part of it. */
  section {
    container-type: inline-size;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    color: var(--doubt);
    font-size: 1rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .notice {
    border: 2px dashed var(--doubt);
    margin-block-end: 0.75rem;
    overflow-wrap: anywhere;
    padding: 0.625rem 0.75rem;
  }

  /* What stands in the place of an empty list. */
  section > p {
    color: var(--quiet);
    padding: 1rem;
  }
</style>
