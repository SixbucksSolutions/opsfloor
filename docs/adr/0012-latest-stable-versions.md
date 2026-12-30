# 0012: Everything is at its latest stable version, and pinned

**Status: Proposed.** The architect proposes it, after agentspace's D251. Terry decided it there on 2026-12-29: "Let's make sure we're using
latest stable compiler, interpreter, tools, and dep versions in all languages". He has not said yet that it holds here. RFC 2119 keywords; the
capitals are load-bearing.

**Decision.**
- **Each compiler, tool and direct dependency MUST be at its latest stable version.** One that stays behind MUST have its reason beside its
  pin.
- **A version younger than 3 days waits,** unless it corrects a security fault. A bad or stolen release is mostly found in its first days.
- **Every version MUST be pinned exactly,** and a new one MUST come in a commit of its own that passes all checks. So a new lint rule never
  arrives by surprise.
- **The architect MUST look for newer versions when a sprint is laid out,** and what is behind goes into that sprint's first turn.

**Why.** The strict checks of [ADR 0010](0010-strict-but-sane-linting.md) stop the build at every new warning. With versions that move by
themselves, a build could fail on a day when nobody changed anything.

**One is behind from the start:** TypeScript 6, beside our 7, for ESLint and for Svelte's language server alone. Neither accepts 7 yet.
