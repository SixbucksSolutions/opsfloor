<!--
  Whether an agent runs faster than usual: `<SpeedMark speed={agent.speed} />`. One bolt is Fast, and two are Ultrafast. It has one color, that of
  the text around it, and its name is its tooltip and what a screen reader says. Standard speed has no mark, and neither has one that nobody knows:
  whoever uses this MUST say the latter in words, or the two look the same.

  The bolts are drawn for OpsFloor, on whole and half pixels of 16, and are nobody's icon: NOTICE.md says why.
-->
<script lang="ts">
  import type { Speed } from "../api/types.ts";
  import { speedWords } from "./speeds.ts";

  const { speed }: { speed: Speed | null } = $props();
</script>

{#if speed === "fast" || speed === "ultrafast"}
  <svg viewBox="0 0 16 16" role="img" data-speed={speed}>
    <title>{speedWords(speed)}</title>
    <path
      d={speed === "fast"
        ? "M8.5 1 3 9h4l-1 6 7-9H8.5L10 1Z"
        : "M4 1 0.5 9H3l-1 6 5.5-9H5l1.5-5ZM12 1 8.5 9H11l-1 6 5.5-9H13l1.5-5Z"}
      fill="currentColor"
    />
  </svg>
{/if}

<style>
  svg {
    block-size: 1rem;
    display: block;
    flex: none;
    inline-size: 1rem;
  }
</style>
