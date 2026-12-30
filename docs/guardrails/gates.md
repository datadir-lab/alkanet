# Gates: hooks and CI run the same checks

All checks run through `cargo xtask` (ADR-0002). Hooks and workflows call nothing else, and a test
fails if one of them runs `cargo` directly.

## The gates

| Command | Runs | When |
|---|---|---|
| `cargo xtask gate commit` | Format check, staged secret scan | pre-commit hook |
| `cargo xtask commit-msg <file>` | Commit convention (ADR-0050) | commit-msg hook |
| `cargo xtask gate checks` | Toolchain, format, lint, build, tests | CI on Linux, Windows, macOS; the daily run on Linux and Windows |
| `cargo xtask gate policy` | Dependencies, SBOM, vulnerabilities, workflows, workflow lock, secrets, Tor pin, agent setup | CI on Linux |
| `cargo xtask gate push` | `checks` and `policy` together | pre-push hook |
| `cargo xtask gate all` | The same with all tests | on request, and as on `main` |
| `cargo xtask measure` | The measurements that tests skip, one at a time, with their output | on request, from the Actions tab |

## What is in the steps

1. Toolchain: the Rust in use is the pin in `rust-toolchain.toml` (ADR-0053).
2. Lint: Clippy with `pedantic`, warnings fail (ADR-0007).
3. Tests: every test program, several at a time. `tests/architecture` and `xtask` always run; they hold
   the ADR tests, the size limits (ADR-0052) and the shared commit cases (ADR-0050).
4. Agent setup: `python3 scripts/guardrails/agent-config-check.py` (ADR-0051).
5. Policy tools: `cargo-deny`, `syft`, `grype`, `actionlint`, `zizmor`, `gh actions-lock`, `gitleaks`.

## Rules

1. Run `cargo xtask gate push` before saying that work is done, and report what it printed.
2. Never skip hooks, never weaken a check, never edit a test only to make it pass.
3. A tool missing locally is skipped with a warning. CI installs it, and fails without it.
4. A push runs the tests of the crates that a change can affect, and those that use them. Whenever that
   is unclear, it runs all of them (ADR-0033).
5. The gate prints how long each step took. A gate should take at most five minutes. If it says `SLOW`,
   make it faster in the same pull request, without removing tests (ADR-0033).
6. Every CI job has `timeout-minutes` of at most 15.
7. Actions in workflows are locked to commits in `.github/workflows/actions.lock` (ADR-0004, ADR-0005).
   Run `gh actions-lock` after changing a `uses:` line.

## Hooks

1. `lefthook.yml` holds the hooks. They only call `cargo xtask`.
2. Install lefthook once per clone, as `CONTRIBUTING.md` says, unless your machine already runs the
   hooks of each repository.

## CI

1. `.github/workflows/ci.yml`: `checks` on three systems, `policy` on Linux, daily for new
   vulnerabilities, `cargo xtask check-main` on a push to `main`, and `measurements`, started by hand.
   The daily run checks Linux and Windows only: it is there for new vulnerabilities, which `policy`
   finds on Linux, and GitHub often has no macOS runner free then. Every push and pull request still
   checks macOS.
2. `.github/workflows/pull-request.yml`: `cargo xtask check-pr`, and `cargo xtask sync-issues` for the
   state of linked issues.
3. Changes to `main` need a pull request with passing checks (GitHub ruleset `main`).
