# 0052. Every file has a size limit

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `guides_stay_short`, `scripts_stay_small`

## Context

ADR-0007 limits Rust files. Guides for agents and scripts grew without a limit. Agents read every line of
a guide, so a long guide costs time on every task.

## Decision

| File | Lines |
|---|---|
| `AGENTS.md` | 40 |
| A guide in `docs/guardrails/` | 150 |
| Other code: shell, Python, PowerShell | 400 |
| Rust | 300, see ADR-0007 |

`docs/guardrails/size-baseline.json` lists files that were larger when a limit started. They may only
shrink, and leave the list when they fit. New files must fit.

## Consequences

Guides stay short and are split by topic. Today no file needs the baseline.

## Alternatives

A warning alone was rejected, because nobody reads it.
