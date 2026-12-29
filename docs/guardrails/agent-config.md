# Agent setup (ADR-0051)

Everything an agent needs is a file in this repository. A machine provides only programs and secrets.

## Layout

```
CLAUDE.md                    exactly "@AGENTS.md"
AGENTS.md                    router, at most 40 lines -> docs/guardrails/*.md
.claude/
  settings.json              hooks, attribution settings, language server plugins
  requires.yaml              programs and variables the setup needs
  skills/<name>/SKILL.md     skills, if any
  agents/<name>.md           subagents, if any
.mcp.json                    MCP servers, if any; secrets only as ${VAR}
```

## Rules

1. `CLAUDE.md` is exactly `@AGENTS.md`. Put rules into a guide in `docs/guardrails/`, and a
   `YOU MUST READ` line for it into `AGENTS.md`.
2. `.claude/settings.json` may hold:
   - hooks. Today one: before `gh pr`, `cargo xtask guard-pr` gives the pull request rules;
   - `attribution` with empty `commit` and `pr`, and no session link (ADR-0009);
   - `enabledPlugins` with language server plugins from `claude-plugins-official` only. Here:
     `rust-analyzer-lsp`.
3. Never in a repository: `extraKnownMarketplaces`, `enableAllProjectMcpServers`, `bypassPermissions`,
   wildcard permissions for destructive commands, or secrets.
4. A skill is `.claude/skills/<name>/SKILL.md` with front matter `name` equal to the folder, and a
   one-sentence `description`. Keep only skills the repository uses.
5. `.mcp.json` holds secrets only as `${VAR}`. Each `command` and `${VAR}` is listed in `requires.yaml`.
6. `.claude/requires.yaml` lists every program that the hooks, the gate and the plugins call.
7. Personal settings go in `.claude/settings.local.json`, which Git ignores.
8. No personal paths, accounts or private hosts in any of these files. This repository is public.

## The check

1. `scripts/guardrails/agent-config-check.py` is the maintainers' shared checker. Do not edit it here.
2. The `policy` gate runs it, so pre-push and CI run it: `python3 scripts/guardrails/agent-config-check.py`.
3. `tests/architecture/tests/agents.rs` adds what is particular to this repository: the plugin, the
   routes in `AGENTS.md`, and the programs in `requires.yaml`.
