# 0001. Decisions are enforced by tests

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `accepted_adrs_name_their_tests`, `cited_adrs_exist`, `guardrails_list_every_accepted_adr`

## Context

Many contributors, including automated ones, work in parallel. Written rules alone are forgotten.

## Decision

Every accepted ADR names a test, and that test cites the ADR in its failure message. Decisions that a
machine cannot check are marked `review only`.

## Consequences

A failed check leads straight to the reasoning. Accepting a decision takes more work. The tests confirm
that the link exists, not that the test is thorough, so review still matters.

## Alternatives

Relying on review alone was rejected, because it does not scale.
