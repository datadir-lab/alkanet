# Testing

## Rules

1. Write the failing test first, then the code. A bug fix starts with a test that shows the bug.
2. For anything that lets someone in, write the attack first (ADR-0023). List it in `docs/threats`.
3. Tests wait for a condition, never a fixed time (ADR-0017): use `World::run_until` or
   `Program::wait_for`.
4. Never edit a test only to make it pass. Never ignore a test to get a green gate.
5. Passing tests is not a security review. Say what is unverified.
6. Use no real messages, contacts, keys, addresses or personal paths in tests.

## Where tests live

| Folder | Holds | Run |
|---|---|---|
| beside the code, `#[cfg(test)]` | unit tests | `cargo test --package <crate>` |
| `src/<slice>/<part>/tests/` | tests of a crate through its public interface | `cargo test --package <crate>` |
| `tests/architecture` | checks across crates, and the tests of accepted ADRs | `cargo test --package architecture-tests` |
| `tests/e2e` | whole conversations with the real programs | `cargo test --package e2e-tests` |
| `tests/tor` | private mode with the official Tor program (ADR-0028) | see `tests/tor/README.md` |
| `tests/fuzz` | fuzz targets for decoders of untrusted bytes, their checks and seeds (ADR-0064) | `cargo test --package fuzz-checks`; `cargo xtask fuzz <target>` |
| `tests/support` | the test kit: simulated network, seeded randomness | |
| `tests/devices/android` | a test app for real phones and emulators, and the checks of its APKs (ADR-0018) | see `tests/devices/android/README.md` |
| `xtask/src` | unit tests of the automation, and the shared commit cases | `cargo test --package xtask` |

## Test beds (ADR-0017)

1. The simulated network in `tests/support` is deterministic: a seed decides every delay and loss.
2. `tests/e2e` starts the real relay and clients. `cargo xtask tor` gets the pinned Tor program.
3. The desktop app is tested through its screen, without a window.

## ADR tests (ADR-0001)

1. An accepted ADR names its tests in its `Enforced by` line. A test file in `tests/` defines each of
   them and cites the ADR in its failure message.
2. The tests in `tests/architecture/tests/decisions.rs` fail if an ADR names no test, if a named test is
   missing or ignored, if line 3 is not a valid status, or if `docs/adr/README.md` does not list an ADR.
3. Architecture tests are neither empty nor ignored.
4. Every scanner in `tests/architecture/src` has a test proving that it can fail.
5. A search that finds no files is an error, so a moved folder cannot turn a check into a no-op.

## Checks that are not tests

1. Clippy limits and lints: `docs/guardrails/rust.md`.
2. The policy tools: `docs/guardrails/gates.md`.
