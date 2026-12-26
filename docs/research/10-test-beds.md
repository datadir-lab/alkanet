# Test beds for code written by agents

Date: 2026-12-26. Some pages could be read only in part, and are marked (S). One page about `turmoil` could
not be loaded.

## Findings

| Finding | Source |
|---|---|
| Put each check in the fastest layer that can run it: on edit, on commit, on push, in CI | [1] |
| A failing check should say what is wrong, where, why (with the decision) and how to fix it. Agents skip documents, but not failures | [1] |
| Let agents change neither lint settings nor hooks to get past a check | [1] |
| Replace fixed waits by waiting for a condition, and check structured output instead of screenshots (S) | [1] |
| The app under test should start in less than a second, and unstable outside services be replaced (S) | [2] |
| Agents working at the same time need separate ports and data (S) | [2] |
| A check can pass because it never ran, or because it read the developer's own machine (S) | [2] |
| Projects simulate either a whole asynchronous runtime, or put logic into state machines without I/O | [3] |
| Agents optimise for the tests they see. Tests that were held back, and combine features the specification already requires, make this visible | [4] |
| Include inputs that must be rejected (S) | [4] |

We found no measured comparison of simulation approaches for messengers.

## What we do with this

- State machines without I/O ([ADR-0011](../adr/0011-core-does-no-io.md)) instead of a simulated runtime.
  Outside crates can bypass a simulated clock, but they cannot reach a `core` crate.
- One simulated world, with helpers that read like a story, and seeds that repeat a failure.
- When a test is new, break the code on purpose and see that the test notices.
- Not done yet: held-back scenarios, and automatic mutation of changed code
  ([#8](https://github.com/datadir-lab/alkanet/issues/8)).

## Sources

1. <https://nyosegawa.com/en/posts/harness-engineering-best-practices-2026/>
2. <https://marmelab.com/blog/2026/09/24/the-state-of-ai-harness-engineering-2026.html>
3. <https://github.com/ivanyu/awesome-deterministic-simulation-testing>
4. <https://arxiv.org/html/2605.21384v1>
