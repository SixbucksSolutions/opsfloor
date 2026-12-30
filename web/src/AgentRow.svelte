<!--
  One agent, and under it those that it started. All text here comes from agents, so it goes into the page only as `{text}`, which Svelte puts
  there as text.
-->
<script lang="ts">
  import AgentRow from "./AgentRow.svelte";
  import StatusMark from "./StatusMark.svelte";
  import type { Branch } from "./tree.ts";
  import { modelWords, safeLink, statusWords, timeWords } from "./words.ts";

  interface Props {
    readonly branch: Branch;
    readonly depth?: number;
    /** Whether the page has lost its connection, so that all of this may have changed. */
    readonly isOld: boolean;
    /** The day that it is now. */
    readonly today: string;
    /** What a person calls the machine, if there is more than one. */
    readonly siteName: (id: string) => string | undefined;
  }

  const { branch, depth = 0, isOld, today, siteName }: Props = $props();

  const agent = $derived(branch.agent);
  const link = $derived(safeLink(agent.open_url));
  const since = $derived.by(() => {
    if (agent.status === "waiting" && agent.waiting_since !== null) {
      return `Since ${timeWords(agent.waiting_since, today)}`;
    }
    return agent.status === "unknown"
      ? `Last seen ${timeWords(agent.seen_at, today)}`
      : undefined;
  });
  const details = $derived.by(() => {
    const count = agent.commands ?? 0;
    return [
      agent.ticket,
      count > 0 ? `${count} ${count === 1 ? "command" : "commands"}` : null,
      siteName(agent.site),
      agent.title === null ? agent.folder : null,
      branch.lacksParent ? "Started by an agent that is not in the list" : null,
    ].filter((text) => typeof text === "string");
  });
</script>

