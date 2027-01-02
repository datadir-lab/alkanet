# Fuzzing

## Purpose

Gives untrusted bytes to the decoders of the message format, to find panics, hangs, large allocations and
messages with two encodings before someone else does (ADR-0064).

## Public interface

- `checks`, the crate `fuzz-checks`: `envelope(bytes)`, `event(bytes)` and `members(bytes)` panic if something does not hold.
  Its stable test runs them on every pull request.
- `fuzz_targets`: one libFuzzer target per check, in a workspace of its own with the nightly pinned in
  `rust-toolchain.toml`.
- `corpus/<target>`: the seeds, which are the bytes of the committed vectors.
- `regressions/<target>`: inputs that the fuzzer found, each read by a named test.
- `cargo xtask fuzz <target> [--seconds N]` runs a target.

## Rules

- Every public `decode` in `src/envelope/core`, and `decode_list` in `src/groups/core`, has a target, a check and
  seeds.
- Targets only call a check, so that the stable test and the fuzzer test the same thing.
- The nightly is a dated one, never plain `nightly`. The rest of the repository keeps the pin of ADR-0053.
- Seeds and saved inputs hold no real messages, contacts or keys.
- An input that fails becomes a named regression test with its bytes.

## Tests

`cargo test --package fuzz-checks`, and on Linux `cargo xtask fuzz envelope`, `cargo xtask fuzz event` and
`cargo xtask fuzz members`.
See `docs/protocol/message-format.md`.
