<!--
  The page: every agent that OpsFloor knows, and whether the page and OpsFloor themselves still get news.
-->
<script lang="ts">
  import AgentRow from "./AgentRow.svelte";
  import type { Site } from "./api/types.ts";
  import { Live } from "./live.svelte.ts";
  import { treeOf } from "./tree.ts";
  import { countWords, timeWords } from "./words.ts";

  const live = new Live();
  $effect(() => live.start());

  const link = $derived(live.link);
  const isOld = $derived(link.state === "lost");
  const agents = $derived(live.floor.agents);
  const sites = $derived([...live.floor.sites.values()]);
  const silentSites = $derived(sites.filter(({ reporting }) => !reporting));
  const branches = $derived(treeOf(agents));
  const hasNews = $derived(link.state === "live" || sites.length > 0);

  /** The machine matters only when there is more than one. */
  function siteName(id: string): string | undefined {
    return sites.length > 1
      ? (live.floor.sites.get(id)?.name ?? id)
      : undefined;
  }

  function isEmpty({ id }: Site): boolean {
    return agents.values().every(({ site }) => site !== id);
  }
</script>

<header>
  <h1>OpsFloor</h1>
  <p role="status" class={["link", link.state]}>
    {#if link.state === "connecting"}
      Connecting
    {:else if link.state === "lost"}
      Not connected
    {:else if link.back === undefined}
      Live
    {:else}
      Live again since {timeWords(link.back, live.today)}
    {/if}
  </p>
  {#if agents.size > 0}
    <p class="counts">
      {#if isOld}Last known:{/if}
      {countWords(agents.values())}
    </p>
  {/if}
</header>

{#if link.state === "lost"}
  <section class="notice lost" role="alert">
    <h2>This page gets no news from OpsFloor</h2>
    {#if link.reason !== undefined}
      <p>{link.reason.what}</p>
      <p>{link.reason.todo}</p>
    {/if}
    {#if link.news !== undefined}
      <p>
        What you see below is from {timeWords(link.news, live.today)}, and may
        be wrong by now.
      </p>
    {/if}
  </section>
{/if}

<main class={{ old: isOld }}>
  {#each silentSites as site (site.id)}
    <section class="notice silent">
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
          It last reported at {timeWords(site.seen_at, live.today)}.
        {/if}
      </p>
    </section>
  {/each}

  {#if branches.length > 0}
    <ul>
      {#each branches as branch (branch.agent.id)}
        <AgentRow {branch} {isOld} today={live.today} {siteName} />
      {/each}
    </ul>
  {:else if hasNews && sites.length === 0}
    <section class="notice silent">
      <h2>OpsFloor watches no machine</h2>
      <p>So it cannot see any agent, and some may be running.</p>
    </section>
  {:else if hasNews && silentSites.length === 0}
    <p class="empty">No agent is running.</p>
  {/if}
</main>

<style>
  :global(:root) {
    --alarm: #b3261e;
    --busy: #0b6b3a;
    --doubt: #8a4b00;
    --ground: #fff;
    --hatch: #f6ead9;
    --line: #dcdfe4;
    --link: #0b57d0;
    --on-alarm: #fff;
    --quiet: #5c6370;
    --text: #1b1d21;

    background: var(--ground);
    color: var(--text);
    color-scheme: light dark;
    font-family: Inter, system-ui, sans-serif;
    font-size: 100%;
    font-variant-numeric: tabular-nums;
    line-height: 1.35;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --alarm: #ffb4ab;
      --busy: #6fdc9b;
      --doubt: #ffb95c;
      --ground: #15171a;
      --hatch: #2b241a;
      --line: #33373d;
      --link: #a8c7fa;
      --on-alarm: #4a0804;
      --quiet: #a4abb6;
      --text: #e8eaed;
    }
  }

  :global(body) {
    margin: 0;
  }

  header,
  main,
  .notice {
    box-sizing: border-box;
    max-inline-size: 90rem;
  }

  header {
    align-items: baseline;
    display: flex;
    flex-wrap: wrap;
    gap: 0 1.5rem;
    padding: 0.75rem 1rem;
  }

  h1,
  h2,
  p {
    margin: 0;
  }

  h1 {
    font-size: 1.25rem;
  }

  h2 {
    font-size: 1rem;
  }

  ul {
    border-block-start: 1px solid var(--line);
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .link {
    font-weight: 600;
  }

  .live {
    color: var(--busy);
  }

  .counts {
    color: var(--quiet);
  }

  .notice {
    border: 2px dashed var(--doubt);
    margin-block-end: 0.75rem;
    overflow-wrap: anywhere;
    padding: 0.625rem 0.75rem;
  }

  .silent h2 {
    color: var(--doubt);
  }

  .notice.lost {
    border: 3px solid var(--text);
  }

  .empty {
    color: var(--quiet);
    padding: 1rem;
  }

  /* No color at all, so that nothing here looks as if it were true now. */
  .old {
    filter: grayscale(1);
    opacity: 0.6;
  }
</style>
