<!--
  The chats whose prompts OpsFloor would not notice: how many, what to do about it, and which. They do not change the light, by Terry's decision
  (docs/adr/0004). So this is no block of color, and stands where nobody has to click, point or scroll to read it.

  The calls above it come first. When there is little room, two chats are in view and below them how many more there are, and the names scroll.
-->
<script lang="ts">
  import { targetOf } from "../words.ts";
  import {
    type Missed,
    missedParts,
    moreWords,
    type Remedy,
    rowsFor,
  } from "./missed.ts";

  interface Props {
    readonly missed: readonly Missed[];
    readonly remedies: readonly Remedy[];
  }

  const { missed, remedies }: Props = $props();

  let names: HTMLElement | undefined = $state();
  let rows: HTMLElement | undefined = $state();
  /** How much room the names have. It never depends on how many of them are in view. */
  let room = $state(0);
  let scrolled = $state(0);
  function rowHeight(): number {
    return rows?.firstElementChild?.getBoundingClientRect().height ?? 0;
  }
  const inView = $derived.by(() => {
    const height = rowHeight();
    // Before it is measured, all of them are there. `room` is a whole number, and can be a little less than the rows are.
    return room === 0 || height === 0
      ? missed.length
      : rowsFor(missed.length, Math.floor((room + 1) / height));
  });
  const below = $derived.by(() => {
    const height = rowHeight();
    const above = height === 0 ? 0 : Math.round(scrolled / height);
    return Math.max(missed.length - inView - above, 0);
  });
  $effect(() => {
    names?.style.setProperty("--chats", `${missed.length}`);
    names?.style.setProperty("--in-view", `${inView}`);
  });
  function noteScroll(): void {
    scrolled = rows?.scrollTop ?? 0;
  }
  /** A turn of the wheel is more than all that is in view, and would skip names. So it moves by what is in view at the most. */
  function turn(wheel: WheelEvent): void {
    if (rows === undefined || wheel.ctrlKey || wheel.deltaY === 0) {
      return;
    }
    const { scrollTop, scrollHeight, clientHeight } = rows;
    const isAtEnd =
      wheel.deltaY < 0
        ? scrollTop <= 0
        : scrollTop + clientHeight >= scrollHeight - 1;
    if (!isAtEnd && Math.abs(wheel.deltaY) > clientHeight) {
      wheel.preventDefault();
      rows.scrollBy(0, Math.sign(wheel.deltaY) * clientHeight);
    }
  }
</script>

<div data-missed>
  <h3>
    {#each missedParts(missed.length) as words (words)}<b>{words}</b>{/each}
  </h3>
  {#each remedies as { lab, text, guide } (lab)}
    <p>
      {#if guide !== undefined}
        <!-- At the start of its line. "Answer" is at the end of a call's, so neither gets under a pointer that is on the way to the other. -->
        <a
          href={guide.link}
          rel="noopener noreferrer"
          target={targetOf(guide.link)}
        >
          Set up the hook
        </a>
      {/if}
      {text}
    </p>
  {/each}
  <section bind:this={names} bind:clientHeight={room}>
    <!-- A browser lets a person reach what scrolls with the keyboard. -->
    <ul bind:this={rows} onscroll={noteScroll} onwheel={turn}>
      {#each missed as { id, name, project, helpers } (id)}
        <li>
          <bdi>{name}</bdi>{#if project !== undefined}<em>
              , in <bdi>{project}</bdi>
            </em>{/if}{#if helpers.length > 0}<span>
              , with {#each helpers as helper, place (place)}{place > 0
                  ? ", "
                  : ""}<bdi>{helper}</bdi>{/each}
            </span>{/if}
        </li>
      {/each}
    </ul>
    {#if inView < missed.length}
      <!-- A screen reader reads all the names, and needs no word about the eye. -->
      <small aria-hidden="true">{moreWords(below)}</small>
    {/if}
  </section>
</div>

<style>
  /* Its parts stand in the column of the light, so that the rows alone give way to the calls. */
  div {
    display: contents;
  }

  h3,
  p,
  ul {
    margin: 0;
    padding: 0;
  }

  h3,
  p,
  section {
    flex: none;
    padding-inline: 0.75rem;
  }

  h3 {
    border-block-start: 1px solid var(--line);
    font-size: 1rem;
    padding-block-start: 0.375rem;
  }

  /* A computer with wide letters MUST NOT need a line more where the light has a fixed height. The narrowest window has room for two. */
  @media (22rem <= width < 75rem) {
    h3 {
      display: flex;
      white-space: pre;
    }

    b:first-child {
      overflow: hidden;
      text-overflow: ellipsis;
    }

    b:last-child {
      flex: none;
    }
  }

  p,
  section {
    font-size: 0.875rem;
    line-height: 1.2rem;
  }

  /* One line whatever the font, since the light has a fixed height above the tree. The link comes first in it, so that it is never cut off. */
  p {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  p,
  em,
  span,
  small {
    color: var(--quiet);
  }

  a {
    color: var(--link);
  }

  /* It gives way long before the list does, which stands first and shrinks by a millionth of that. */
  section {
    --row: 1.2rem;

    block-size: calc(var(--chats) * var(--row));
    flex: 0 1000000 auto;
    margin-block-end: 0.25rem;
    min-block-size: calc(min(var(--chats), 3) * var(--row));
    overflow: hidden;
  }

  ul {
    block-size: calc(var(--in-view) * var(--row));
    list-style: none;
    overflow-y: auto;
    scroll-snap-type: y mandatory;
  }

  ul:focus-visible {
    outline: 2px solid var(--text);
    outline-offset: -2px;
  }

  li {
    block-size: var(--row);
    display: flex;
    scroll-snap-align: start;
    white-space: nowrap;
  }

  /* What tells two of the same name apart is never cut off for the name. */
  li > * {
    flex: 0 1 auto;
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  em {
    flex: none;
    font-style: normal;
    max-inline-size: 50%;
  }

  small {
    block-size: var(--row);
    display: block;
    font-size: inherit;
  }
</style>