<!-- eslint-disable-next-line svelte/no-inline-styles -- CSS cannot count how deep it is. It is a number of ours, and no text of an agent. -->
<li style:--depth={Math.min(depth, 8)}>
  <div
    class={["row", agent.status, { nested: depth > 0 }]}
    data-agent={agent.id}
  >
    <div class="state">
      <div class="status">
        <StatusMark status={agent.status} />
        <span class="word">{statusWords(agent, isOld)}</span>
      </div>
      <div class="since">{since}</div>
    </div>
    <div
      class={["title", { missing: agent.title === null }]}
      title={agent.title}
    >
      <bdi>{agent.title ?? "No title"}</bdi>
    </div>
    <div class="details" title={details.join(", ") || undefined}>
      {#each details as text, place (place)}<bdi>{text}</bdi>{/each}
    </div>
    <div
      class={["project", { missing: agent.project === null }]}
      title={agent.project}
    >
      <bdi>{agent.project ?? "Project not known"}</bdi>
    </div>
    <div
      class={["model", { missing: typeof agent.model !== "string" }]}
      title={modelWords(agent)}
    >
      <bdi>{modelWords(agent)}</bdi>
    </div>
    <div class="open">
      {#if link !== undefined}
        <a
          href={link}
          rel="noopener noreferrer"
          target={link.startsWith("https:") ? "_blank" : undefined}
          aria-label="Open {agent.title ?? 'the agent without a title'}"
        >
          Open
        </a>
      {/if}
    </div>
  </div>
  {#if branch.children.length > 0}
    <ul>
      {#each branch.children as child (child.agent.id)}
        <AgentRow branch={child} depth={depth + 1} {isOld} {today} {siteName} />
      {/each}
    </ul>
  {/if}
</li>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  /*
    Every line has a fixed height and is there when it is empty, and a text that is too long is cut. So news about one agent never moves another
    one. The whole text is in the tooltip.
  */
  .row {
    --step: 1.5rem;

    border-block-end: 1px solid var(--line);
    border-inline-start: 0.375rem solid transparent;
    column-gap: 1rem;
    display: grid;
    grid-template:
      "status title project model open" 1.35rem
      "since details project model open" 1.1rem
      / 13.5rem minmax(0, 1fr) 11rem 13rem 3rem;
    padding: 0.375rem 0.75rem;
  }

  .state {
    display: contents;
  }

  .word,
  .since,
  .title > bdi,
  .details,
  .project,
  .model {
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .status {
    align-items: center;
    display: flex;
    gap: 0.625rem;
    grid-area: status;
  }

  .word {
    font-weight: 600;
  }

  .since,
  .details {
    color: var(--quiet);
    font-size: 0.8125rem;
    line-height: 1.1rem;
  }

  .since {
    grid-area: since;
    /* Under the word, and not under the shape. */
    padding-inline-start: 1.625rem;
  }

  .title {
    display: flex;
    font-weight: 600;
    gap: 0.5rem;
    grid-area: title;
    min-inline-size: 0;
  }

  .details {
    grid-area: details;
  }

  .details > bdi + bdi {
    margin-inline-start: 1rem;
  }

  .nested .title {
    padding-inline-start: calc((var(--depth) - 1) * var(--step));
  }

  .nested .title::before {
    block-size: 0.75rem;
    border: solid var(--quiet);
    border-width: 0 0 1.5px 1.5px;
    content: "";
    flex: none;
    inline-size: 0.75rem;
    margin-inline-start: 0.25rem;
  }

  .nested .details {
    padding-inline-start: calc((var(--depth) - 1) * var(--step) + 1.5rem);
  }

  .project {
    grid-area: project;
  }

  .model {
    grid-area: model;
  }

  .open {
    grid-area: open;
  }

  .missing {
    color: var(--quiet);
    font-style: italic;
    font-weight: 400;
  }

  a {
    color: var(--link);
  }

  /* Only this one fills its whole row with a color. */
  .waiting {
    --mark-cut: var(--alarm);
    --quiet: var(--on-alarm);
    --link: var(--on-alarm);

    background: var(--alarm);
    border-inline-start-color: var(--on-alarm);
    color: var(--on-alarm);
  }

  .waiting .word {
    font-weight: 800;
  }

  .working {
    border-inline-start-color: var(--busy);
  }

  .working .status {
    color: var(--busy);
  }

  .idle .status {
    color: var(--quiet);
  }

  .idle .word,
  .ended .word {
    font-weight: 400;
  }

  .ended {
    color: var(--quiet);
  }

  .ended .title {
    font-weight: 400;
  }

  /* Nobody knows what it does, and that MUST NOT look calm. */
  .unknown {
    background: repeating-linear-gradient(
      -45deg,
      var(--hatch) 0 0.5rem,
      transparent 0.5rem 1rem
    );
    border-inline-start: 0.375rem dashed var(--doubt);
  }

  .unknown .status {
    color: var(--doubt);
  }

  .unknown .since {
    color: inherit;
  }

  @media (width < 60rem) {
    .row {
      --step: 0.75rem;

      column-gap: 0.75rem;
      grid-template:
        "state state state" 1.35rem
        "title title title" 1.35rem
        "project model open" 1.35rem
        "details details details" 1.1rem
        / minmax(0, 1fr) minmax(0, 1fr) 3rem;
      row-gap: 0.125rem;
    }

    .state {
      align-items: center;
      display: flex;
      gap: 0.75rem;
      grid-area: state;
      min-inline-size: 0;
    }

    .status {
      flex: none;
    }

    .since,
    .nested .details {
      padding: 0;
    }
  }

  /* Windows takes away every background here, and with it what makes this row stand out. Its own colors for what is chosen stay. */
  @media (forced-colors: active) {
    .row {
      border-inline-start-color: Canvas;
    }

    .waiting {
      --alarm: Highlight;
      --on-alarm: HighlightText;

      forced-color-adjust: none;
    }

    .working,
    .unknown {
      border-inline-start-color: CanvasText;
    }
  }
</style>
