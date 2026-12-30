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
      class={{ stays, before: place < last, long: text.length > 3 }}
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
    flex: 0 1 auto;
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  /* It gives way first, down to the mark that says that something is missing. */
  .before {
    flex-shrink: 1000000;
  }

  .before.long {
    min-inline-size: 1.25em;
  }

  .stays {
    flex: none;
  }
</style>
