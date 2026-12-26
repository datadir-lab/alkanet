# Test support

## Purpose

A simulated network, clock and randomness, so that a failing test can be repeated exactly.

## Public interface

- `network`: `Network` delivers bytes between `Node`s with delay, loss, repeats, reordering and splits. It
  also holds the clock.
- `random`: `Random` gives repeatable numbers and bytes.
- `seeds`: `for_each_seed` runs a test many times and names the seed that fails.

## Rules

- Nothing here waits for real time, opens a connection or uses the system's randomness.
- The same seed and the same calls always give the same run.
- `Random` is predictable. It must never create keys, and products must not depend on this crate.

## Tests

`cargo test --package test-support`

When a run fails, repeat only that one with the seed it printed, for example
`ALKANET_SEED=17 cargo test repeating_until_confirmed`.
