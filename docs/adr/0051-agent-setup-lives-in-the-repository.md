# 0051. Agent setup lives in the repository

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `agent_setup_lives_in_the_repository`

## Context

Agents work in this repository on several machines. A setup that lives on one machine differs on the
next, and a change to it is not reviewed.

## Decision

- `CLAUDE.md` is exactly `@AGENTS.md`. `AGENTS.md` is a short router to `docs/guardrails/`.
- `.claude/settings.json` holds hooks, the `attribution` settings of ADR-0009, and only language server
  plugins from `claude-plugins-official`, here `rust-analyzer-lsp`. No marketplaces, no automatic
  approval of MCP servers, no bypassed permissions.
- Skills, if any, are files in `.claude/skills/<name>/SKILL.md`. MCP servers, if any, are in `.mcp.json`
  with secrets only as `${VAR}`.
- `.claude/requires.yaml` lists the programs and variables that the setup needs.
- `.claude/settings.local.json` is personal and ignored by Git.
- `scripts/guardrails/agent-config-check.py` checks this. It is the maintainers' shared checker,
  unchanged, and the `policy` gate runs it.

## Consequences

Every machine gets the same setup from a clone. A machine provides programs and secrets, never
configuration.

## Alternatives

Plugins for skills were rejected, because unattended runs do not install them.
