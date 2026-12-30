<!--
  One call: for what, who calls, on which card, since when, and the link that goes there. All text here comes from agents and cards, so it goes into
  the page only as `{text}`, which Svelte puts there as text.
-->
<script lang="ts">
  import type { Agent, AgentId, Call, Site, SiteId } from "../api/types.ts";
  import { cardLink, safeLink, targetOf, timeWords } from "../words.ts";
  import type { Presence } from "./places.ts";
  import { callerOf, placeOf, whatOf } from "./words.ts";

  interface Props {
    readonly call: Call;
    /** Whether it still calls, as far as OpsFloor can see. */
    readonly presence: Presence;
    readonly agents: ReadonlyMap<AgentId, Agent>;
    readonly sites: ReadonlyMap<SiteId, Site>;
    /** Whether the page has lost its connection, so that this may be over. */
    readonly isOld: boolean;
    /** The day that it is now. */
    readonly today: string;
  }

  const { call, presence, agents, sites, isOld, today }: Props = $props();

  const caller = $derived(callerOf(call, agents));
  const what = $derived(whatOf(call, isOld));
  /** Where a click goes. It is one link whatever it opens, so that no news takes it away between the press of a button and its release. */
  const way = $derived.by(() => {
    if (presence === "over") {
      return undefined;
    }
    const answer = safeLink(call.answer_url);
    if (answer !== undefined) {
      return { to: answer, word: "Answer", whom: caller.name };
    }
    const board = cardLink(call.card?.url ?? null);
    return board === undefined
      ? undefined
      : { to: board, word: "Open card", whom: call.card?.number };
  });

  /** Where to look for an agent that no click goes to, such as one of `claude -p`. */
  const place = $derived.by(() => {
    const agent = call.agent === null ? undefined : agents.get(call.agent);
    return way !== undefined || call.card !== null || agent === undefined
      ? undefined
      : placeOf(agent, sites);
  });

  /** The news that could not be drawn, and what draws the entry again. */
  let failure:
    | {
        readonly call: Call;
        readonly presence: Presence;
        readonly again: () => void;
      }
    | undefined;
  /** For the console of the browser, since a boundary keeps the mistake to itself. */
  function note(mistake: unknown, again: () => void): void {
    failure = { call, presence, again };
    reportError(mistake);
  }
  // Once there is other news about it.
  $effect(() => {
    const now = { call, presence };
    if (
      failure !== undefined &&
      (failure.call !== now.call || failure.presence !== now.presence)
    ) {
      const { again } = failure;
      failure = undefined;
      again();
    }
  });
</script>

<!-- The entry itself is outside of the boundary. So it keeps its place and its height when nothing in it can be drawn. -->
<li
  class={presence}
  data-call={presence === "here" ? call.id : undefined}
  data-gone={presence === "here" ? undefined : call.id}
>
  <svelte:boundary onerror={note}>
    <div class="what" title={what}><bdi>{what}</bdi></div>
    <div class={["who", { missing: !caller.isKnown }]} title={caller.name}>
      <bdi>{caller.name}</bdi>
    </div>
    <div class="card" title={call.card?.title ?? place}>
      {#if place !== undefined}
        <bdi>{place}</bdi>
      {:else if call.card !== null}
        <bdi>{call.card.number}</bdi> on
        <bdi>{call.card.board.name}</bdi>{#if what !== call.card.title}, <bdi>
            {call.card.title}
          </bdi>{/if}
      {/if}
    </div>
    <div class="end">
      <span class="since">
        {#if presence === "over"}
          No longer needs you
        {:else if presence === "unseen"}
          May still need you
        {:else}
          Since {timeWords(call.began_at, today)}
        {/if}
      </span>
      {#if way !== undefined}
        <a
          href={way.to}
          rel="noopener noreferrer"
          target={targetOf(way.to)}
          aria-label="{way.word} {way.whom}: {what}"
        >
          {way.word}
        </a>
      {:else if presence !== "over"}
        <span class="closed">Cannot be opened here</span>
      {/if}
    </div>

    {#snippet failed()}
      <div class="what">This call cannot be shown</div>
      <div class="who">
        {#if presence === "over"}
          No longer needs you
        {:else if presence === "unseen"}
          May still need you
        {:else}
          Somebody needs you
        {/if}
      </div>
      <div class="card">Reload the page to see who it is.</div>
    {/snippet}
  </svelte:boundary>
</li>

<style>
  /* Every line has a fixed height and is there when it is empty. So news about one call moves no other one. */
  li {
    border-block-end: 1px solid var(--line);
    border-inline-start: 0.5rem solid var(--call);
    display: grid;
    grid-template-rows: 3rem 1.35rem 1.35rem 2.5rem;
    padding: 0.625rem 0.75rem;
    row-gap: 0.125rem;
  }

  .what {
    /* A short one stands beside who says it, and leaves its empty line above. */
    align-self: end;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    font-size: 1.125rem;
    font-weight: 700;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.5rem;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .who,
  .card,
  .since {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .closed {
    flex: none;
  }

  .who {
    font-weight: 600;
  }

  .card,
  .since,
  .closed,
  .missing {
    color: var(--quiet);
  }

  .missing {
    font-style: italic;
  }

  .end {
    align-items: center;
    display: flex;
    gap: 1rem;
    justify-content: space-between;
  }

  a {
    background: var(--call);
    border: 2px solid var(--call);
    border-radius: 0.25rem;
    box-sizing: border-box;
    color: var(--on-call);
    flex: none;
    font-weight: 700;
    line-height: 1.5rem;
    min-inline-size: 7rem;
    padding: 0.25rem 0.75rem;
    text-align: center;
    text-decoration: none;
  }

  a:hover {
    border-color: var(--on-call);
    text-decoration: underline;
  }

  a:focus-visible {
    outline: 3px solid var(--text);
    outline-offset: 2px;
  }

  /* It holds its place, and does not call. */
  .over,
  .unseen {
    border-inline-start-color: var(--line);
  }

  .over > div,
  .unseen > div {
    color: var(--quiet);
  }

  .over .what {
    font-weight: 400;
    text-decoration: line-through;
  }

  /* It is no call that OpsFloor knows of, so it has no yellow. */
  .unseen a {
    background: var(--ground);
    border-color: var(--quiet);
    color: var(--text);
  }

  @media (forced-colors: active) {
    a {
      border-color: LinkText;
    }

    li {
      border-inline-start-color: Highlight;
    }

    .over,
    .unseen {
      border-inline-start-color: Canvas;
    }
  }
</style>
