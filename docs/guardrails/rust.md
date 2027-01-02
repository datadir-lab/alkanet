# Rust

## Toolchain (ADR-0053)

1. `rust-toolchain.toml` pins an exact version with `clippy` and `rustfmt`. rustup installs it by itself.
2. `cargo xtask toolchain` fails if another Rust is in use. The `checks` gate runs it.
3. Updating Rust is its own pull request: change the pin, then fix what the new lints find.
4. `protoc` is needed to build Signal's library.

## Limits (ADR-0007, ADR-0052)

| Limit | Value |
|---|---|
| Lines in a Rust file, including tests | 300 |
| Lines in a function | 50 |
| Cognitive complexity of a function | 10 |
| Arguments of a function | 5 |

1. Clippy's `pedantic` lints are on for every crate, and warnings fail the gate.
2. An exception needs an `allow` attribute with a reason.
3. Split files early.

## Rules

1. No `unsafe` code: the workspace forbids it. The one exception is `src/pictures/adapters/cage`, for the system
   calls that lock in the picture decoder on Windows, with its own lints and a `// SAFETY:` comment on every block
   (ADR-0061).
2. Keep `core` free of I/O, clocks and randomness. Pass them in (ADR-0011).
3. Never write your own cryptographic primitives. Use the Signal library in `src/crypto` (ADR-0016).
4. Add an outside crate only with a reason in the pull request. `cargo-deny` checks licences and sources
   (`deny.toml`).
5. Every crate inherits the workspace licence and lints: `license.workspace = true` and
   `[lints] workspace = true` (ADR-0003, ADR-0007). The cage copies the lints instead (ADR-0061).
6. `xtask` uses only the standard library.
7. No `unwrap` outside tests, no `dbg!`, no `todo!`.
8. Put texts for people into `src/messaging/ui/locales` and name them with `tr!`. Use `field` for every
   input (ADR-0034, ADR-0035).
9. Nothing about people, messages or addresses is written to a log.

## Commands

| Command | Does |
|---|---|
| `cargo xtask gate push` | the fast checks (pre-push hook); CI runs everything |
| `cargo test --package <crate>` | the tests of one crate |
| `cargo run --package alkanet-apps-desktop` | the desktop app |
| `cargo xtask tor` | gets the pinned Tor program for tests |
