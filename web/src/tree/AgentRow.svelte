<!--
  One line of the tree: where it stands, whether it is folded, and its color. What it says is in `AgentCells.svelte`. So when that cannot be drawn,
  the line is still there, in its color, with its branch.
-->
<script lang="ts">
  import type {
    Agent,
    AgentId,
    Call,
    Site,
    SiteId,
    Status,
  } from "../api/types.ts";
  import AgentCells from "./AgentCells.svelte";
  import type { Newest } from "./models.ts";
  import type { Row } from "./tree.ts";
  import Unshown from "./Unshown.svelte";
  import { type Shares, unroll } from "./unroll.ts";
  import { foldedWords } from "./words.ts";

  interface Props {
    readonly row: Row;
    /** Every agent as it is now, and not as it was when it got its place. */
    readonly agents: ReadonlyMap<AgentId, Agent>;
    /** Every agent that needs a person, as `callersOf` gives them. */
    readonly callers: ReadonlyMap<AgentId, readonly Call[]>;
    readonly sites: ReadonlyMap<SiteId, Site>;
    /** The newest version of each model that the page knows of. */
    readonly newestModels: Newest;
    /** Whether the page has lost its connection, so that all of this may have changed. */
    readonly isOld: boolean;
    /** The day that it is now. */
    readonly today: string;
    /** Whether the keyboard comes to this line first when it comes to the tree. */
    readonly isFirstStop: boolean;
    /** The rows that a person opens or closes at this moment, as `unroll` wants them. */
    readonly sharesNow: () => Shares;
    /** Folds the branch, or opens it. */
    readonly onfold: () => void;
    readonly onkeydown: (event: KeyboardEvent) => void;
  }

  const {
    row,
    agents,
    callers,
    sites,
    newestModels,
    isOld,
    today,
    isFirstStop,
    sharesNow,
    onfold,
    onkeydown,
  }: Props = $props();

  // One that has left keeps its place for a moment while somebody points at the tree (`stillness.svelte.ts`). It MUST NOT look as if it still ran.
  const agent = $derived<Agent>(
    agents.get(row.branch.agent.id) ?? { ...row.branch.agent, status: "ended" },
  );
  const calls = $derived(callers.get(agent.id));
  const hiddenWith = (status: Status): number =>
    row.hidden.filter((id) => agents.get(id)?.status === status).length;
  const hidden = $derived({
    all: row.hidden.length,
    calling: row.hidden.filter((id) => callers.has(id)).length,
    unknown: hiddenWith("unknown"),
    working: hiddenWith("working"),
  });

  /** Whether there is something to fold or to open. Somebody can be in there who has no row yet. */
  const isBranch = $derived(row.branch.children.length > 0 || row.isFolded);

  /** For the console of the browser, since a boundary keeps the mistake to itself. */
  function note(mistake: unknown): void {
    reportError(mistake);
  }

  /** A click on what folds a branch leaves the keyboard on its line, and not on something that may go away with the click. */
  function keepFocus(event: MouseEvent): void {
    event.preventDefault();
  }
</script>

