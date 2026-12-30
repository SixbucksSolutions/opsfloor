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

<li>
  <div class={["row", agent.status]} data-agent={agent.id}>
    <div class="status">
      <StatusMark status={agent.status} />
      <div>
        <div class="word">{statusWords(agent, isOld)}</div>
        {#if since !== undefined}<div class="since">{since}</div>{/if}
      </div>
    </div>
    <!-- eslint-disable-next-line svelte/no-inline-styles -- CSS cannot count how deep it is. It is a number of ours, and no text of an agent. -->
    <div class="who" style:--depth={Math.min(depth, 8)}>
      {#if depth > 0}<span class="elbow"></span>{/if}
      <div class="text">
        <div class={["title", { missing: agent.title === null }]}>
          <bdi>{agent.title ?? "No title"}</bdi>
        </div>
        {#if details.length > 0}
          <div class="details">
            {#each details as text, place (place)}<bdi>{text}</bdi>{/each}
          </div>
        {/if}
      </div>
    </div>
    <div class={["project", { missing: agent.project === null }]}>
      <bdi>{agent.project ?? "Project not known"}</bdi>
    </div>
    <div class={["model", { missing: agent.model === null }]}>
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

  /* The columns have fixed widths, and every row has room for two lines. So a change in one row moves nothing in another. */
  .row {
    border-block-end: 1px solid var(--line);
    border-inline-start: 0.375rem solid transparent;
    column-gap: 1rem;
    display: grid;
    grid-template-columns: 13.5rem minmax(0, 1fr) 11rem 13rem 3rem;
    min-block-size: 3.25rem;
    padding: 0.375rem 0.75rem;
  }

  .row > div {
    align-self: center;
    min-inline-size: 0;
    overflow-wrap: anywhere;
  }

  .status {
    align-items: center;
    display: flex;
    gap: 0.625rem;
  }

  .word {
    font-weight: 600;
  }

  .since,
  .details {
    color: var(--quiet);
    font-size: 0.8125rem;
  }

  .since {
    white-space: nowrap;
  }

  .who {
    display: flex;
    gap: 0.5rem;
    padding-inline-start: calc((var(--depth) - 1) * 1.5rem);
  }

  .elbow {
    block-size: 0.75rem;
    border: solid var(--quiet);
    border-width: 0 0 1.5px 1.5px;
    flex: none;
    inline-size: 0.75rem;
    margin-inline-start: 0.25rem;
  }

  .text {
    min-inline-size: 0;
  }

  .title {
    display: -webkit-box;
    font-weight: 600;
    -webkit-box-orient: vertical;
    line-clamp: 4;
    -webkit-line-clamp: 4;
    overflow: hidden;
  }

  .details {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1rem;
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
      column-gap: 0.75rem;
      grid-template:
        "status status open"
        "who who who"
        "project model model" / minmax(0, 1fr) minmax(0, 1fr) 3rem;
      row-gap: 0.25rem;
    }

    .status {
      grid-area: status;
    }

    .status > div {
      column-gap: 0.75rem;
      display: flex;
      flex-wrap: wrap;
    }

    .since {
      align-self: center;
    }

    .who {
      grid-area: who;
      padding-inline-start: calc((var(--depth) - 1) * 0.75rem);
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
  }
</style>
