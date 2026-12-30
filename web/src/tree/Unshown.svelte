<!--
  What stands in a row that cannot be drawn. It tries again as soon as there is news about that agent.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Agent } from "../api/types.ts";

  interface Props {
    readonly agent: Agent;
    readonly needsYou: boolean;
    readonly fold: Snippet;
    readonly folded: Snippet;
    /** Draws the row once more. */
    readonly onagain: () => void;
  }

  const { agent, needsYou, fold, folded, onagain }: Props = $props();

  let failed: Agent | undefined;
  $effect(() => {
    if (failed !== undefined && failed !== agent) {
      onagain();
    }
    failed = agent;
  });
</script>

<div role="rowheader">
  {@render fold()}
  <div>
    <strong>
      This agent cannot be shown{needsYou ? ", and needs you" : ""}
    </strong>
    <p>Reload the page. OpsFloor may have been updated while it was open.</p>
  </div>
  {@render folded()}
</div>

<style>
  [role] {
    align-items: start;
    display: flex;
    gap: 0.5rem;
    grid-column: 1 / -1;
    /* As a notice looks, so that it is not calm. */
    outline: 2px dashed var(--doubt);
    outline-offset: -3px;
    min-inline-size: 0;
    overflow: hidden;
    padding-block: 0.375rem;
    white-space: nowrap;
  }

  [role] > div {
    min-inline-size: 0;
  }

  strong {
    color: var(--doubt);
  }

  strong,
  p {
    display: block;
    line-height: 1.35rem;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  p {
    font-size: 0.8125rem;
    line-height: 1.1rem;
  }
</style>
