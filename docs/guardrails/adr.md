# Decisions (ADRs)

An ADR explains a decision that would be hard to reverse. The format and template: `docs/adr/README.md`.

## Rules

1. Name the file `docs/adr/NNNN-kebab-title.md`, with the next free number.
2. Line 1 is `# NNNN. Title`. Line 3 is the status: `Proposed`, `Accepted` or `Superseded by ADR-NNNN`.
3. `- **Enforced by:**` names the tests in backticks, or says `review only` and why.
4. An accepted ADR is replaced by a newer one, never rewritten. A newer ADR may narrow an older one, and
   says so.
5. Add every ADR to the index in `docs/adr/README.md`, and every accepted ADR to
   `docs/guardrails/README.md`.
6. Each named test lives in a file in `tests/` that cites the ADR, usually in `tests/architecture/tests/`.
   The failure message starts with the ADR: `ADR-0007: ...`.
7. Adding or changing an ADR means adding or changing its tests in the same pull request.
8. Ask an owner before changing an accepted ADR.

## A failed architecture test

1. Read the ADR named in the failure.
2. Fix the code to follow the decision. Do not weaken the test.
3. If the decision is wrong, propose a new ADR that replaces it, and ask an owner.

## What enforces this

`tests/architecture/tests/decisions.rs` (ADR-0001): every accepted ADR names tests that exist and are not
ignored; cited ADRs exist; the guardrails list every accepted ADR; line 3 is a valid status; the index is
complete; architecture tests are neither empty nor ignored.
