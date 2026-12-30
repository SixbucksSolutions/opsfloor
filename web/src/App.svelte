<!--
  The page: every agent that OpsFloor knows, and whether the page and OpsFloor themselves still get news.
-->
<script lang="ts">
  import AgentRow from "./AgentRow.svelte";
  import type { Site } from "./api/types.ts";
  import { Live } from "./live.svelte.ts";
  import { treeOf } from "./tree.ts";
  import { countsOf, timeWords } from "./words.ts";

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

  /** For the console of the browser, since a boundary keeps the mistake to itself. */
  function note(mistake: unknown): void {
    reportError(mistake);
  }

  function isEmpty({ id }: Site): boolean {
    return agents.values().every(({ site }) => site !== id);
  }
</script>

<!-- Whatever goes wrong while the page is drawn takes away all of it. Otherwise it could say that it is live, and not show who waits. -->
<svelte:boundary onerror={note}>
  <header class={{ old: isOld }}>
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
    <p class="counts">
      {#if isOld && agents.size > 0}<span>Last known:</span>{/if}
      {#each countsOf(agents.values()) as { status, count }, place (status)}
        {#if place > 0}<span class="separator">,</span>{/if}<span
          class={status}
        >
          {count}
          {status}
        </span>
      {/each}
    </p>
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
      <p class="empty">
        {isOld
          ? "No agent was running when the last news came."
          : "No agent is running."}
      </p>
    {/if}
  </main>

  {#snippet failed()}
    <header>
      <h1>OpsFloor</h1>
      <p role="status" class="link">Not live</p>
    </header>
    <section class="notice lost" role="alert">
      <h2>This page cannot show what OpsFloor sent</h2>
      <p>
        Some agents may wait for you. Reload the page. OpsFloor may have been
        updated while it was open.
      </p>
    </section>
  {/snippet}
</svelte:boundary>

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
    /* The header lies over the list. Without this, the browser would put a link that is reached with the keyboard under it. */
    scroll-padding-block-start: 6rem;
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

  /* It stays in view, so that nobody who waits is only below the edge of the window. Its height never depends on the counts. */
  header {
    align-items: baseline;
    background: var(--ground);
    border-block-end: 1px solid var(--line);
    display: grid;
    gap: 0 1.5rem;
    grid-template-columns: auto auto minmax(0, 1fr);
    inset-block-start: 0;
    padding: 0.75rem 1rem;
    position: sticky;
    z-index: 1;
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
    block-size: 1.35rem;
    color: var(--quiet);
    overflow: hidden;
    /* So that it cuts the separators off too. Otherwise one of them makes a narrow page wider than its window. */
    position: relative;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .counts > span {
    margin-inline-end: 0.75rem;
  }

  /* For a screen reader, which knows nothing of the gap that a person sees. */
  .counts > .separator {
    clip-path: inset(50%);
    margin: 0;
    position: absolute;
  }

  /* As its row looks. */
  .counts > .waiting {
    background: var(--alarm);
    color: var(--on-alarm);
    font-weight: 800;
    padding-inline: 0.5rem;
  }

  h2 {
    overflow: hidden;
    text-overflow: ellipsis;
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

  /* No color at all, so that nothing here looks as if it were true now. It stays as easy to read. */
  .old {
    --alarm: var(--quiet);
    --busy: var(--quiet);
    --doubt: var(--quiet);
    --link: var(--quiet);
    --on-alarm: var(--ground);

    color: var(--quiet);
    filter: grayscale(1);
  }

  header.old .link {
    color: var(--text);
  }

  @media (width < 60rem) {
    header {
      grid-template-columns: auto minmax(0, 1fr);
    }

    .counts {
      grid-column: 1 / -1;
    }
  }

  @media (forced-colors: active) {
    .counts > .waiting {
      --alarm: Highlight;
      --on-alarm: HighlightText;

      forced-color-adjust: none;
    }
  }
</style>