{#snippet fold()}
  {#if isBranch}
    <!-- A screen reader has it from the line itself, which says whether it is open, and the keyboard folds it with the arrows. -->
    <button
      class="fold"
      type="button"
      tabindex="-1"
      aria-hidden="true"
      title={row.isFolded ? "Unfold" : "Fold"}
      onmousedown={keepFocus}
      onclick={onfold}
    >
      <svg
        class={{ closed: row.isFolded }}
        viewBox="0 0 16 16"
        width="16"
        height="16"
      >
        <path
          d="M2.5 5.5 8 11l5.5-5.5"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
        />
      </svg>
    </button>
  {:else}
    <span class="no-fold"></span>
  {/if}
{/snippet}

{#snippet folded()}
  {#if row.isFolded}
    <button
      class="folded"
      type="button"
      tabindex="-1"
      title="Unfold"
      onmousedown={keepFocus}
      onclick={onfold}
    >
      {foldedWords(hidden, isOld)}
    </button>
  {/if}
{/snippet}

<!-- eslint-disable svelte/no-inline-styles -- CSS cannot count how deep it is. It is a number of ours, and no text of an agent. -->
<div
  style:--depth={Math.min(row.level, 9)}
  class={[
    "row",
    agent.status,
    {
      hides: hidden.unknown > 0,
      high: row.isHigh,
      needs: calls !== undefined || hidden.calling > 0,
    },
  ]}
  role="row"
  tabindex={isFirstStop ? 0 : -1}
  aria-level={row.level}
  aria-posinset={row.place}
  aria-setsize={row.beside}
  aria-expanded={isBranch ? !row.isFolded : undefined}
  data-agent={row.branch.agent.id}
  {onkeydown}
  transition:unroll={() => sharesNow().get(row.branch.agent.id)}
>
  <!-- eslint-enable svelte/no-inline-styles -->
  <svelte:boundary onerror={note}>
    <AgentCells
      {row}
      {agent}
      {calls}
      {sites}
      {newestModels}
      {isOld}
      {today}
      {fold}
      {folded}
    />
    <!-- eslint-disable-next-line @typescript-eslint/no-unused-vars -- Svelte gives the mistake first. It is in the console, and may hold a text of a chat. -->
    {#snippet failed(_mistake, onagain)}
      <Unshown
        {agent}
        needsYou={calls !== undefined}
        {fold}
        {folded}
        {onagain}
      />
    {/snippet}
  </svelte:boundary>
</div>

<style>
  .row {
    --guide: var(--line);
    --says: var(--text);
    --status: var(--quiet);
    --step: 1.5rem;
    --title-weight: 400;
    --word-weight: 400;

    border-block-end: 1px solid var(--line);
    border-inline-start: 0.375rem solid transparent;
    column-gap: 1rem;
    display: grid;
    grid-template:
      "marks state what runs open" auto / auto 14rem minmax(0, 1fr)
      7.5rem 2.75rem;
    padding-inline: 0.625rem 0.75rem;
  }

  .row:focus-visible {
    outline: 3px solid var(--link);
    outline-offset: -3px;
  }

  .fold,
  .no-fold {
    flex: none;
    inline-size: 1.5rem;
  }

  button {
    background: none;
    border: 0;
    color: inherit;
    cursor: pointer;
    font: inherit;
    padding: 0;
  }

  /* As high as its line, so that nobody has to aim. */
  .fold {
    align-items: center;
    align-self: stretch;
    block-size: 1.35rem;
    display: flex;
    justify-content: center;
    position: relative;
  }

  .fold::after {
    block-size: 2.9rem;
    content: "";
    inset-block-start: -0.3125rem;
    inset-inline: 0;
    position: absolute;
  }

  .closed {
    rotate: -90deg;
  }

  /* With its rows, whose time and pace are in `unroll.ts`. */
  @media (prefers-reduced-motion: no-preference) {
    .fold svg {
      transition: rotate 250ms cubic-bezier(0.33, 1, 0.68, 1);
    }
  }

  .folded {
    border: 1px solid currentcolor;
    border-radius: 0.625rem;
    font-size: 0.8125rem;
    line-height: 1rem;
    min-inline-size: 0;
    overflow: hidden;
    padding-inline: 0.5rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button:hover {
    color: var(--link);
  }

  /* Who works is what a person looks for, so all of it is stronger than what is idle, and its edge is a line that the eye can follow. */
  .working {
    --status: var(--busy);
    --title-weight: 600;
    --word-weight: 600;

    border-inline-start-color: var(--busy);
  }

  .ended {
    --says: var(--quiet);

    color: var(--quiet);
  }

  /* Nobody knows what it does, and that MUST NOT look calm. */
  .unknown {
    --status: var(--doubt);
    --word-weight: 600;

    background: repeating-linear-gradient(
      -45deg,
      var(--hatch) 0 0.5rem,
      transparent 0.5rem 1rem
    );
    border-inline-start: 0.375rem dashed var(--doubt);
  }

  /* It hides one of those, and MUST NOT look calm either. */
  .hides {
    border-inline-start: 0.375rem dashed var(--doubt);
  }

  .hides .folded {
    color: var(--doubt);
  }

  /*
    It needs a person: it waits, its card calls, or one in its folded branch does. Only this one fills its whole row with a color, whatever else is
    true of it.
  */
  .needs {
    --busy: var(--on-call);
    --doubt: var(--on-call);
    --guide: color-mix(in srgb, var(--on-call) 35%, transparent);
    --link: var(--on-call);
    --mark-cut: var(--call);
    --quiet: var(--on-call);
    --says: var(--on-call);
    --status: var(--on-call);
    --title-weight: 600;
    --word-weight: 800;

    background: var(--call);
    border-inline-start: 0.375rem solid var(--on-call);
    color: var(--on-call);
  }

  .needs .folded {
    color: inherit;
    font-weight: 800;
  }

  /* It begins under the shape of the status, and not under its word, so that it has room with wide letters too. */
  .high :global(.details) {
    padding-inline-start: 0;
  }

  /*
    With room for what a folded branch says beside since when it waits, or for a moment of another day, which has its date. `AgentCells.svelte` has the
    same widths, since CSS cannot share them.
  */
  @container (width >= 68rem) {
    .row {
      grid-template-columns: auto 17.5rem minmax(0, 1fr) 13rem 2.75rem;
    }
  }

  @container (width < 53rem) {
    .row {
      --step: 0.75rem;

      column-gap: 0.75rem;
      grid-template:
        "marks state runs open" auto
        "what what what what" auto
        / auto minmax(0, 1fr) auto 2.75rem;
    }

    /* What a folded branch says has a line of its own here, so that nothing beside it can take its room. */
    .high :global(.state) {
      flex-wrap: wrap;
    }

    .high :global(.details) {
      flex-basis: 100%;
    }
  }

  @container (width < 32rem) {
    .row {
      grid-template:
        "marks state open" auto
        "what what what" auto
        "runs runs runs" auto
        / auto minmax(0, 1fr) 2.75rem;
    }

    /* "Open" is only as high as the line above. */
    .high :global(.state) {
      margin-inline-end: -3.5rem;
    }

    .high :global(.status) {
      margin-inline-end: 3.5rem;
    }
  }

  /* Windows takes away every background here, and with it what makes this row stand out. Its own colors for what is chosen stay. */
  @media (forced-colors: active) {
    .row {
      border-inline-start-color: Canvas;
    }

    .working,
    .unknown,
    .hides {
      border-inline-start-color: CanvasText;
    }

    .needs {
      --call: Highlight;
      --on-call: HighlightText;

      border-inline-start-color: var(--on-call);
      forced-color-adjust: none;
    }
  }
</style>
