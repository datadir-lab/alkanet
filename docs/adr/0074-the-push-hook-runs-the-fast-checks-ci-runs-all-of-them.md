# 0074. The push hook runs the fast checks, CI runs all of them

- **Status:** Accepted
- **Date:** 2027-01-02
- **Enforced by:** `push_runs_the_fast_checks_and_ci_runs_all`

## Context

The push hook ran everything that CI runs (ADR-0002): a median of about 150 s and up to 13 minutes on
contributors' pushes, most of it building and running test programs. CI then ran the same checks again on
the pull request, and its jobs start within seconds. On a shared computer, every full gate also slowed down
everyone else. A push that was stopped halfway started again from the beginning.

## Decision

This narrows ADR-0002 ("the push hook runs everything in `checks` and `policy`") and the point of ADR-0033
"Everything is still built and linted" for the push hook. Both stay in force for CI.

- `cargo xtask gate push` runs: Toolchain, Format, Lint, the tests of `tests/architecture` and `xtask`,
  Dependencies, Workflows, WorkflowSecurity, WorkflowLock, Secrets, TorRelease and AgentConfig.
- Lint in `push` has the same flags, for the crates that a change can affect and those that use them
  (ADR-0033), and for the whole workspace when that is unclear. It is skipped when only documents changed.
- Build, the other test programs, the examples in documentation and Vulnerabilities run only in CI, in the
  required jobs `checks` and `policy`, and in the merge queue on top of the newest `main`.
- Every step of `push` is in `checks` or `policy`, and CI runs both. `gate checks`, `gate policy` and
  `gate all` are unchanged.
- The secret scan stays in the hook: a push to a public repository publishes at once, so CI is too late.
- Outside CI, a step that passed is written down at once in `target/gate/passed/`, keyed by the gate, the
  step, the commit and a tree of every file that Git does not ignore. The next run with exactly that key
  skips the step. A failed, crashed, stopped or skipped step is not written down. CI never reads it.
- Outside CI, the gate uses a fixed number of cores: `CARGO_BUILD_JOBS=4` for every Cargo it starts, unless
  the caller set it, and at most 2 test programs with 2 test threads each. CI keeps its own numbers.

## Consequences

- The architecture test also requires the tests in xtask that prove the split, the record of passes and the
  limit of cores.

- A normal push takes well under a minute when the build folder is warm.
- A failing test of a crate that a contributor changed shows up in CI, not before the push. Contributors run
  `cargo test --package <crate>` for the crate they changed. If failed pull requests clearly rise, the quick
  form of the missing check goes back into the hook.
- Clippy does not link: a link error shows only in CI, whose required jobs block the merge.
- A new version of an outside tool or a changed environment does not reset a recorded pass. `cargo clean` or
  deleting `target/gate/` does, and CI runs everything anyway.

## Alternatives

- **Keep the full gate in the hook.** Rejected: it doubles the work of CI and blocks contributors for minutes.
- **A flag or variable to skip the hook.** Rejected: hooks are never skipped, and a skip would be used for
  every push.
- **No hook checks at all.** Rejected: secrets must not reach a public repository, and format, lint and the
  rule tests catch most mistakes within seconds.
