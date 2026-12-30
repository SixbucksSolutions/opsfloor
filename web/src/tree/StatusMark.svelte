<!--
  The shape that goes with a status. Each one has a form of its own, so that nobody needs the color to tell them apart. The word for it stands
  beside it, so a screen reader passes over this.
-->
<script lang="ts">
  import type { Status } from "../api/types.ts";

  const { status }: { status: Status } = $props();
</script>

<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
  {#if status === "waiting"}
    <path d="M8 0.5 15.8 15H0.2Z" fill="currentColor" />
    <path d="M7 5h2v5H7zM7 11.5h2v2H7z" fill="var(--mark-cut)" />
  {:else if status === "working"}
    <path d="M3 1.5 14 8 3 14.5Z" fill="currentColor" />
  {:else if status === "idle"}
    <circle
      cx="8"
      cy="8"
      r="5"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
    />
  {:else if status === "ended"}
    <path d="M3 7h10v2H3z" fill="currentColor" />
  {:else}
    <circle
      cx="8"
      cy="8"
      r="6.75"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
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

<style>
  svg {
    flex: none;
  }
</style>
