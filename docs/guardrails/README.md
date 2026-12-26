# Guardrails

What is enforced today, and by which check. A test keeps this list complete.

| Rule | Decision | Check |
|---|---|---|
| Accepted decisions have tests | ADR-0001 | `tests/architecture/tests/decisions.rs` |
| Hooks and CI run the same gate | ADR-0002 | `tests/architecture/tests/repository.rs` |
| Every crate is AGPL-3.0-or-later | ADR-0003 | `tests/architecture/tests/repository.rs` |
| Licence permissions are published and named in every source file | ADR-0010 | `tests/architecture/tests/repository.rs` |
| Every commit is signed off by its author | ADR-0010 | `cargo xtask check-pr` |
| CI actions are locked to commits | ADR-0005 | `tests/architecture/tests/repository.rs`, `gh actions-lock` |
| Vertical slices and their dependencies | ADR-0006 | `tests/architecture/tests/slices.rs` |
| Slice READMEs share one format | ADR-0006 | `tests/architecture/tests/slices.rs` |
| Limits on file size and complexity | ADR-0007 | `tests/architecture/tests/quality.rs`, Clippy |
| SBOM and vulnerability scans | ADR-0008 | `tests/architecture/tests/quality.rs`, `cargo-deny`, `syft`, `grype` |
| Pull request format, linked issues and assignee | ADR-0009 | `tests/architecture/tests/quality.rs`, `cargo xtask check-pr` |
| Linked issues say what kind they are | | `cargo xtask check-pr` |
| Changes to `main` need a pull request with passing checks | | GitHub ruleset `main` |
| No `unsafe` code | | Workspace lint |
| Conventional Commits and titles | | `cargo xtask commit-msg`, `cargo xtask check-pr` |
| Dependency licences and sources | | `cargo-deny`, configured in `deny.toml` |
| Workflows are valid and safe | | `actionlint`, `zizmor` |
| No secrets in history | | `gitleaks` |

## Planned

These start with the first crate they apply to: `core` does no I/O, outside crates in `core` only
decrease, cryptographic code lives in one place, and the UI opens no network connections.
