# Guide for agents

Alkanet is a private, resilient messenger, an early prototype in Rust. Contributors and agents start
with [CONTRIBUTING.md](CONTRIBUTING.md). What is enforced, and by which check: `docs/guardrails/README.md`.

- YOU MUST READ `docs/guardrails/workflow.md` when you pick up an issue, branch, commit, open or edit a
  pull request, or are about to sign off a commit.
- YOU MUST READ `docs/guardrails/gates.md` when you commit, push, change the Git hooks, `xtask` or a
  workflow, or say that work is done.
- YOU MUST READ `docs/guardrails/testing.md` when you write or change a test, a test bed or a check.
- YOU MUST READ `docs/guardrails/layout.md` when you look for where something lives, or add, move or
  rename a crate, a slice or a folder.
- YOU MUST READ `docs/guardrails/naming.md` when you name a crate, file, test, branch, issue, ADR or a
  text that people see.
- YOU MUST READ `docs/guardrails/rust.md` when you change Rust code, a dependency, the toolchain or a lint.
- YOU MUST READ `docs/guardrails/security.md` when you touch cryptography, keys, routes, relays, Tor,
  saved data, or add a way to get in, such as linking or recovery.
- YOU MUST READ `docs/guardrails/agent-config.md` when you change `.claude/`, `CLAUDE.md`, this file,
  or add a skill, an MCP server, a plugin or a hook.
- YOU MUST READ `docs/guardrails/adr.md` when you make, change or replace a decision, or fix a failed
  architecture test.

ADRs: before a change to the architecture, read the ADR it touches in `docs/adr/` (index in
`docs/adr/README.md`). An accepted ADR names its tests in `tests/`, and those tests cite it. Adding or
changing an ADR means adding or changing its tests in the same pull request.

Always: run `cargo test --package <crate>` for each crate you changed before you push. The pre-push hook
runs `cargo xtask gate push`; do not run it by hand right before `git push`. Work is done when the checks
of its pull request are green; report what the hook printed.
Never: tool, session or co-author attribution by a tool; skipping hooks; weakening a check or editing a
test only to make it pass.
