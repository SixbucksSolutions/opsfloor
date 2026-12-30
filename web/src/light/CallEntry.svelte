<!--
  One call: for what, who calls, on which card, since when, and the link that goes there.
-->
<script lang="ts">
  import type { Agent, AgentId, Call } from "../api/types.ts";
  import { cardLink, safeLink, targetOf, timeWords } from "../words.ts";
  import { callerOf, whatOf } from "./words.ts";

  interface Props {
    readonly call: Call;
    readonly agents: ReadonlyMap<AgentId, Agent>;
    /** Whether the page has lost its connection, so that this may be over. */
    readonly isOld: boolean;
    /** The day that it is now. */
    readonly today: string;
  }

  const { call, agents, isOld, today }: Props = $props();

  const caller = $derived(callerOf(call, agents));
  const answer = $derived(safeLink(call.answer_url));
  const card = $derived(cardLink(call.card?.url ?? null));
  const what = $derived(whatOf(call, isOld));
</script>

<li data-call={call.id}>
  <div class="what" title={what}><bdi>{what}</bdi></div>
  <div class={["who", { missing: !caller.isKnown }]} title={caller.name}>
    <bdi>{caller.name}</bdi>
  </div>
  <div class="card">
    {#if call.card !== null}
      <span title={call.card.title}>
        <bdi>{call.card.number}</bdi> on
        <bdi>{call.card.board.name}</bdi>, <bdi>{call.card.title}</bdi>
      </span>
    {/if}
  </div>
  <div class="end">
    <span>Since {timeWords(call.began_at, today)}</span>
    {#if answer !== undefined}
      <a
        href={answer}
        rel="noopener noreferrer"
        target={targetOf(answer)}
        aria-label="Answer {caller.name}: {what}"
      >
        Answer
      </a>
    {:else if card !== undefined}
      <a
        href={card}
        rel="noopener noreferrer"
        target={targetOf(card)}
        aria-label="Open card {call.card?.number}: {what}"
      >
        Open card
      </a>
    {/if}
  </div>
</li>

<style>
  /* As in the tree, every line has a fixed height and is there when it is empty. So news about one call moves no other one. */
  li {
    border-block-start: 1px solid var(--line);
    display: grid;
    grid-template-rows: 2.7rem 1.35rem 1.35rem 1.35rem;
    padding: 0.5rem 0.75rem;
  }

  .what {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    font-weight: 600;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .who,
  .card {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card,
  .end > span,
  .missing {
    color: var(--quiet);
  }

  .missing {
    font-style: italic;
  }

  .end {
    display: flex;
    gap: 1rem;
    justify-content: space-between;
  }

  a {
    color: var(--link);
    font-weight: 600;
  }
</style>
