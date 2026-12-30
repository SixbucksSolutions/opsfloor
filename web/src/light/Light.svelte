<!--
  The light: whether anybody needs a person, who, and what OpsFloor cannot see. Its three states have to look different from across the room:

  - **On** is the largest: a full yellow block with the number of calls.
  - **Calm** is the smallest: one green lamp on open ground, which burns, so that nobody takes it for one that is switched off.
  - **Unknown** is a closed blind: gray slats over the whole block, since OpsFloor cannot see.

  The sign is as high in one state as in the others, and nothing comes between it and the list. So no news moves an entry.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { seesEverything } from "../floor.ts";
  import { lightStateOf, type PartProps } from "../live.svelte.ts";
  import { timeWords } from "../words.ts";
  import { onceAlone } from "./alone.ts";
  import CallEntry from "./CallEntry.svelte";
  import { after, nothingYet, tidied } from "./places.ts";
  import { clearTab, showInTab } from "./tab.ts";
  import {
    countWords,
    gapWords,
    headings,
    summaryOf,
    titleOf,
  } from "./words.ts";

  const { floor, link, isOld, today }: PartProps = $props();

  // Before anything here can go wrong.
  clearTab();

  const light = $derived(floor.light);
  const shown = $derived(lightStateOf(light, link));
  const count = $derived(light.calls.size);
  const seesAll = $derived(seesEverything(light));
  const number = $derived(countWords(count, seesAll));
  /** What it could not see when the last news came says nothing about now. */
  const gaps = $derived(isOld ? [] : light.gaps);
  const unclear = $derived(isOld ? [] : light.unclear);

  let section: HTMLElement | undefined = $state();
  let memory = $state.raw(nothingYet);
  $effect.pre(() => {
    memory = after(
      untrack(() => memory),
      floor,
      shown,
      isOld,
    );
  });

  const hasOver = $derived(
    memory.places.some(({ presence }) => presence === "over"),
  );
  $effect(() =>
    hasOver && section !== undefined
      ? onceAlone(section, () => {
          memory = tidied(memory);
        })
      : undefined,
  );

  function tellTab(): void {
    showInTab(shown, count, seesAll);
  }
  $effect(tellTab);
  // The browser can freeze a tab that nobody looks at, and its title and icon stay as they were. Once it goes on, the page first has to notice how
  // long that took, which it looks for each second.
  $effect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const thaw = (): void => {
      timer = setTimeout(tellTab, 2000);
    };
    document.addEventListener("freeze", clearTab);
    document.addEventListener("resume", thaw);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("freeze", clearTab);
      document.removeEventListener("resume", thaw);
      clearTab();
    };
  });
</script>

<section
  bind:this={section}
  class={shown}
  aria-labelledby="light"
  data-light={shown}
