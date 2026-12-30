# 0011: Every language has a language server, and agents use it

**Status: Accepted.** Terry asked for it on 2026-12-29: "must use LSP where they exist". How it is done is the architect's. RFC 2119
keywords; the capitals are load-bearing.

A language server reads the whole project and answers questions about it: where a name is defined, who uses it, what type it has, and what
is wrong right after an edit. LSP is the protocol that such servers speak. agentspace made the same decision ([its D250, K7](https://github.com/SixbucksSolutions/agentspace/blob/main/docs/decisions.md#d250-every-language-is-linted-as-strictly-as-is-worth-it-and-has-a-language-server)).

**Decision.**
- **Each language that we use MUST have a language server, where one exists.**
- **An agent MUST use it, a subagent included:**
  - To find a definition or a type.
  - To find every use of a name, before it changes or removes that name.
  - To read the mistakes that it reports after an edit. They MUST NOT be passed over.
- **A text search stays right** for prose, for comments, and for names that a server does not see, such as one put together in a string.
- **An agent whose app cannot use a language server MUST run the checks of [ADR 0010](0010-strict-but-sane-linting.md) after its edits.**
  Claude Code can use one. In the parts of Codex's documentation that we read on 2026-12-29, no language server is mentioned. We did not
  read all of it.
- **The servers come from a plugin in this repository,** or from an official one. A stranger's plugin MUST NOT be used.
- **A language server does not replace the checks.** They run before every push all the same.

| Language | Server | How we know |
|---|---|---|
| **Rust** | rust-analyzer | In use at agentspace. Not tried here |
| **TypeScript** | TypeScript 7's own, `tsc --lsp --stdio` | Tried on 2026-12-29 |
| **Svelte, with its HTML and CSS** | svelte-language-server, in a folder of its own with TypeScript 6 | Tried on 2026-12-29, on a project with TypeScript 7 |
| **YAML, JSON, TOML, Markdown, shell** | The ones that agentspace uses | In use there. Not tried here |

**Why a plugin of our own.** Claude Code takes a language server only from a plugin. Its list of official ones has Rust and TypeScript, and
none for Svelte (read on 2026-12-29). agentspace has
[such a plugin](https://github.com/SixbucksSolutions/agentspace/tree/main/.claude/skills/language-servers), which also gives each worktree a server of its own and shows the
mistakes to subagents. We SHOULD take that one over and add Svelte, and not write a new one.

**What it costs.** At agentspace, a session that used eight languages took about 2.9 GiB of memory, and four such sessions together 8.7 GiB.

**When to reopen:** when Claude Code or Codex brings its own servers for these languages.
