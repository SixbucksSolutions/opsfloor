<!--
  Where an agent runs: `<SiteLogo site={sites.get(agent.site)} />`, with the page's machines. A machine that is not there will do too. It has one
  color, that of the text around it, and its name is its tooltip and what a screen reader says.
-->
<script lang="ts">
  import type { Site } from "../api/types.ts";
  import { siteMark } from "./sites.ts";

  const { site }: { site: Pick<Site, "kind" | "name"> | null | undefined } =
    $props();

  const mark = $derived(siteMark(site));
</script>

<svg viewBox="0 0 20 20" role="img">
  <title>{mark.name}</title>
  {#if mark.kind === "laptop"}
    <path
      d="M3.75 4.25h12.5v8.5H3.75Z"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
    />
    <path d="M0.5 14.5h19l-1.5 2.5H2Z" fill="currentColor" />
  {:else if mark.kind === "aws"}
    <!-- A cloud, with the first letter cut out of it. -->
    <path
      d="M5 17a4.5 4.5 0 0 1-.9-8.9 6 6 0 0 1 11.6-.6A4.8 4.8 0 0 1 15 17ZM9 6.5h2l3 8.5h-2.1l-.55-1.8h-2.7L8.1 15H6ZM10 8.7l-.85 2.9h1.7Z"
      fill="currentColor"
      fill-rule="evenodd"
    />
  {:else if mark.kind === "other"}
    <!-- Two machines in a rack, each with its lamp and its slot. -->
    <path
      d="M2 3h16v6H2ZM4 5v2h2V5ZM9 5.25v1.5h7v-1.5ZM2 11h16v6H2ZM4 13v2h2v-2ZM9 13.25v1.5h7v-1.5Z"
      fill="currentColor"
      fill-rule="evenodd"
    />
  {:else}
    <path
      d="M2.75 2.75h14.5v14.5H2.75Z"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-dasharray="2.9 1.93"
    />
    <path
      d="M7.7 7.9a2.3 2.3 0 1 1 3.3 2.1c-.7.35-1 .8-1 1.6"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
    />
    <path d="M9.1 12.7h1.8v1.8H9.1Z" fill="currentColor" />
  {/if}
</svg>

<style>
  svg {
    block-size: 1.25rem;
    flex: none;
    inline-size: 1.25rem;
  }
</style>