>
  <div class="sign">
    {#if shown === "on"}
      <!-- The sentence beside it says the same. As a drawing it is as wide with any font, so that the words always have their room. -->
      <svg
        class="mark"
        viewBox="0 0 {58 * number.length} 76"
        aria-hidden="true"
      >
        <text
          y="75"
          fill="currentColor"
          font-size="100"
          font-weight="900"
          textLength={58 * number.length}
          lengthAdjust="spacingAndGlyphs"
        >
          {number}
        </text>
      </svg>
      {#key memory.arrivals}
        <span class="flash"></span>
      {/key}
    {:else if shown === "calm"}
      <svg class="mark" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="8" fill="currentColor" />
        <path
          d="M4.25 8.25 7 11l5-5.5"
          fill="none"
          stroke="var(--ground)"
          stroke-width="1.75"
        />
      </svg>
    {/if}
    <div class="words">
      <h2 id="light">{headings[shown]}</h2>
      <p>{summaryOf(shown, count, seesAll, isOld)}</p>
    </div>
  </div>

  <!-- A screen reader says what comes in here. The sign is not read out by itself, or it would say each new call twice. -->
  <div class="said" role="status">
    {#key memory.said.turn}<p>{memory.said.text}</p>{/key}
  </div>

  <div class="list">
    {#if memory.places.length > 0}
      <ul>
        {#each memory.places as { call, presence } (call.id)}
          <CallEntry {call} {presence} agents={floor.agents} {isOld} {today} />
        {/each}
      </ul>
    {/if}

    <!-- Under the calls, so that a source that falls silent does not move one that somebody is about to click. -->
    {#if gaps.length + unclear.length > 0}
      <div class="unseen">
        <h3>OpsFloor cannot see</h3>
        <ul>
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
          {#each unclear as id (id)}
            <li>What <bdi>{titleOf(floor.agents.get(id))}</bdi> does.</li>
          {/each}
        </ul>
      </div>
    {/if}
  </div>
</section>

<style>
  /*
    Above the tree it always has the same height, and scrolls in itself. Otherwise each call would move every row of the tree. Beside the tree it
    is as high as what it says, and `App.svelte` lets it scroll.
  */
  section {
    --sign: 8rem;
    /* How much of the list can be under the sign. */
    --cover: var(--sign);

    block-size: 18rem;
    border-block-end: 1px solid var(--line);
    box-sizing: border-box;
    overflow-y: auto;
    /* So that the flash and the words for a screen reader stay in it. */
    position: relative;
  }

  h2,
  h3,
  p,
  ul {
    margin: 0;
    padding: 0;
  }

  ul {
    list-style: none;
  }

  /* It stays while the list moves under it. */
  .sign {
    align-items: center;
    background: var(--ground);
    block-size: var(--sign);
    box-sizing: border-box;
    display: flex;
    gap: 1rem;
    inset-block-start: 0;
    overflow: hidden;
    padding: 0.5rem 1rem;
    position: sticky;
    z-index: 1;
  }

  .mark {
    flex: none;
  }

  .words {
    min-inline-size: 0;
  }

  h2 {
    font-size: 1.5rem;
    line-height: 1.75rem;
  }

  .on .sign {
    background: var(--call);
    color: var(--on-call);
  }

  .on h2 {
    font-weight: 800;
  }

  .on .words > p {
    font-weight: 600;
  }

  .on .mark {
    block-size: 5.5rem;
    max-inline-size: 7rem;
  }

  .calm .sign {
    color: var(--busy);
  }

  .calm .mark {
    block-size: 3rem;
    inline-size: 3rem;
  }

  .calm p {
    color: var(--quiet);
  }

  .unknown .sign {
    background: repeating-linear-gradient(
      var(--quiet) 0 0.625rem,
      var(--ground) 0.625rem 1rem
    );
  }

  .unknown .words {
    background: var(--ground);
    color: var(--text);
    /* So much of the blind stays closed in the narrowest window too. */
    margin-inline-start: 4.5rem;
    padding: 0.5rem 0.75rem;
  }

  .unseen {
    padding: 0.75rem;
  }

  h3 {
    font-size: 1rem;
  }

  .unseen li {
    overflow-wrap: anywhere;
    padding-block: 0.25rem;
  }

  .list {
    min-inline-size: 0;
  }

  .said {
    block-size: 1px;
    clip-path: inset(50%);
    inline-size: 1px;
    inset-block-start: 0;
    overflow: hidden;
    position: absolute;
  }

  .flash {
    border: 0.75rem solid var(--on-call);
    inset: 0;
    opacity: 0;
    pointer-events: none;
    position: absolute;
  }

  /* Three times, and slower than what can harm somebody. Then it is still, since the light can be on for hours. */
  @media (prefers-reduced-motion: no-preference) {
    .flash {
      animation: flash 0.8s ease-out 3;
    }
  }

  @keyframes flash {
    from {
      opacity: 1;
    }

    to {
      opacity: 0;
    }
  }

  @media (width < 44rem) {
    h2 {
      font-size: 1.25rem;
      line-height: 1.5rem;
    }
  }

  @media (width < 22rem) {
    section {
      --sign: 9.5rem;

      block-size: 20rem;
    }

    .on .mark {
      max-inline-size: 4rem;
    }

    .unknown .words {
      margin-inline-start: 2rem;
    }
  }

  /* Room for the sign beside the list, both still above the tree. */
  @media (44rem <= width < 75rem) {
    section {
      --cover: 0rem;
      --sign: 14rem;

      block-size: var(--sign);
      display: grid;
      grid-template-columns: 20rem minmax(0, 1fr);
    }

    .on .sign {
      align-items: start;
      flex-direction: column;
      gap: 0;
      justify-content: center;
    }

    .on .mark {
      block-size: 6rem;
      margin-block-end: 0.5rem;
      max-inline-size: 100%;
    }
  }

  /* `App.svelte` has the same width. */
  @media (width >= 75rem) {
    section {
      --sign: 11rem;

      block-size: auto;
      border-block-end: 0;
      overflow: visible;
    }

    h2 {
      font-size: 1.75rem;
      line-height: 2rem;
    }

    .on .mark {
      block-size: 8.5rem;
      max-inline-size: 10.5rem;
    }

    .calm .mark {
      block-size: 4rem;
      inline-size: 4rem;
    }
  }

  /* Windows takes away the fills, and with them what tells the states apart. Its own color for what is chosen stays, and the slats and the lamp have that of the text. */
  @media (forced-colors: active) {
    .sign {
      forced-color-adjust: none;
    }

    .on .sign {
      --call: Highlight;
      --on-call: HighlightText;
    }

    .calm .sign {
      --busy: CanvasText;
      --ground: Canvas;
      --quiet: CanvasText;
    }

    .unknown .sign {
      --ground: Canvas;
      --quiet: CanvasText;
      --text: CanvasText;
    }
  }
</style>
