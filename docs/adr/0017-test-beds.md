# 0017. Behaviour is tested in a simulated world first

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `tests_wait_for_conditions`

## Context

Most of this code is written by agents. They need fast, repeatable feedback that is hard to satisfy by
accident. Messengers fail in ways that are rare on a developer's computer: lost answers, split networks,
people who are away for days. The research is in [docs/research/10](../research/10-test-beds.md).

## Decision

| Layer | Where | What it is for |
|---|---|---|
| Rules | Beside the code, or in the crate's `tests/` | One rule at a time, in milliseconds |
| Simulation | `tests/e2e`, with `World` | Whole conversations with real encryption, bad networks and simulated days |
| Processes | `tests/e2e/tests/processes.rs` | A few runs of the real programs over real connections |

- A failure prints the seed that repeats it, and what happened last.
- Tests wait for a condition with a limit. They never sleep for a fixed time.
- Helpers are shared and named after what people do. A test does not build its own network.
- Rejected inputs are tested as carefully as accepted ones.

## Consequences

- A scenario costs a few lines, so there is no reason to skip one.
- The simulation does not cover threads, the operating system or real routes. The process tests touch them
  lightly, and devices need their own tests later.
- The rule about sleeping is checked by searching the text of test files. The others are checked in review.

## Alternatives

- **A simulated asynchronous runtime.** Rejected, because outside crates can bypass its clock, and our
  logic already has no I/O.
- **Only tests with real processes.** Rejected, because they are slow and their failures do not repeat.
