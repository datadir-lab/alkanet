# 0053. The toolchain is pinned

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `the_toolchain_is_pinned`

## Context

A new Rust version brings new lints and changes behaviour. If each machine used its own, the same change
could pass on one and fail on another.

## Decision

`rust-toolchain.toml` pins an exact version, such as `1.100.1`, with `clippy` and `rustfmt`. rustup
installs it by itself. The `checks` gate runs `cargo xtask toolchain`, which fails if the Rust in use is
another one. CI installs the pin with `rustup toolchain install`.

## Consequences

Updating Rust is a pull request that changes one line and fixes what the new version finds.

## Alternatives

Following `stable` was rejected, because a release would break the checks without a change.
