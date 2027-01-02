# Gates: hooks and CI run the same checks

All checks run through `cargo xtask` (ADR-0002). Hooks and workflows call nothing else, and a test
fails if one of them runs `cargo` directly. The push hook runs the fast checks; CI runs all of them
(ADR-0074).

## The gates

| Command | Runs | When |
|---|---|---|
| `cargo xtask gate commit` | Format check, staged secret scan | pre-commit hook |
| `cargo xtask commit-msg <file>` | Commit convention (ADR-0050) | commit-msg hook |
| `cargo xtask gate checks` | Toolchain, format, lint, build, tests | CI on Linux, Windows, macOS; the daily run on Linux and Windows |
| `cargo xtask gate policy` | Dependencies, SBOM, vulnerabilities, workflows, workflow lock, secrets, Tor pin, agent setup | CI on Linux |
| `cargo xtask gate push` | The fast part of `checks` and `policy`: toolchain, format, lint of the affected crates, the tests of `tests/architecture` and `xtask`, dependencies, workflows, workflow lock, secrets, Tor pin, agent setup. Not build, the other tests or vulnerabilities: only CI runs those | pre-push hook |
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

1. Work is done when the checks of its pull request are green. The pre-push hook runs `gate push`, so
   do not run it by hand right before `git push`. Run `cargo test --package <crate>` for each crate
   you changed before you push: only CI runs the other tests (ADR-0074).
2. Never skip hooks, never weaken a check, never edit a test only to make it pass.
3. A tool missing locally is skipped with a warning. CI installs it, and fails without it.
4. A pull request runs the tests of the crates that a change can affect, and those that use them; a push
   lints those crates. Whenever that is unclear, they cover all crates (ADR-0033, ADR-0074).
5. The gate prints how long each step took. A gate should take at most five minutes. If it says `SLOW`,
   make it faster in the same pull request, without removing tests (ADR-0033).
6. Every CI job has `timeout-minutes` of at most 15.
7. Actions in workflows are locked to commits in `.github/workflows/actions.lock` (ADR-0004, ADR-0005).
   Run `gh actions-lock` after changing a `uses:` line.
8. Outside CI, a step that passed is written down in `target/gate/passed/`, keyed by the gate, the step,
   the commit and every file that Git does not ignore. The next run on exactly the same files skips it
   with `SKIP <Step>: passed on the same files before`. Delete `target/gate/` to run everything again.
   CI never reads it (ADR-0074).
9. Outside CI, the gate uses a fixed number of cores: `CARGO_BUILD_JOBS=4` unless you set it, and at
   most 2 test programs with 2 test threads each (`xtask/src/gate/workers.rs`). CI keeps its numbers.

## Hooks

1. `xtask/hooks/` holds the hooks: `pre-commit`, `commit-msg` and `pre-push`. Besides chaining the
   global hook (point 3), they only call `cargo xtask`.
2. Run `cargo xtask hooks` once per clone, as `CONTRIBUTING.md` says. It writes the hooks into
   `<git common dir>/hooks` of this clone, and sets the local `core.hooksPath` only if a global or
   system one would win. It never changes the global or system config of Git, and never overwrites a
   hook it did not write, unless `--force` is given: then the old hook is kept as `<name>.old`.
3. Global hooks keep running in a clone set up this way. Each hook runs the global hook of the same
   name (`core.hooksPath` of the global, else the system config) first, with the same arguments and
   input, and stops if it fails; then it runs the project check. The command names the global hooks.
4. Every gate warns, outside CI, when Git would not run the hooks of this clone: a hook missing, not
   executable or not written by xtask, or a hooks path that points elsewhere. CI stays the authority.

## CI

1. `.github/workflows/ci.yml`: `checks` on three systems, `policy` on Linux, daily for new
   vulnerabilities, `cargo xtask check-main` on a push to `main`, and `measurements`, started by hand.
   The daily run checks Linux and Windows only: it is there for new vulnerabilities, which `policy`
   finds on Linux, and GitHub often has no macOS runner free then. Every push and pull request still
   checks macOS.
2. `.github/workflows/pull-request.yml`: `cargo xtask check-pr`, and `cargo xtask sync-issues` for the
   state of linked issues.
3. Changes to `main` need a pull request with passing checks (GitHub ruleset `main`). They merge
   through the merge queue, so both workflows also run on `merge_group`.
