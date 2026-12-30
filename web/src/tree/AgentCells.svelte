<!--
  What a row says about its agent. All text here comes from agents, so it goes into the page only as `{text}`, which Svelte puts there as text.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Agent, Call, Site, SiteId } from "../api/types.ts";
  import LabLogo from "../logos/LabLogo.svelte";
  import SiteLogo from "../logos/SiteLogo.svelte";
  import SpeedMark from "../speed/SpeedMark.svelte";
  import { speedWords } from "../speed/speeds.ts";
  import { cardLink, safeLink, targetOf } from "../words.ts";
  import CutText from "./CutText.svelte";
  import type { Newest } from "./models.ts";
  import type { Piece } from "./pieces.ts";
  import StatusMark from "./StatusMark.svelte";
  import type { Row } from "./tree.ts";
  import {
    commandWords,
    modelWords,
    momentWords,
    statusWords,
  } from "./words.ts";

  interface Props {
    readonly row: Row;
    /** The agent as it is now. */
    readonly agent: Agent;
    /** Its calls, if it needs a person. */
    readonly calls: readonly Call[] | undefined;
    readonly sites: ReadonlyMap<SiteId, Site>;
    /** The newest version of each model that the page knows of. */
    readonly newestModels: Newest;
    readonly isOld: boolean;
    readonly today: string;
    /** What folds the branch, and what a folded one says. */
    readonly fold: Snippet;
    readonly folded: Snippet;
  }

  const {
    row,
    agent,
    calls,
    sites,
    newestModels,
    isOld,
    today,
    fold,
    folded,
  }: Props = $props();

  const uid = $props.id();

  /** The row has its pieces from when it got its place, and its text can be newer. */
  const piecesFor = (
    now: string,
    then: string | null | undefined,
    pieces: readonly Piece[],
  ): readonly Piece[] =>
    now === then ? pieces : [{ text: now, stays: false }];
  // An empty title is as good as none.
  const title = $derived(agent.title?.trim() === "" ? null : agent.title);
  const link = $derived(safeLink(agent.open_url));
  const card = $derived(agent.ticket);
  const cardUrl = $derived(cardLink(card?.url ?? null));
  const since = $derived.by(() => {
    if (agent.status === "waiting" && agent.waiting_since !== null) {
      return momentWords("Since", agent.waiting_since, today);
    }
    // Its card calls, whatever it does itself. The first call is the oldest one that the page knows.
    const [call] = calls ?? [];
    if (call !== undefined) {
      const needs = isOld ? "Needed you" : "Needs you";
      return momentWords(`${needs} since`, call.began_at, today, needs);
    }
    return agent.status === "unknown"
      ? momentWords("Last seen", agent.seen_at, today)
      : undefined;
  });
  // One under another agent has nearly always the same project, and then only the first of them says it.
  const project = $derived(
    row.above?.project === agent.project
      ? undefined
      : (agent.project ?? "Project not known"),
  );
  const model = $derived(modelWords(agent, newestModels));
  const commands = $derived(commandWords(agent.commands, isOld));
  const facts = $derived(
    [
      // The machine matters only when there is more than one. Its mark says the name too.
      sites.size > 1 ? (sites.get(agent.site)?.name ?? agent.site) : undefined,
      row.branch.lacksParent ? "Its starter is not in the list" : undefined,
      title === null ? agent.folder : undefined,
    ].filter((text) => typeof text === "string"),
  );
</script>

<div class="marks" role="gridcell">
  <LabLogo lab={agent.lab} />
  <SiteLogo site={sites.get(agent.site)} />
