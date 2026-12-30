# Language servers

RFC 2119 keywords; the capitals are load-bearing.

A Claude Code session in this repository is told of a mistake shortly after the edit that made it. It can also ask where a name is defined
and who uses it. The decision is [ADR 0011](../../../docs/adr/0011-language-servers.md).

**Where this comes from.** It was taken over from [agentspace](https://github.com/SixbucksSolutions/agentspace/tree/7f0e79649a68314a2ecf2cb160379366c2989b0f/.claude/skills/language-servers),
at commit `7f0e79649a68314a2ecf2cb160379366c2989b0f`, on 2026-12-29. That is its #0666, by its D250.

- **Left out:** Python, PowerShell and shell, and what only those needed.
- **New here:** TypeScript and Svelte, and an installer that goes on when one server fails. The router also holds back what the Rust compiler
  said before the last edit, so that a mended mistake is not shown again.

## Setting it up

```bash
uv run .claude/skills/language-servers/install.py
```

- **It needs** uv, Node with npm, and rustup. It MAY be run again at any time, and removes what a run that was killed has left. `--check` only says what is missing.
- **It takes** about 160 MB in `~/.local/share/opsfloor-dev-tools`, and more in rustup's toolchain. `OPSFLOOR_DEV_TOOLS` names another folder,
  and MUST then be set for the sessions too.
- **The repository's folder MUST be trusted in Claude Code,** by its question at the first session there. Without that the plugin is left out,
  and nothing says so.
- **It runs on Linux alone.** On Windows the installer says so and ends well, and the plugin has no languages.
- **A session that began before the plugin or a change of it was there** does not have it. The next one does.

## The servers

| Files | Server | Where its version is |
|---|---|---|
| Rust | rust-analyzer | The Rust toolchain of this repository |
| TypeScript, JavaScript | TypeScript 7's own | `node-servers/package.json` |
| Svelte, with its HTML and CSS | svelte-language-server, with TypeScript 6 | `svelte-server/package.json` |
| YAML, JSON | yaml-language-server, vscode-json-languageserver | `node-servers/package.json` |
| TOML, Markdown | Tombi, rumdl | `install.py` |

A new version is written there. For npm, `npm install --package-lock-only --ignore-scripts` in that folder brings the lock file up to it. The
tests MUST pass with it, and each computer needs `install.py` again.

## What to know

- **Uses inside Svelte files are found from TypeScript only through the content mapper.** The web project's `tsconfig.json` MUST name it, at its
  top level: `"contentMappers": [{ "package": "@sveltejs/ts-content-mapper" }]`. Without it, TypeScript's server leaves those uses out, and does
  not say so.
- **The web project's packages MUST be installed in each worktree.** Until then, each import of a package is reported as a mistake. The servers
  start anew by themselves after `npm ci`.
- **Rust's mistakes come partly from `cargo check` of the whole workspace,** so that a crate that the edit breaks is reported too. While a crate
  is broken, Cargo does not check those that use it, and what stands in them is reported again once it is mended. The check writes to
  `target/rust-analyzer`, so that a build does not wait for it. With `CARGO_TARGET_DIR` set for the session, it is in there instead.
- **With a broken `Cargo.toml`** nothing in Rust can be checked. Each edited file then says so, with the reason, until it is mended.
- **A worktree has servers of its own.** Claude Code keeps a plugin's server in the folder where the session began. So `router.py` starts one
  for each language and checkout, at the first edit of a file or question there. An answer has what is on disk at that moment.
- **A subagent** is shown the mistakes by the plugin's hooks, since Claude Code shows them to the main session alone: at each edit what has come
  so far, and at its end what still stands. So it hears of an edit's mistake at its next edit, or when it ends. A mistake on a line that the last commit has too is shown once, and named as such.
- **A file that only a shell command has changed** is not reported on. Answers do have its new text.
- **With a server missing,** a session is told so once for each language, with the command above.
- **Memory, measured on 2026-12-29** with the workspace of `#0046` and its 201 crates: a session that uses all seven languages takes about 2.4 GiB,
  of which Rust has 1.4 to 1.5, and up to 2.7 GiB while Cargo builds the crates for the first time. Two such sessions together took 4.8 GiB. A server that nobody has used for 10 minutes is ended. A session that neither edits nor asks starts none.
- **An edit or a question in another checkout runs code of that checkout.** For Rust it is each `build.rs` and procedural macro, and for TypeScript
  the content mapper that its `tsconfig.json` names. The trust that Claude Code asks for covers the folder where the session began, and not
  that other checkout. So an agent MUST NOT edit or ask in a checkout whose code nobody has looked at, such as a stranger's pull request.
- **To turn it off** for one session: `claude --settings '{"enabledPlugins":{"language-servers@skills-dir":false}}'`.
- **To see what happens,** set `OPSFLOOR_LSP_LOG` to a file for the session.

## Tests

```bash
uv run .claude/skills/language-servers/test_router.py
```

**They MUST be run, and pass, before a push that changes anything in this folder or the version in `rust-toolchain.toml`.** The repository's check
command does not run them, since they take about two minutes. A class's name as an argument runs that class alone, and classes MAY run side by side, which takes 30 seconds. The
class `Real` plants mistakes in small projects of its own, in a temporary folder, with the real servers. It is skipped while one is missing.
