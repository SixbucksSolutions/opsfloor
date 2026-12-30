<!--
  The light: whether anybody needs a person, who, and what OpsFloor cannot see. Its three states have to look different from across the room:

  - **On** is a full yellow block with the number of calls.
  - **Calm** is a full green block with a white lamp and no number. It burns, so that nobody takes it for one that is switched off.
  - **Unknown** is caution tape: diagonal stripes in yellow and black, and no number. Things are not normal, since OpsFloor cannot see.

  The sign is as high in one state as in the others, and nothing comes between it and the list. So no news moves an entry.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { seesEverything } from "../floor.ts";
  import { lightStateOf, type PartProps } from "../live.svelte.ts";
  import { timeWords } from "../words.ts";
  import { whenAlone } from "./alone.ts";
  import CallEntry from "./CallEntry.svelte";
  import { missedIn, remediesFor } from "./missed.ts";
  import MissedChats from "./MissedChats.svelte";
  import { after, nothingYet, tidied } from "./places.ts";
  import { clearTab, showInTab } from "./tab.ts";
  import { type Hidden, watchView } from "./view.ts";
  import {
    countWords,
    gapWords,
    headings,
    summaryOf,
    titleOf,
    wayTo,
  } from "./words.ts";

  const { floor, link, isOld, today }: PartProps = $props();

  // Before anything here can go wrong.
  clearTab();

  const light = $derived(floor.light);
  const shown = $derived(lightStateOf(light, link));
  const count = $derived(light.calls.size);
  const seesAll = $derived(seesEverything(light));
  const number = $derived(countWords(count, seesAll));
  /** What it could not notice when the last news came says nothing about now. */
  const missed = $derived(isOld ? [] : missedIn(floor));
  const remedies = $derived(remediesFor(missed));
  /** One word says it all when OpsFloor cannot tell, by Terry's decision. A page that has lost OpsFloor says that too. */
  const summary = $derived(
    shown === "unknown" && !isOld
      ? ""
      : summaryOf(shown, count, seesAll, isOld, missed.length > 0),
  );
  /** What it could not see when the last news came says nothing about now. */
  const gaps = $derived(isOld ? [] : light.gaps);
  const unclear = $derived(isOld ? [] : light.unclear);

  let list: HTMLElement | undefined = $state();
  let hidden: Hidden = $state();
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
  /** Somebody has scrolled the list, and what is in it is held as long as that needs. */
  let isHeld = $state(false);
  let rest: HTMLElement | undefined = $state();
  /** What is in the list MUST NOT get shorter than what somebody has scrolled to, or the browser would move all of it down. */
  function holdScroll(): void {
    const inside = list?.firstElementChild;
    if (list !== undefined && inside instanceof HTMLElement) {
      const { scrollTop, clientHeight } = list;
      isHeld = scrollTop > 0;
      inside.style.minBlockSize = isHeld ? `${scrollTop + clientHeight}px` : "";
    }
  }
  // The list grows by what the words below it leave. At its end, the browser would then move the entries down.
  const below = $derived(missed.length + remedies.length);
  function leaveRoom(): void {
    const inside = list?.firstElementChild;
    if (
      isHeld &&
      list !== undefined &&
      rest !== undefined &&
      inside instanceof HTMLElement
    ) {
      inside.style.minBlockSize = `${list.scrollTop + rest.clientHeight}px`;
    }
  }
  $effect.pre(() => {
    // Before each change of that, whatever it is.
    if (below >= 0) {
      untrack(leaveRoom);
    }
  });
  let whole: HTMLElement | undefined = $state();
  /** The same for all of the light. It scrolls only where a window is so low that a call and the words below it do not both fit. */
  let isMoved = $state(false);
  function holdWhole(): void {
    if (whole !== undefined && rest !== undefined) {
      const { scrollTop, clientHeight } = whole;
      isMoved = scrollTop > 0;
      rest.style.minBlockSize = isMoved
        ? `${scrollTop + clientHeight - rest.offsetTop}px`
        : "";
    }
  }
  /** Lets go of that, and scrolls back to the top. So the next call does not come while its number is cut in half. */
  function fitWhole(): void {
    if (whole !== undefined && rest !== undefined) {
      rest.style.minBlockSize = "";
      whole.scrollTop = 0;
      holdWhole();
    }
  }
  /** Scrolls back to where something is, when the list has become shorter. */
  function fitScroll(): void {
    const inside = list?.firstElementChild;
    if (inside instanceof HTMLElement) {
      inside.style.minBlockSize = "";
      holdScroll();
    }
  }

  /** The list closes up under the pointer and never above it. So no entry comes under a pointer that rests on it, however long it does. */
  async function closeUp(): Promise<void> {
    if (list === undefined) {
      return;
    }
    const entries = [...list.querySelectorAll(":scope > div > ul > li")];
    const place = entries.findIndex((entry) => entry.matches(":hover"));
    const isTouched = list.matches(":hover");
    // Between two entries of a scrolled list, or under the last one, closing up would bring another one there.
    if (isTouched && isHeld && place === -1) {
      return;
    }
    memory = tidied(memory, place + 1);
    await tick();
    if (!isTouched) {
      fitScroll();
    }
    if (whole?.matches(":hover") !== true) {
      fitWhole();
    }
  }
  $effect(() =>
    hasOver || isHeld || isMoved
      ? whenAlone(() => {
          void closeUp();
        })
      : undefined,
  );
  // Nobody needs anybody, so nothing is left to hold a place for. The moment is for a click that was meant for the last call: the next one MUST NOT
  // come under it.
  $effect(() => {
    if (!hasOver || shown !== "calm") {
      return undefined;
    }
    const timer = setTimeout(() => {
      memory = tidied(memory);
    }, 3000);
    return () => {
      clearTimeout(timer);
    };
  });

  /** The entries of those who wait, or else of those who may. */
  function callsIn(within: Element): HTMLElement[] {
    const calls = [...within.querySelectorAll<HTMLElement>("[data-call]")];
    return calls.length > 0
      ? calls
      : [...within.querySelectorAll<HTMLElement>("[data-gone].unseen")];
  }
  // A call that waits can be out of view, under some that are over or in a list that somebody has scrolled. The sign then leads there.
  $effect(() => {
    const entries =
      list === undefined || memory.places.length === 0 ? [] : callsIn(list);
    if (list === undefined || entries.length === 0) {
      hidden = undefined;
      return undefined;
    }
    return watchView(list, entries, (where) => {
      hidden = where;
    });
  });
  /** The pointer is on the sign, so the whole list may close up. */
  async function show(): Promise<void> {
    memory = tidied(memory);
    await tick();
    fitScroll();
    const [first] = list === undefined ? [] : callsIn(list);
    first?.scrollIntoView({ block: "nearest" });
    first?.querySelector("a")?.focus({ preventScroll: true });
  }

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
  class={shown}
  aria-labelledby="light"
  data-light={shown}
  bind:this={whole}
  onscroll={holdWhole}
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
          stroke="var(--calm)"
          stroke-width="1.75"
        />
      </svg>
    {/if}
    <div class="words">
      <h2 id="light">{headings[shown]}</h2>
      {#if summary !== "" || hidden !== undefined}
        <p>
          {summary}
          {#if hidden !== undefined && !isOld}
            <button type="button" onclick={show}>{wayTo(count, hidden)}</button>
          {/if}
        </p>
      {/if}
    </div>
  </div>

  <!-- A screen reader says what comes in here. The sign is not read out by itself, or it would say each new call twice. -->
  <div class="said" role="status">
    {#key memory.said.turn}<p>{memory.said.text}</p>{/key}
  </div>

  <!-- Two parts of one column: the list first, and below it what is always in view, so that nobody has to scroll for it. -->
  <div class="rest" bind:this={rest}>
    <div
      class={["list", { old: isOld, calls: memory.places.length > 0 }]}
      bind:this={list}
      onscroll={holdScroll}
    >
      {#if memory.places.length + gaps.length + unclear.length > 0}
        <div>
          {#if memory.places.length > 0}
            <ul>
              {#each memory.places as { call, presence } (call.id)}
                <CallEntry
                  {call}
                  {presence}
                  agents={floor.agents}
                  sites={floor.sites}
                  {isOld}
                  {today}
                />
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
      {/if}
    </div>

    {#if missed.length > 0}
      <MissedChats {missed} {remedies} />
    {/if}
  </div>
</section>

<style>
  /*
    Above the tree it always has the same height. Otherwise each call would move every row of the tree. Beside the tree it is as high as what it
    says, and at the most as high as `App.svelte` lets it be. The list scrolls and the sign does not, so the sign never lies over an entry.
  */
  section {
    --sign: 8rem;

    /* The sign, one call, and the words about three chats. */
    block-size: 24.75rem;
    border-block-end: 1px solid var(--line);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    /* For a window so low, or words so long, that not all of it fits. Nothing then lies over the tree. */
    /* Otherwise the browser keeps what is below the calls in its place, and moves "Answer" for that. */
    overflow-anchor: none;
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

  .sign {
    align-items: center;
    background: var(--ground);
    block-size: var(--sign);
    box-sizing: border-box;
    display: flex;
    flex: none;
    gap: 1rem;
    overflow: hidden;
    padding: 0.5rem 1rem;
    position: relative;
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
    background: var(--calm);
    color: var(--on-calm);
  }

  .calm .mark {
    block-size: 3rem;
    inline-size: 3rem;
  }

  .calm h2 {
    font-weight: 800;
  }

  .calm .words > p {
    font-weight: 600;
  }

  .unknown .sign {
    background: repeating-linear-gradient(
      -45deg,
      var(--on-call) 0 1.25rem,
      var(--call) 1.25rem 2.5rem
    );
  }

  /* No stripe runs behind the words, and the plate is black, so that it is no yellow block with black words. */
  .unknown .words {
    background: var(--on-call);
    color: var(--call);
    margin-inline: auto;
    /* So much of the tape stays in sight in the narrowest window too. */
    max-inline-size: calc(100% - 4.5rem);
    padding: 0.5rem 0.75rem;
  }

  /* A stripe that comes close to a letter looks like a part of it. */
  .unknown .words:not(:has(p)) {
    padding: 1.25rem 2.25rem;
  }

  .unknown h2 {
    font-size: 2.5rem;
    font-weight: 800;
    line-height: 2.75rem;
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

  .rest {
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-block-size: 0;
    min-inline-size: 0;
  }

  .list {
    min-block-size: 0;
    min-inline-size: 0;
    overflow-y: auto;
    /* A scrollbar would move "Answer" aside when it comes. */
    scrollbar-gutter: stable;
  }

  /* Calls come first, so one always has room. */
  .calls {
    min-block-size: 9.875rem;
  }

  button {
    background: none;
    border: 0;
    color: inherit;
    cursor: pointer;
    font: inherit;
    padding: 0;
    text-decoration: underline;
  }

  /* All of the sign is its button. */
  button::after {
    content: "";
    inset: 0;
    position: absolute;
  }

  button:focus-visible {
    outline: none;
  }

  button:focus-visible::after {
    outline: 0.25rem solid currentColor;
    outline-offset: -0.5rem;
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

  /* With a sentence below the word there is room for a larger plate only from here on. */
  @media (width >= 44rem) {
    .unknown .words:has(p) {
      padding: 1rem 1.25rem;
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

      block-size: 28.25rem;
    }

    .on .mark {
      max-inline-size: 4rem;
    }

    .unknown .words {
      max-inline-size: calc(100% - 2rem);
    }
  }

  /* Room for the sign beside the list, both still above the tree. */
  @media (44rem <= width < 75rem) {
    section {
      --sign: 14rem;

      block-size: 16.75rem;
      display: grid;
      grid-template: minmax(0, 1fr) / 20rem minmax(0, 1fr);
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
      max-block-size: inherit;
    }

    /* Or all the room that there is below the sign. In a window lower than that, the sign leads to the call. `App.svelte` has the same sum. */
    .calls {
      min-block-size: clamp(
        0rem,
        100dvh - var(--header) - 1rem - var(--sign),
        9.875rem
      );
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

  /* The light may have to scroll here. The room for its scrollbar is always kept, or "Answer" would move aside for it. */
  @media (width >= 75rem) and (height < 35rem) {
    section {
      scrollbar-gutter: stable;
    }
  }

  /* Windows takes away the fills, and with them what tells the states apart. Its own color for what is chosen stays, and the tape and the lamp have that of the text. */
  @media (forced-colors: active) {
    .sign {
      forced-color-adjust: none;
    }

    .on .sign {
      --call: Highlight;
      --on-call: HighlightText;
    }

    .calm .sign {
      --calm: Canvas;
      --on-calm: CanvasText;
    }

    .unknown .sign {
      --call: CanvasText;
      --on-call: Canvas;
    }
  }
</style>
