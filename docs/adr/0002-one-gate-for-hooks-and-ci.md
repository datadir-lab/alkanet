# 0002. One gate for hooks and CI

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `hooks_and_ci_use_the_gate`

## Context

When hooks and CI list their own commands, they drift apart. Work then passes locally and fails later.

## Decision

All checks run through `cargo xtask`. The push hook runs everything in the `checks` and `policy` gates,
which are the two that CI runs. The automation uses only the standard library.

## Consequences

Checks behave the same on every system. A tool missing locally is skipped with a warning, but fails in
CI. CI also covers systems that a contributor may not have.

## Alternatives

Shell scripts were rejected because they behave differently on Windows.
