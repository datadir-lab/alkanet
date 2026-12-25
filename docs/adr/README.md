# Architecture decision records

An ADR explains a decision that would be hard to reverse. Name files `NNNN-kebab-title.md`.

- Once accepted, an ADR is replaced by a newer one, not rewritten.
- An accepted ADR names the test that enforces it, and that test file cites the ADR.
- If a machine cannot check it, write `review only` and a reason.
- Add every accepted ADR to the [guardrails](../guardrails/README.md).

## Template

```markdown
# NNNN. Title

- **Status:** Proposed | Accepted | Superseded by ADR-NNNN
- **Date:** YYYY-MM-DD
- **Enforced by:** `test_name`

## Context
## Decision
## Consequences
## Alternatives
```
