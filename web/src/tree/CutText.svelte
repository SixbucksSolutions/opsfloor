<!--
  A title that is cut where it says the same as those beside it, and not where it says something else (`pieces.ts`).
-->
<script lang="ts">
  import type { Piece } from "./pieces.ts";

  const { pieces }: { pieces: readonly Piece[] } = $props();

  const last = $derived(pieces.findLastIndex(({ stays }) => stays));
</script>

<bdi>
  {#each pieces as { text, stays }, place (place)}<span
      class={{ stays, before: place < last }}
    >
      {text}
    </span>{/each}
</bdi>

<style>
  bdi {
    display: flex;
    min-inline-size: 0;
    overflow: hidden;
  }

  span {
    /* Room for the mark. No piece that can give way is much shorter than it. */
    min-inline-size: 1.5em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  /*
    What gives way first: what stands before a difference, down to the mark that says that something is missing, and then what stands after the last
    one. Only when that is not enough does a difference get cut itself, and it says so too. The steps are that large so that the next one does not
    lose even a part of a pixel, for which the browser would already draw its mark.
  */
  span {
    flex-shrink: 100000;
  }

  .before {
    flex-shrink: 10000000000;
  }

  .stays {
    flex-shrink: 1;
    min-inline-size: 0;
  }
</style>
