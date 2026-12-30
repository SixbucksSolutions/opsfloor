<!--
  The page: whether it still gets news from OpsFloor, every agent on the left, and on the right the light that says who needs a person.

  It only puts the parts in their places. What stands in one is that part's own, and `PartProps` is all that each of them gets.
-->
<script lang="ts">
  import { callersOf } from "./floor.ts";
  import Light from "./light/Light.svelte";
  import { Live } from "./live.svelte.ts";
  import Tree from "./tree/Tree.svelte";
  import { countsOf, timeWords } from "./words.ts";

  const live = new Live();
  $effect(() => live.start());

  const link = $derived(live.link);
  const floor = $derived(live.floor);
  const isOld = $derived(link.state === "lost");

  /** For the console of the browser, since a boundary keeps the mistake to itself. */
  function note(mistake: unknown): void {
    reportError(mistake);
  }
</script>

<!-- In every header, that of a page that cannot be drawn too. -->
{#snippet drill()}
  {#if floor.drill}
    <p class="drill">
      <strong>This is a drill.</strong> Somebody can silence OpsFloor's news on purpose.
    </p>
  {/if}
{/snippet}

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
      <!-- The light counts calls. One agent can have several, and a card that nobody signed has none. -->
      {#if floor.agents.size > 0}
        <span>{isOld ? "Agents, last known:" : "Agents:"}</span>
      {/if}
      {#each countsOf(floor.agents.values(), callersOf(floor)) as { status, count }, place (status)}
        {#if place > 0}<span class="separator">,</span>{/if}<span
          class={status}
        >
          {count}
          {status}
        </span>
      {/each}
    </p>
    {@render drill()}
  </header>

  {#if link.state === "lost"}
    <section class="notice lost over" role="alert">
      <h2>This page gets no news from OpsFloor</h2>
      {#if link.reason !== undefined}
        <p>{link.reason.what}</p>
        <p>{link.reason.todo}</p>
      {/if}
      {#if link.news !== undefined}
        <p>
          What you see is from {timeWords(link.news, live.today)}, and may be
          wrong by now.
        </p>
      {/if}
    </section>
  {/if}

  <main>
    <!-- First, since a person who goes through the page with the keyboard or a screen reader needs it first too. -->
    <div class="light">
      <Light {floor} {link} {isOld} today={live.today} />
    </div>
    <div class={["tree", { old: isOld }]}>
      <Tree {floor} {link} {isOld} today={live.today} />
    </div>
  </main>

  {#snippet failed()}
    <header>
      <h1>OpsFloor</h1>
      <p role="status" class="link">Not live</p>
      {@render drill()}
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
    --busy: #0b6b3a;
    /*
      Somebody needs a person. It is a full yellow, by Terry's decision. The one other use of yellow is the caution tape of a light that cannot tell:
      yellow and black, and always striped. He chose it for "be aware, things are not normal". It is not red, since red would say that something is broken.
    */
    --call: #ffd60a;
    /* Nobody needs a person. Terry chose white on a green that WCAG calls AAA, so 7 to 1 or more, in the light page and in the dark one. */
    --calm: #00652e;
    /* Something is not known. It is orange, and never fills a row or the light, so that nobody takes it for a call. */
    --doubt: #8a4b00;
    --ground: #fff;
    /* How high the header is in a window with two columns. */
    --header: 3.5rem;
    --hatch: #f6ead9;
    --line: #dcdfe4;
    --link: #0b57d0;
    --on-call: #1b1d21;
    --on-calm: #fff;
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

  /* The same for the notice at the end of the window. */
  :global(:root:has(.over)) {
    scroll-padding-block-end: 11.5rem;
  }

  :global(:root:has(.drill)) {
    --header: 5rem;

    scroll-padding-block-start: 10rem;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --busy: #6fdc9b;
      --call: #ffe03d;
      --doubt: #ff9d66;
      --ground: #15171a;
      --hatch: #2b241a;
      --line: #33373d;
      --link: #a8c7fa;
      --on-call: #1f1a00;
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

  /* A line with nothing in it would make the header a little lower, and all that is under it would move. */
  .counts::after {
    content: "\200b" / "";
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
    background: var(--call);
    color: var(--on-call);
    font-weight: 800;
    padding-inline: 0.5rem;
  }

  .drill {
    grid-column: 1 / -1;
  }

  /* The light stands above the tree. What it says there MUST NOT move a row, so it keeps its own height (`light/Light.svelte`). */
  main {
    display: grid;
    gap: 0.75rem;
    grid-template-columns: minmax(0, 1fr);
    padding-block-start: 0.75rem;
  }

  /* The end is always free, so that the notice of a lost connection can lie there and every row can be scrolled out from under it. */
  .tree {
    padding-block-end: 12rem;
  }

  .notice {
    border: 2px dashed var(--doubt);
    margin-block-end: 0.75rem;
    overflow-wrap: anywhere;
    padding: 0.625rem 0.75rem;
  }

  .notice.lost {
    border: 3px solid var(--text);
  }

  /*
    It lies over the end of the window and moves nothing, since the connection can go at the moment in which somebody clicks. That click then
    hits what it was meant for, or the notice, and never another link. The light is never under it, unless the window is very low.
  */
  .over {
    background: var(--ground);
    inset-block-end: 0.75rem;
    inset-inline: 1rem;
    margin: 0;
    max-block-size: 10rem;
    max-inline-size: 60rem;
    overflow-y: auto;
    position: fixed;
    z-index: 1;
  }

  /*
    No color at all, so that nothing here looks as if it were true now. It stays as easy to read. The light's list has it too, and its sign has not:
    that one says that things are not normal, which is true now.
  */
  :global(.old) {
    --busy: var(--quiet);
    --call: var(--quiet);
    --doubt: var(--quiet);
    --link: var(--quiet);
    --on-call: var(--ground);

    color: var(--quiet);
    filter: grayscale(1);
  }

  header.old .link,
  header.old .drill {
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

  /*
    From here on there is room for both. The light stays in view while the tree moves past it, and what does not fit into the window can be
    reached by scrolling in it. `light/Light.svelte` has the same width.
  */
  @media (width >= 75rem) {
    main {
      align-items: start;
      gap: 1rem;
      grid-template-areas: "tree light";
      grid-template-columns: minmax(0, 1fr) 24rem;
      padding-inline-end: 1rem;
    }

    .over {
      inset-inline-end: 26rem;
    }

    .tree {
      grid-area: tree;
    }

    .light {
      grid-area: light;
      inset-block-start: calc(var(--header) + 0.5rem);
      max-block-size: calc(100dvh - var(--header) - 1rem);
      overflow-y: auto;
      position: sticky;
    }
  }

  @media (forced-colors: active) {
    .counts > .waiting {
      --call: Highlight;
      --on-call: HighlightText;

      forced-color-adjust: none;
    }
  }
</style>
