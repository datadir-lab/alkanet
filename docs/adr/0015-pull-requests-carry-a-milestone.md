# 0015. Pull requests carry a milestone

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `pull_requests_carry_a_milestone`

## Context

Milestones are the roadmap. A pull request without one does not show up there.

## Decision

In addition to [ADR-0009](0009-pull-request-format.md), a pull request has the same milestone as at least
one issue it links. CI checks this, and agents are reminded when they run `gh pr create`.

## Consequences

A linked issue needs a milestone first. Bots and outside contributors are exempt, because they cannot set
one. A maintainer sets it for them.

## Alternatives

Setting it automatically was rejected, because that needs a workflow with write access to pull requests.
