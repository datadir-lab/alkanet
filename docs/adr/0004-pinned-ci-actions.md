# 0004. CI actions are pinned by commit

- **Status:** Superseded by ADR-0005
- **Date:** 2026-12-25
- **Enforced by:** `workflow_actions_are_pinned`

## Context

Tags on GitHub Actions can be moved to different code, which would then run in our CI.

## Decision

Every outside action is pinned to a full commit hash, with its version in a comment. Tools downloaded by
CI are verified by checksum.

## Consequences

Updates arrive as reviewable pull requests, at least seven days after release. The test covers actions;
checksums are checked in review.

## Alternatives

Version tags are easier to read, but can change without notice.
