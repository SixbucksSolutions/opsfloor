<!--
  The chats whose prompts OpsFloor would not notice: how many, what to do about it, and which. They do not change the light, by Terry's decision
  (docs/adr/0004). So this is no block of color, and stands where nobody has to click, point or scroll to read it.

  The calls above it come first: when there is little room, this names fewer chats, and never less than two and how many more there are.
-->
<script lang="ts">
  import { targetOf } from "../words.ts";
  import { type Missed, missedWords, type Remedy, rowsFor } from "./missed.ts";

  interface Props {
    readonly missed: readonly Missed[];
    readonly remedies: readonly Remedy[];
  }

  const { missed, remedies }: Props = $props();

  let rows: HTMLElement | undefined = $state();
  /** How much room the rows have. It never depends on how many of them are drawn. */
  let room = $state(0);
  const fitting = $derived.by(() => {
    const height = rows?.firstElementChild?.getBoundingClientRect().height ?? 0;
    // Before it is measured, all of them are there. `room` is a whole number, and can be a little less than the rows are.
    return room === 0 || height === 0
      ? missed.length
      : Math.floor((room + 1) / height);
  });
  $effect(() => {
    rows?.style.setProperty("--chats", `${missed.length}`);
  });
  const own = $derived(rowsFor(missed.length, fitting));
  const others = $derived(missed.slice(own));
</script>

{#snippet named({ name, helpers }: Missed)}
  <bdi>{name}</bdi>{#if helpers.length > 0}<span>
      , with {#each helpers as helper, place (place)}{place > 0
          ? ", "
          : ""}<bdi>{helper}</bdi>{/each}
    </span>{/if}
{/snippet}

<div data-missed>
  <h3>{missedWords(missed.length)}</h3>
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
  <ul bind:this={rows} bind:clientHeight={room}>
    {#each missed.slice(0, own) as chat (chat.id)}
      <li>{@render named(chat)}</li>
    {/each}
    {#if others.length > 0}
      <!-- What does not fit is cut off, and a screen reader reads all of it. -->
      <li>
        And {others.length} more: {#each others as chat, place (chat.id)}{place >
          0
            ? "; "
            : ""}{@render named(chat)}{/each}
      </li>
    {/if}
  </ul>
</div>

<style>
  /* Its parts stand in the column of the light, so that the rows alone give way to the calls. */
  div {
    display: contents;
  }

  h3,
  p,
  ul {
    flex: none;
    margin: 0;
    padding: 0 0.75rem;
  }

  h3 {
    border-block-start: 1px solid var(--line);
    font-size: 1rem;
    padding-block-start: 0.375rem;
  }

  p,
  ul {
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
  span {
    color: var(--quiet);
  }

  a {
    color: var(--link);
  }

  /* It gives way long before the list does, which stands first and shrinks by a millionth of that. */
  ul {
    --row: 1.2rem;

    block-size: calc(var(--chats) * var(--row));
    flex: 0 1000000 auto;
    list-style: none;
    margin-block-end: 0.25rem;
    min-block-size: calc(min(var(--chats), 3) * var(--row));
    overflow: hidden;
  }

  li {
    block-size: var(--row);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
