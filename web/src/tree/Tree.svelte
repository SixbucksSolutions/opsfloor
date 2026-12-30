<!--
  Every agent that OpsFloor knows, each under the one that started it, and the machines that do not report.
-->
<script lang="ts">
  import type { Site } from "../api/types.ts";
  import { callersOf } from "../floor.ts";
  import type { PartProps } from "../live.svelte.ts";
  import { timeWords } from "../words.ts";
  import AgentRow from "./AgentRow.svelte";
  import { treeOf } from "./tree.ts";

  const { floor, link, isOld, today }: PartProps = $props();

  const agents = $derived(floor.agents);
  const sites = $derived([...floor.sites.values()]);
  const silentSites = $derived(sites.filter(({ reporting }) => !reporting));
  const branches = $derived(treeOf(agents));
  const callers = $derived(callersOf(floor));
  const hasNews = $derived(link.state === "live" || sites.length > 0);

  /** The machine matters only when there is more than one. */
  function siteName(id: string): string | undefined {
    return sites.length > 1 ? (floor.sites.get(id)?.name ?? id) : undefined;
  }

  function isEmpty({ id }: Site): boolean {
    return agents.values().every(({ site }) => site !== id);
  }
</script>

<section aria-label="Agents">
  {#each silentSites as site (site.id)}
    <div>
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

  {#if branches.length > 0}
    <ul>
      {#each branches as branch (branch.agent.id)}
        <AgentRow {branch} {callers} {isOld} {today} {siteName} />
      {/each}
    </ul>
  {:else if hasNews && sites.length === 0}
    <div>
      <h2>OpsFloor watches no machine</h2>
      <p>So it cannot see any agent, and some may be running.</p>
    </div>
  {:else if hasNews && silentSites.length === 0}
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

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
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

  /* A notice. */
  div {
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
