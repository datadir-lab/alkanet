# 0007. Code stays small and simple

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `source_files_stay_small`, `complexity_limits_are_enabled`

## Context

Large files and complicated functions hide mistakes, and are hard to review safely.

## Decision

| Limit | Value |
|---|---|
| Lines in a Rust file, including tests | 300 |
| Lines in a function | 50 |
| Cognitive complexity of a function | 10 |
| Arguments of a function | 5 |

Clippy's `pedantic` lints are on for every crate, and warnings fail the gate. An exception needs an
`allow` attribute with a reason.

## Consequences

Files are split early. Generated files will need a deliberate exception. Clippy describes its cognitive
complexity lint as experimental, so its results may change with the toolchain.

## Alternatives

A separate complexity tool was rejected, because Clippy is already part of the toolchain.
