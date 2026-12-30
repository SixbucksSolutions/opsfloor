<!--
  Which lab made an agent: `<LabLogo lab={agent.lab} />`. Any text will do. It has one color, that of the text around it, and its name is its
  tooltip and what a screen reader says.
-->
<script lang="ts">
  import type { Lab } from "../api/types.ts";
  import { labMark } from "./labs.ts";

  const { lab }: { lab: Lab | null | undefined } = $props();

  const mark = $derived(labMark(lab));
</script>

<svg viewBox="0 0 20 20" role="img">
  <title>{mark.name}</title>
  {#if mark.cut === undefined}
    <path
      d="M5.4 1.75h12.85v12.85l-3.65 3.65H1.75V5.4Z"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
    />
    <text x="10" y="13.25" text-anchor="middle">{mark.letters}</text>
  {:else}
    <path
      d="M5 1h14v14l-4 4H1V5Z{mark.cut}"
      fill="currentColor"
      fill-rule="evenodd"
    />
  {/if}
</svg>

<style>
  svg {
    block-size: 1.25rem;
    flex: none;
    inline-size: 1.25rem;
  }

  /* Windows would give a text its own color with forced colors, and not that of the row. */
  text {
    fill: currentColor;
    font:
      700 9px system-ui,
      sans-serif;
    forced-color-adjust: none;
  }
</style>
