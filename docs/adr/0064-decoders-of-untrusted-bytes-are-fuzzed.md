# 0064. Decoders of untrusted bytes are fuzzed

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `every_decoder_of_untrusted_bytes_is_fuzzed`, `the_fuzz_nightly_is_dated`

## Context

Relays and other devices send bytes that anyone can make. The decoders of the message format read them
first, before anything is checked. A panic there stops the program, a hang or a large allocation lets one
message slow down a relay, and a second encoding of one message could hide something. Unit tests only try
the cases that someone thought of. [Research 07](../research/07-rust-engineering.md) asks for `cargo-fuzz` on every decoder.

`cargo-fuzz` needs a nightly Rust and builds libFuzzer, which is C++. The main workspace is pinned to an
exact stable version ([ADR-0053](0053-the-toolchain-is-pinned.md)), and the gate builds on Linux, Windows
and macOS.

## Decision

- Every file of `src/envelope/core` with a public `decode` has a fuzz target of the same name in
  `tests/fuzz/fuzz_targets`.
- A target only calls a check in `tests/fuzz/checks`: decoding never panics, and what decodes encodes to the
  same bytes. An event also encodes to one of the size classes. Only an event from a newer version may fail
  to encode, because this version cannot write it.
- The checks crate is a member of the main workspace. Its stable test runs every check on every pull
  request: the committed vectors, every truncation and one-byte change of them, and seeded random inputs.
- The targets are a workspace of their own in `tests/fuzz`, left out of the main workspace. Its
  `rust-toolchain.toml` pins a dated nightly, such as `nightly-2026-12-20`, never plain `nightly`.
  ADR-0053 still pins the main toolchain, and the gate does not build libFuzzer.
- `cargo xtask fuzz <target> [--seconds N]` runs one target with that nightly, a limit of 256 MB
  for a single allocation and inputs of up to 81,920 bytes, above every size limit of the format.
  The committed seeds in `tests/fuzz/corpus/<target>` are the bytes of the committed vectors; new
  inputs stay in `tests/fuzz/target`.
- An input that the fuzzer finds becomes a named regression test with its bytes.

## Consequences

- A new decoder of untrusted bytes in the message format fails the architecture tests until it has a target,
  a check, seeds and a place in the stable test.
- Fuzzing runs on Linux for now. Windows needs other sanitizer tools.
- The fuzz workspace has its own `Cargo.lock`. `cargo-deny` checks only the main workspace; the fuzz
  workspace adds only `libfuzzer-sys` and is never shipped.
- Long runs on a schedule are a separate issue.

## Alternatives

- Fuzzing inside the main workspace was rejected: it would need a nightly there, against ADR-0053, and
  libFuzzer on all three systems.
- Only the stable test, without a fuzzer, was rejected: it tries the neighbours of known messages, but does
  not search for new paths through the decoders.
