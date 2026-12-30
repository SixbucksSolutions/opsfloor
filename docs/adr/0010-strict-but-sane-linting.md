# 0010: Linting is as strict as is sane, and every warning is an error

**Status: Accepted.** Terry asked for it on 2026-12-29: "compiler warnings are errors, and aggressive-but-sane linting of all languages".
The choice of tools is the architect's. RFC 2119 keywords; the capitals are load-bearing.

It is taken over from [Xpired's ADR 0001](https://github.com/SixbucksSolutions/xpired/blob/main/docs/adr/0001-strict-sane-linting.md), which
agentspace took over too ([its D250](https://github.com/SixbucksSolutions/agentspace/blob/main/docs/decisions.md#d250-every-language-is-linted-as-strictly-as-is-worth-it-and-has-a-language-server)). Terry there, 2026-12-24: "We want to be as aggressively strict as possible without going masochistic."

**Decision.**
- **Every finished rule is on that adds more value than work, in every language that we use.** Each tool MUST start with all of its
  finished rules on. Rules that a tool calls unfinished, such as Clippy's "nursery", MAY stay off.
- **A warning MUST fail the check, and a compiler's MUST stop the build.**
- **Each language MUST have a linter, a formatter and, where one exists, a type checker.** A language that comes in later MUST bring its own
  in the same pull request.
- **One command runs them all,** on Linux and on Windows. It MUST pass before every push, and GitHub runs the same one.

**When a rule reports something, the question is: is it a real mistake?**

| What the rule reports in all of our code | What happens to the rule |
|---|---|
| Nothing | It MUST stay on |
| At least one real mistake | It SHOULD stay on, with an exemption for each report that is none |
| Only what is no mistake | It SHOULD be turned off, with the reason beside it |

- **An exemption MUST say why, right beside it,** and SHOULD cover one line.
- **Code MUST NOT be made harder to read only to satisfy a rule.**
- **A correction MUST NOT make anything print a value that it did not print before.** OpsFloor handles chats, and they can hold secrets.
- **`svelte/no-at-html-tags` MUST stay on.** It finds text that is put into the page as HTML. Our page shows what agents write, so that text
  could run as a program in a page that gives orders to agents. An exemption MUST name what makes the text safe.

**The format is the team's, and a hook sets it.** Terry, 2026-12-29: "You can write and commit code in any format you like", and "When you push, you
accept the TEAM format".
- **Each language MUST have exactly one formatter,** the one in the table below, with one settings file in this repository. Terry, the same day:
  "don't care what format standard we pick for our langauages but pick _exactly_ one plz". A formatter's own defaults stay, unless there is a
  reason not to, written beside the setting.
- **A pre-commit hook formats what is staged.** It MUST leave alone what is not staged. A file that does not parse is committed as it is, and
  the hook says so.
- **The hook is in the repository, and the one command that sets up a clone MUST turn it on.** Git does not do that by itself.
- **On a person's computer, the command that runs every check formats, and does not complain.** On GitHub it changes nothing, and a wrong format
  fails. That is needed: a merge does not run the hook, and `--no-verify` skips it.
- **Nobody SHOULD format by hand, and a reviewer MUST NOT ask for another format.**

**Why pre-commit, and not pre-push.** Terry asked for pre-push first, and then: "if it is better as a pre-commit that's fine". Both were tried
([what we saw](../existing-tools.md#checkers-and-language-servers)). When a pre-push hook runs, Git has already chosen the commits that it sends.
So each push that needed formatting failed, and had to be made twice.

**The tools.**

| Language | Linter | Formatter | Types and warnings |
|---|---|---|---|
| **Rust** | Clippy | rustfmt | rustc, with `warnings = "deny"` under `[build]` in `.cargo/config.toml` |
| **TypeScript** | Oxlint, with the rules that need types | Prettier | TypeScript 7 |
| **Svelte, with its HTML and CSS** | ESLint, with Svelte's own rules and those that need types | Prettier, with Svelte's plugin | `svelte-check --fail-on-warnings` |
| **YAML, JSON, TOML, Markdown** | yamllint, Tombi for TOML, rumdl for Markdown | Prettier for JSON and YAML, Tombi for TOML, rumdl for Markdown | None |
| **SQL** | SQLFluff, for SQLite. SQL SHOULD be in `.sql` files, where the tools see it | SQLFluff | None |
| **Shell, PowerShell, Python** | Only if one comes in: ShellCheck, PSScriptAnalyzer, Ruff | shfmt, PSScriptAnalyzer, Ruff | pyright for Python |

**Why these.** The first three rows were tried on 2026-12-29, on files with planted mistakes
([what we saw](../existing-tools.md#checkers-and-language-servers)). The formatters for
Markdown, SQL and PowerShell were tried that day too. The rest is what agentspace runs, and was not tried here.
- **ESLint is there for Svelte files alone, for two reasons.** Oxlint missed the text put in as HTML. It also missed a promise that nobody
  waits for, which it finds in a TypeScript file, since its rules that need types did not work in a Svelte file. ESLint found both.
- **rumdl formats Markdown, and Prettier does not.** Prettier pads each table to the width of its longest cell, so one longer cell changes every
  row, and two stories that touch one table collide.
- **ESLint MUST be installed in a folder of its own, with TypeScript 6.** Its part for TypeScript does not accept version 7 yet.
- **`svelte-check` needs one setting for TypeScript 7,** `contentMappers` in `tsconfig.json`. Without it, no Svelte file is checked. The tool
  itself calls its support for version 7 experimental.

**When to reopen:** when we have more exemptions than problems found, when ESLint's part for TypeScript accepts version 7, or when Oxlint does
in a Svelte file what ESLint does there.