</div>
<div class="state" role="gridcell">
  <div class="status">
    <StatusMark status={calls === undefined ? agent.status : "waiting"} />
    <span class="word">{statusWords(agent, isOld)}</span>
  </div>
  <div
    class="details"
    title={[since, commands].filter(Boolean).join(", ") || undefined}
  >
    {@render folded()}
    {#if since !== undefined}
      <span class="since">{since}</span>
    {/if}
    {#if commands !== undefined}
      <span class="commands">{commands}</span>
    {/if}
  </div>
</div>
<div class="what" role="rowheader">
  {@render fold()}
  <div class="lines">
    <div class="line">
      <div class={["title", { missing: title === null }]} {title}>
        {#if title === null}
          No title
        {:else}
          <CutText
            pieces={piecesFor(title, row.branch.agent.title, row.branch.title)}
          />
        {/if}
      </div>
    </div>
    <div class="work">
      {#if card !== null}
        {#if cardUrl === undefined}
          <bdi class="number" title={card.title}>{card.number}</bdi>
        {:else}
          <a
            class="number"
            href={cardUrl}
            rel="noopener noreferrer"
            target={targetOf(cardUrl)}
            title={card.title}
          >
            <bdi>{card.number}</bdi>
          </a>
        {/if}
        <div class="card" title={card.title}>
          <CutText
            pieces={piecesFor(
              card.title,
              row.branch.agent.ticket?.title,
              row.branch.cardTitle,
            )}
          />
        </div>
      {/if}
      {#if agent.kind === "subagent"}
        <span class="kind">Subagent</span>
      {/if}
      {#if project !== undefined}
        <bdi
          class={["project", { missing: agent.project === null }]}
          title={project}
        >
          {project}
        </bdi>
      {/if}
      {#each facts as text, place (place)}
        <bdi class="fact" title={text}>{text}</bdi>
      {/each}
    </div>
  </div>
</div>
<!-- A screen reader would take the tooltip for the description, and say effort and speed twice. So the description is one of its own, or empty. -->
<div
  class="runs"
  role="gridcell"
  title={model.whole}
  aria-describedby="{uid}-own"
>
  <!-- Its room is there without a mark too, so that every name begins at the same place. -->
  <div class="speed"><SpeedMark speed={agent.speed} /></div>
  <div class={["model", model.form]}>
    <bdi>{model.said}</bdi>
    <!-- Without a word it would look like standard speed. -->
    {#if agent.speed === null}
      <span class="no-speed">{speedWords(null)}</span>
      <span class="no-speed-short" aria-hidden="true">Speed ?</span>
    {/if}
  </div>
  <span id="{uid}-own" hidden>{model.own}</span>
</div>
<div class="open" role="gridcell">
  {#if link !== undefined}
    <a
      href={link}
      rel="noopener noreferrer"
      target={targetOf(link)}
      aria-label="Open {title ?? 'the agent without a title'}"
    >
      Open
    </a>
  {/if}
</div>

<style>
  /*
    Every line has a fixed height and is there when it is empty, and a text that is too long is cut. So news about one agent never moves another
    one. The whole text is in the tooltip.
  */
  .marks,
  .state,
  .what,
  .runs,
  .open {
    min-inline-size: 0;
    padding-block: 0.3125rem;
  }

  .status,
  .line,
  .speed,
  .open {
    block-size: 1.35rem;
    line-height: 1.35rem;
  }

  .details,
  .work {
    block-size: 1.2rem;
    color: var(--quiet);
    font-size: 0.8125rem;
    line-height: 1.2rem;
  }

  .word,
  .since,
  .commands,
  .project,
  .fact,
  .number {
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .marks {
    align-items: center;
    block-size: 1.35rem;
    display: flex;
    gap: 0.5rem;
    grid-area: marks;
  }

  .state {
    grid-area: state;
  }

  .status {
    align-items: center;
    display: flex;
    gap: 0.5rem;
  }

  .status {
    color: var(--status);
  }

  .word {
    font-weight: var(--word-weight);
  }

  .details {
    display: flex;
    /*
      What a folded branch says matters most, and then since when somebody waits. What has no room beside it goes to a second line, which nobody
      sees, and the tooltip has it.
    */
    flex-wrap: wrap;
    gap: 0 0.75rem;
    min-inline-size: 0;
    overflow: hidden;
    /* Under the word, and not under the shape. */
    padding-inline-start: 1.5rem;
  }

  .what {
    display: flex;
    grid-area: what;
    padding-inline-start: calc((var(--depth) - 1) * var(--step));
    position: relative;
  }

  /* A line for each branch that it stands in, so that the eye finds the way up. */
  .what::before {
    background: repeating-linear-gradient(
      to right,
      transparent 0 0.6875rem,
      var(--guide) 0.6875rem 0.75rem,
      transparent 0.75rem var(--step)
    );
    content: "";
    inline-size: calc((var(--depth) - 1) * var(--step));
    inset-block: 0;
    inset-inline-start: 0;
    pointer-events: none;
    position: absolute;
  }

  .lines {
    flex: 1;
    min-inline-size: 0;
  }

  .line,
  .work {
    align-items: baseline;
    display: flex;
    gap: 0.625rem;
    min-inline-size: 0;
    overflow: hidden;
  }

  .title {
    font-weight: var(--title-weight);
    min-inline-size: 0;
  }

  .number {
    flex: none;
    max-inline-size: 8rem;
  }

  /* What it works on. It is not as quiet as the rest of its line. */
  .number,
  .card {
    color: var(--says);
    min-inline-size: 0;
  }

  .kind {
    flex: none;
  }

  /* They give way before the card's title does. */
  .project,
  .fact {
    flex-shrink: 100000;
  }

  .runs {
    display: flex;
    gap: 0.375rem;
    grid-area: runs;
  }

  .speed {
    align-items: center;
    display: flex;
    flex: none;
    inline-size: 1rem;
  }

  /* It has both lines of the row, so that a long name goes on in the second one. */
  .model {
    -webkit-box-orient: vertical;
    display: -webkit-box;
    flex: 1;
    /* On the same line as the title, which has a little more room above it. */
    inset-block-start: 0.05rem;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.25rem;
    max-block-size: 2.5rem;
    min-inline-size: 0;
    overflow: hidden;
    overflow-wrap: anywhere;
    position: relative;
  }

  .no-speed,
  .no-speed-short {
    color: var(--quiet);
    font-size: 0.8125rem;
    font-style: normal;
    white-space: nowrap;
  }

  /* A lab's own name can be long. */
  .lab > bdi {
    font-size: 0.8125rem;
  }

  .no-speed-short {
    display: none;
  }

  /* Under a short name. */
  .short > .no-speed {
    display: block;
  }

  /* A lab's own name can need both lines, and then only the short words have room behind it. */
  .lab > .no-speed {
    clip-path: inset(50%);
    position: absolute;
  }

  .lab > .no-speed-short {
    display: inline;
  }

  .open {
    grid-area: open;
  }

  .missing {
    color: var(--quiet);
    font-style: italic;
    font-weight: 400;
  }

  a,
  a.number {
    color: var(--link);
  }

  /* The line cuts off what is outside of it, and the frame of a chosen link with it. */
  a:focus-visible {
    outline: 2px solid var(--link);
    outline-offset: -2px;
  }

  /* The title has the whole width up to "Open", and the model stands under both, so that the card's title has room. */
  @container (width < 68rem) {
    .runs {
      align-self: end;
    }

    .speed,
    .model {
      block-size: 1.2rem;
      line-height: 1.2rem;
    }

    /* One line, so what has no room in it is cut, and the tooltip has it. */
    .model {
      color: var(--quiet);
      display: flex;
      font-size: 0.8125rem;
      gap: 0.375rem;
      inset-block-start: 0;
      white-space: nowrap;
    }

    .model > bdi {
      min-inline-size: 0;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .no-speed,
    .no-speed-short {
      flex: none;
    }
  }

  /* Here the words have no room beside a name. Only the eye gets the short ones. */
  @container (32rem <= width < 68rem) {
    .no-speed {
      clip-path: inset(50%);
      position: absolute;
    }

    .no-speed-short {
      display: inline;
    }
  }

  @container (53rem <= width < 68rem) {
    .what {
      grid-column-end: runs-end;
    }

    .runs {
      grid-column-end: open-end;
      inline-size: 11.5rem;
      justify-self: end;
    }

    /* What the model takes of it, beside what it has under "Open". */
    .work {
      margin-inline-end: 8.5rem;
    }
  }

  @container (width < 53rem) {
    .marks,
    .state,
    .open {
      padding-block: 0.3125rem 0;
    }

    .state {
      align-items: center;
      display: flex;
      gap: 0 0.75rem;
    }

    .status {
      flex: none;
    }

    .details {
      padding: 0;
    }

    .what {
      padding-block: 0 0.3125rem;
    }

    .runs {
      align-self: start;
      max-inline-size: 11.5rem;
      padding-block: 0.3125rem 0;
    }

    .speed,
    .model {
      block-size: 1.35rem;
      line-height: 1.35rem;
    }
  }

  @container (width < 32rem) {
    .what {
      padding-block: 0;
    }

    .runs {
      max-inline-size: none;
      padding-block: 0 0.3125rem;
    }

    .speed,
    .model {
      block-size: 1.2rem;
      line-height: 1.2rem;
    }
  }
</style>
