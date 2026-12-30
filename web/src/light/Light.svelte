<!--
  The light: whether anybody needs a person, who, and what OpsFloor cannot see. `#0009` gives it its looks.

  Text from agents and cards goes into the page only as `{text}`, which Svelte puts there as text. The attributes `data-light` and `data-call` are
  for the tests.
-->
<script lang="ts">
  import { seesEverything } from "../floor.ts";
  import { lightStateOf, type PartProps } from "../live.svelte.ts";
  import { timeWords } from "../words.ts";
  import CallEntry from "./CallEntry.svelte";
  import { gapWords, headings, summaryOf, titleOf } from "./words.ts";

  const { floor, link, isOld, today }: PartProps = $props();

  const light = $derived(floor.light);
  const shown = $derived(lightStateOf(light, link));
  const calls = $derived([...light.calls.values()]);
  /** What it could not see when the last news came says nothing about now. */
  const gaps = $derived(isOld ? [] : light.gaps);
  const unclear = $derived(isOld ? [] : light.unclear);
</script>

<section class={shown} aria-labelledby="light" data-light={shown}>
  <!-- A screen reader says all of it whenever a word in it changes, and passes over the list, which can be long. -->
  <div class="sign" role="status">
    <svg viewBox="0 0 16 16" width="40" height="40" aria-hidden="true">
      {#if shown === "on"}
        <path d="M8 0.5 15.8 15H0.2Z" fill="currentColor" />
        <path d="M7 5h2v5H7zM7 11.5h2v2H7z" fill="var(--call)" />
      {:else if shown === "calm"}
        <circle
          cx="8"
          cy="8"
          r="7"
          fill="none"
          stroke="currentColor"
          stroke-width="1.25"
        />
        <path
          d="M4.75 8.25 7 10.5l4.25-4.75"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
      {:else}
        <path
          d="M1 1h14v14H1z"
          fill="none"
          stroke="currentColor"
          stroke-width="1.25"
          stroke-dasharray="2.5 1.75"
        />
        <path
          d="M5.9 6.2a2.1 2.1 0 1 1 3 1.9c-.6.3-.9.7-.9 1.4"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
        />
        <path d="M7.2 10.7h1.6v1.6H7.2z" fill="currentColor" />
      {/if}
    </svg>
    <div class="words">
      <h2 id="light">{headings[shown]}</h2>
      <p>{summaryOf(shown, calls.length, seesEverything(light))}</p>
    </div>
  </div>

  {#if calls.length > 0}
    {#if shown !== "on"}
      <p class="before">When the last news came, these needed you:</p>
    {/if}
    <ul>
      {#each calls as call (call.id)}
        <CallEntry {call} agents={floor.agents} {isOld} {today} />
      {/each}
    </ul>
  {/if}

  <!-- Under the calls, so that a source that falls silent does not move one that somebody is about to click. -->
  {#if gaps.length > 0}
    <p class="before">OpsFloor cannot see:</p>
    <ul class="gaps">
      {#each gaps as { name, seen_at: seen, watched }, place (place)}
        <li>
          {#if name === null}
            {gapWords[watched].nameless}
          {:else}
            {gapWords[watched].of} <bdi>{name}</bdi>.
            {seen === null
              ? "Not once since OpsFloor started."
              : `Last seen ${timeWords(seen, today)}.`}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if unclear.length > 0}
    <ul class="gaps">
      {#each unclear as id (id)}
        <li>
          OpsFloor cannot tell what <bdi>{titleOf(floor.agents.get(id))}</bdi> does.
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  /*
    Above the tree it always has the same height, and scrolls in itself. Otherwise each call would move every row of the tree. Beside the tree it
    is as high as what it says.
  */
  section {
    block-size: 16rem;
    border: 0.25rem solid var(--quiet);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  @media (width >= 75rem) {
    section {
      block-size: auto;
    }
  }

  h2,
  p,
  ul {
    margin: 0;
    padding: 0;
  }

  ul {
    list-style: none;
  }

  h2 {
    font-size: 1.5rem;
    line-height: 1.75rem;
  }

  .sign {
    align-items: center;
    display: flex;
    flex: 1 0 auto;
    gap: 0.75rem;
    padding: 0.75rem;
  }

  .words {
    min-inline-size: 0;
  }

  /* Two lines at all times, so that a longer sentence does not move a call. */
  .words > p {
    min-block-size: 2.7rem;
  }

  svg {
    flex: none;
  }

  .on {
    border-color: var(--call);
  }

  .on .sign {
    background: var(--call);
    color: var(--on-call);
  }

  .on h2 {
    font-weight: 800;
  }

  .calm {
    border-color: var(--busy);
  }

  .calm .sign {
    color: var(--busy);
  }

  .unknown {
    border-style: dashed;
  }

  .unknown .sign {
    color: var(--quiet);
  }

  .before {
    color: var(--quiet);
    flex: none;
    padding: 0.5rem 0.75rem 0.25rem;
  }

  .gaps > li {
    overflow-wrap: anywhere;
    padding: 0.25rem 0.75rem;
  }

  /* Windows takes away the fill, and with it what makes this one stand out. Its own colors for what is chosen stay. */
  @media (forced-colors: active) {
    .on .sign {
      --call: Highlight;
      --on-call: HighlightText;

      forced-color-adjust: none;
    }
  }
</style>
