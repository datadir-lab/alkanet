# Guardrails

What is enforced today, and by which check. A test keeps this list complete.

| Rule | Decision | Check |
|---|---|---|
| Accepted decisions have tests | ADR-0001 | `tests/architecture/tests/decisions.rs` |
| Hooks and CI run the same gate | ADR-0002 | `tests/architecture/tests/repository.rs` |
| Every crate is AGPL-3.0-or-later | ADR-0003 | `tests/architecture/tests/repository.rs` |
| CI actions are pinned by commit | ADR-0004 | `tests/architecture/tests/repository.rs` |
| No `unsafe` code | | Workspace lint |
| Conventional Commits and titles | | `cargo xtask commit-msg`, `cargo xtask check-title` |
| Dependency licences, sources and advisories | | `cargo-deny`, configured in `deny.toml` |
| No secrets in history | | `gitleaks` |

## Planned

These start with the first crate they apply to: `core` does no I/O, outside crates in `core` only
decrease, cryptographic code lives in one place, and the UI opens no network connections.
